// SPDX-License-Identifier: GPL-3.0-only
//! Runtime `contracts/live-view.md`, "Window control" (revision 48). The worker owns the
//! connection, the takeover and at most one image reference. None is transferable to a
//! second window. No operation is reissued here, even when a receipt is lost.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use acui_rows::{
    code, page_source_complete, EventQuery, EventType, InstanceId, ProjectionPayload,
    ProjectionProfile, PublicEventPayload, RuntimeEventQueryPageRequest,
};
use actingcommand_contract::{
    EffectDisposition, EventAction, FrameId, LiveViewControlAction as Action,
    LiveViewControlAnswer as Answer, LiveViewGesture, RequestId, RuntimeReceipt,
    RuntimeReceiptState, RuntimeResult,
};
use actingcommand_live_view_surface::{FrameRead, FrameSource};
use actingcommand_runtime_client::{RuntimeClient, RuntimeClientError};

use super::{frame_of, LiveView};
use crate::live_view::{Capabilities, ControlError, ControlFrame, ControlState, Gesture};
use crate::Spelling;

const INVALID: &str = "live_view_control_invalid";
const UNSUPPORTED: &str = "live_view_control_unsupported";
const STALE: &str = "live_view_control_frame_stale";

pub(super) struct Window {
    alias: String,
    instance: InstanceId,
    claim: Option<(RequestId, ControlState)>,
    frame: Option<Basis>,
    locked: bool,
}

struct Basis {
    id: FrameId,
    sequence: u64,
    geometry: u64,
    width: u32,
    height: u32,
    expires: u64,
}

impl Basis {
    fn consume(
        slot: &mut Option<Self>,
        frame_seq: u64,
        geometry_seq: u64,
    ) -> Result<Self, ControlError> {
        let frame = slot.take().ok_or_else(|| refused(STALE, "a fresh picture is required"))?;
        if (frame_seq, geometry_seq) != (frame.sequence, frame.geometry) {
            return Err(refused(STALE, "the picture changed"));
        }
        Ok(frame)
    }

    fn gesture(
        &self,
        gesture: Gesture,
        allowed: Capabilities,
    ) -> Result<LiveViewGesture, ControlError> {
        let point = |x, y| {
            if x < self.width && y < self.height {
                Ok(())
            } else {
                Err(refused("live_view_control_point_outside", "outside the refreshed picture"))
            }
        };
        let duration = |ms: u64| {
            if (1..=60_000).contains(&ms) {
                Ok(())
            } else {
                Err(refused("invalid_live_view_control", "duration outside 1..=60000 ms"))
            }
        };
        Ok(match gesture {
            Gesture::Tap { x, y } if allowed.tap => {
                point(x, y)?;
                LiveViewGesture::Tap { x, y }
            }
            Gesture::LongTap { x, y, duration_ms } if allowed.long_tap => {
                point(x, y)?;
                duration(duration_ms)?;
                LiveViewGesture::LongTap { x, y, duration_ms }
            }
            Gesture::Swipe { from_x, from_y, to_x, to_y, duration_ms } if allowed.swipe => {
                point(from_x, from_y)?;
                point(to_x, to_y)?;
                duration(duration_ms)?;
                LiveViewGesture::Swipe { from_x, from_y, to_x, to_y, duration_ms }
            }
            Gesture::Back if allowed.back => LiveViewGesture::Back {},
            _ => return Err(refused(UNSUPPORTED, "gesture not in this grant")),
        })
    }
}

impl Window {
    pub(super) fn new(alias: &str, instance: InstanceId) -> Self {
        Self {
            alias: alias.to_owned(),
            instance,
            claim: None,
            frame: None,
            locked: false,
        }
    }

    pub(super) fn held(&self) -> bool {
        matches!(self.claim, Some((_, ControlState::Held { .. })))
    }

    fn grant(&self) -> Result<(RequestId, Capabilities), ControlError> {
        let Some((id, ControlState::Held { expires_at_unix_ms, capabilities })) = self.claim else {
            return Err(refused(INVALID, "this window has no grant"));
        };
        before(expires_at_unix_ms, "live_view_control_expired")?;
        Ok((id, capabilities))
    }
}

fn before(expires: u64, expired_code: &str) -> Result<(), ControlError> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|error| refused(INVALID, format!("clock: {error}")))?;
    if now.as_millis() >= u128::from(expires) {
        return Err(refused(expired_code, format!("deadline passed: {expires}")));
    }
    Ok(())
}

fn refused(reason: &str, detail: impl Into<String>) -> ControlError {
    ControlError { unknown: false, code: reason.to_owned(), detail: detail.into() }
}

fn uncertain(detail: impl Into<String>) -> ControlError {
    ControlError { unknown: true, code: "runtime_result_unexpected".to_owned(), detail: detail.into() }
}

/// Preserve the host's actual reason, not just the client's generic rejection code. A
/// denial is definitive. A failed operation can have an indeterminate effect.
fn rejected(
    client: &RuntimeClient,
    instance: InstanceId,
    action: Action,
    error: RuntimeClientError,
) -> ControlError {
    let receipt = error.received_receipt();
    let reason = match receipt {
        Some(receipt) => receipt.outcome().code().as_str(),
        None => error.code().spelling(),
    };
    let request = receipt.map(|r| r.request_id())
        .or_else(|| error.receipt_header_io()?.request_id().copied());
    let mut failure = ControlError {
        unknown: !matches!(receipt.map(RuntimeReceipt::state), Some(RuntimeReceiptState::Denied)),
        code: reason.to_owned(),
        detail: format!(
            "{error}; request {:?}, state {:?}, terminal {:?}",
            request.as_ref().map(code), receipt.map(RuntimeReceipt::state),
            receipt.and_then(RuntimeReceipt::terminal).map(|event| event.sequence),
        ),
    };
    // A failed gesture can still have reached the device. Only an explicit negative
    // effect on the original terminal settles that question. Never reconnect to read it.
    if let (Action::Input { gesture, .. }, Some(reply)) = (action, receipt) {
        if reply.state() == RuntimeReceiptState::Failed && !error.is_fatal() {
            match input_effect(client, instance, reply, gesture) {
                Ok(effect) => {
                    failure.unknown = effect != EffectDisposition::NotPerformed;
                    failure.detail.push_str(&format!("; effect {effect:?}"));
                }
                Err(read) => failure.detail.push_str(&format!("; {}", read.detail)),
            }
        }
    }
    failure
}

/// See Runtime `host/input.rs`: the input's original terminal is a device outcome, not the
/// command intent. Verify just that sequence on the same connection before another refresh.
fn input_effect(
    client: &RuntimeClient,
    instance: InstanceId,
    receipt: &RuntimeReceipt,
    gesture: LiveViewGesture,
) -> Result<EffectDisposition, ControlError> {
    let Some(terminal) = receipt.terminal() else {
        return Err(uncertain("no input terminal"));
    };
    let action_id = match (receipt.state(), receipt.result()) {
        (RuntimeReceiptState::Completed, Some(RuntimeResult::InputCommitted { action_id })) => {
            Some(action_id)
        }
        (RuntimeReceiptState::Failed, None) => None,
        _ => return Err(uncertain("unexpected input receipt")),
    };
    let failure = |why: &str| {
        uncertain(format!(
            "request {}, action {:?}, terminal {}: {why}",
            code(&receipt.request_id()), action_id.map(code), terminal.sequence,
        ))
    };
    let query = EventQuery {
        from_sequence: Some(terminal.sequence),
        to_sequence: Some(terminal.sequence),
        instance_id: Some(instance),
        ..EventQuery::default()
    };
    let request = RuntimeEventQueryPageRequest::new(1, None)
        .map_err(|error| failure(&error.to_string()))?
        .without_run_recovery();
    let page = client.query_event_page(query, ProjectionProfile::Ui, request)
        .map_err(|error| failure(&error.to_string()))?;
    let [event] = page.events() else {
        return Err(failure("no unique input record"));
    };
    if !page_source_complete(&page)
        || page.has_more()
        || event.sequence != terminal.sequence
        || event.event_id != terminal.event_id
        || event.links.instance_id() != Some(&instance)
        || event.links.request_id() != Some(&receipt.request_id())
        || event.links.correlation_id() != Some(&receipt.correlation_id())
        || event.links.action_id().is_none()
        || (action_id.is_some() && event.links.action_id() != action_id)
    {
        return Err(failure("input record does not match the receipt"));
    }
    let kind = if action_id.is_some() { EventType::InputCommitted } else { EventType::InputFailed };
    let expected = match gesture {
        LiveViewGesture::Tap { .. } => EventAction::InputTap,
        LiveViewGesture::LongTap { .. } => EventAction::InputLongTap,
        LiveViewGesture::Swipe { .. } => EventAction::InputSwipe,
        LiveViewGesture::Back {} => EventAction::InputKey,
    };
    let ProjectionPayload::Public(payload) = &event.payload else {
        return Err(failure("no public input outcome"));
    };
    let PublicEventPayload::Input(input) = payload.as_ref() else {
        return Err(failure("no input outcome"));
    };
    if event.event_type != kind || input.event_type() != kind || input.action() != expected {
        return Err(failure("unexpected input outcome"));
    }
    match input.effect_disposition() {
        Some(effect) if action_id.is_none() || effect == EffectDisposition::Performed => Ok(effect),
        _ => Err(failure("the terminal does not confirm the effect")),
    }
}

impl LiveView {
    pub fn control_supported(&self) -> bool {
        self.control.as_ref().is_some_and(|window| !window.locked)
    }

    fn window(&mut self) -> Result<&mut Window, ControlError> {
        self.control.as_mut().ok_or_else(|| refused(UNSUPPORTED, "requires a revision 48 window"))
    }

    /// Wait on the original connection. After an unknown result the caller can only close.
    fn instruct(&mut self, action: Action) -> Result<RuntimeReceipt, ControlError> {
        let view_id = self.opened.view_id;
        let Some(window) = &mut self.control else {
            return Err(refused(UNSUPPORTED, "requires a revision 48 window"));
        };
        if window.locked {
            return Err(uncertain("previous window instruction unconfirmed"));
        }
        let result = self.client.live_view_control(&window.alias, view_id, action)
            .map_err(|error| rejected(&self.client, window.instance, action, error))
            .and_then(|receipt| {
                if receipt.matches_live_view_control(view_id, &action)
                    && receipt.outcome().code().as_str() == "request_live_view_control_completed"
                {
                    Ok(receipt)
                } else {
                    Err(uncertain(format!("mismatched receipt for {}", code(&receipt.request_id()))))
                }
            });
        if let Err(error) = &result {
            window.frame = None;
            window.locked |= error.unknown;
        }
        result
    }

    pub fn take_over(&mut self) -> Result<ControlState, ControlError> {
        if self.window()?.claim.is_some() {
            return Err(refused("live_view_control_busy", "this window already requested control"));
        }
        self.read_claim(Action::TakeOver {})
    }

    pub fn poll_control(&mut self) -> Result<ControlState, ControlError> {
        let (control_id, _) = self.window()?.claim
            .ok_or_else(|| refused(INVALID, "no takeover to poll"))?;
        self.read_claim(Action::Poll { control_id })
    }

    fn read_claim(&mut self, action: Action) -> Result<ControlState, ControlError> {
        let receipt = self.instruct(action)?;
        let Some(RuntimeResult::LiveViewControlled { answer }) = receipt.result() else {
            return Err(uncertain("no takeover answer"));
        };
        let state = match *answer {
            Answer::Waiting { expires_at_unix_ms, .. } => ControlState::Waiting { expires_at_unix_ms },
            Answer::Held { expires_at_unix_ms, capabilities, .. } => ControlState::Held {
                expires_at_unix_ms,
                capabilities: Capabilities {
                    tap: capabilities.tap,
                    long_tap: capabilities.long_tap,
                    swipe: capabilities.swipe,
                    back: capabilities.back,
                },
            },
            _ => return Err(uncertain("unexpected takeover answer")),
        };
        let window = self.window()?;
        window.claim = Some((answer.control_id(), state));
        if !window.held() {
            window.frame = None;
        }
        Ok(state)
    }

    /// Invalidate the old reference before asking. The successful reply is necessary but
    /// not sufficient: only the very same complete work frame on this view may be acted on.
    pub fn refresh_control(&mut self, still_open: impl FnOnce() -> bool) -> Result<Option<ControlFrame>, ControlError> {
        let window = self.window()?;
        window.frame = None;
        window.grant()?;
        // The first capture may have to verify the emulator identity. Renew the
        // view first, without treating this as an extension of the control grant.
        let now = Instant::now();
        let renewed = self.client.renew_live_view(self.opened.view_id)
            .map_err(|error| uncertain(format!("renew before refresh: {error}")))?;
        self.lease.renewed(now);
        // Renewal is a separate blocking request. Closing during it must lead straight
        // to CloseLiveView, not to another (potentially much longer) device capture.
        if !still_open() {
            return Ok(None);
        }
        before(renewed.expires_at_unix_ms, "live_view_control_expired")?;
        let (control_id, _) = self.window()?.grant()?;
        let receipt = self.instruct(Action::Refresh { control_id })?;
        let Some(RuntimeResult::LiveViewControlled {
            answer: Answer::Refreshed { frame_id, frame_seq, geometry_seq, expires_at_unix_ms, .. },
        }) = receipt.result() else {
            return Err(uncertain("no refresh answer"));
        };
        let read = match self.reader.read_latest() {
            Ok(FrameRead::Frame(read)) => read,
            Ok(FrameRead::NoFrameYet) => return Err(refused(STALE, "no refreshed picture")),
            Ok(FrameRead::NotRead(why)) => return Err(refused(STALE, format!("unstable frame: {why:?}"))),
            Err(error) => return Err(refused("live_view_surface_failed", format!("frame: {error:?}"))),
        };
        if read.meta.source != FrameSource::Work
            || read.meta.frame_id.as_ref() != Some(frame_id)
            || read.frame_seq != *frame_seq
            || read.geometry_seq != *geometry_seq
            || read.meta.session_alias.as_deref() != Some(self.window()?.alias.as_str())
            || read.meta.run_id.is_some()
            || read.meta.source_seq.is_some()
            || !read.meta.geometry.is_some_and(|g| {
                g.transform.is_some() && g.logical_display == read.meta.device
            })
        {
            return Err(refused(STALE, "surface identity or geometry differs from the refresh receipt"));
        }
        before(renewed.expires_at_unix_ms, "live_view_control_expired")?;
        self.window()?.grant()?;
        before(*expires_at_unix_ms, STALE)?;
        self.shown = Some(read.frame_seq);
        self.window()?.frame = Some(Basis {
            id: *frame_id,
            sequence: *frame_seq,
            geometry: *geometry_seq,
            width: read.meta.image.width(),
            height: read.meta.image.height(),
            expires: *expires_at_unix_ms,
        });
        Ok(Some(ControlFrame { frame: frame_of(*read, true), expires_at_unix_ms: *expires_at_unix_ms }))
    }

    /// Consume the frame even on local refusal. No later gesture may use this reference.
    pub fn send_input(
        &mut self,
        frame_seq: u64,
        geometry_seq: u64,
        gesture: Gesture,
    ) -> Result<(), ControlError> {
        let window = self.window()?;
        let frame = Basis::consume(&mut window.frame, frame_seq, geometry_seq)?;
        let (control_id, capabilities) = window.grant()?;
        before(frame.expires, STALE)?;
        let gesture = frame.gesture(gesture, capabilities)?;
        let instance = window.instance;
        let receipt = self.instruct(Action::Input {
            control_id, frame_id: frame.id, frame_seq, geometry_seq, gesture,
        })?;
        let verified = input_effect(&self.client, instance, &receipt, gesture).map(|_| ());
        if verified.is_err() {
            self.window()?.locked = true;
        }
        verified
    }

    /// Cancel a wait and keep watching. Returning a grant closes the window instead.
    pub fn release_control(&mut self) -> Result<(), ControlError> {
        let window = self.window()?;
        let Some((control_id, ControlState::Waiting { .. })) = window.claim else {
            return Err(refused(INVALID, "only a waiting takeover can be cancelled"));
        };
        window.claim = None;
        self.instruct(Action::Release { control_id }).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_press_or_a_refused_gesture_also_spends_the_picture() {
        let caps = Capabilities { tap: true, long_tap: true, swipe: true, back: false };
        let valid = Gesture::Tap { x: 319, y: 191 };
        for (sequence, geometry, gesture, accepted) in [
            (8, 3, valid, true),
            (7, 3, valid, false),
            (8, 2, valid, false),
            (8, 3, Gesture::Back, false),
            (8, 3, Gesture::Swipe {
                from_x: 1, from_y: 1, to_x: 320, to_y: 2, duration_ms: 50,
            }, false),
        ] {
            let mut picture = Some(Basis {
                id: FrameId::from_text("frame_0123456789abcdef0123456789abcdef").expect("frame"),
                sequence: 8, geometry: 3, width: 320, height: 192, expires: 1,
            });
            let attempt = Basis::consume(&mut picture, sequence, geometry)
                .and_then(|frame| frame.gesture(gesture, caps));
            assert_eq!(attempt.is_ok(), accepted);
            assert!(matches!(
                Basis::consume(&mut picture, 8, 3), Err(error) if error.code == STALE
            ));
        }
    }
}
