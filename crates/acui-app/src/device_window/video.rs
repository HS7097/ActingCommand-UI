// SPDX-License-Identifier: GPL-3.0-only
//! A device window under control on its live video (Runtime 0.12.206, `runtime-client` 57; Runtime
//! 5ebf5782 `contracts/live-view.md:296-445`): the grant's time as the answers give it, the word that
//! somebody is there, the waits after a refusal, a video that may hang, and what each refusal says.
//! The decisions are `acui_model::video_press`'s; this file keeps the window's state and its words.
//!
//! Every request goes to the window's worker, which sends one at a time on the window's one
//! connection and nothing else while a press waits for its answer (`reader::watched`): no renewal,
//! no presence, no poll. A press while one is unanswered is dropped with a word, never kept.

use acui_model::video_press::{self, Guard, Hold, Refused};
use acui_source::live_view::{ControlError, ControlState};
use slint::ComponentHandle;

use super::control::{now_ms, Command, Press};
use super::Panel;
use crate::strings::{fill, Labels};

impl Panel {
    /// The frame on screen, by its numbers.
    fn shown_key(&self) -> Option<acui_model::shown_frame::FrameKey> {
        self.on_screen.borrow().shown().map(|shown| shown.key)
    }

    /// Whether presses on the live video are held back at `now_ms`: a newer geometry or frame is
    /// awaited. A guard that lifted is let go.
    pub(super) fn video_guarded(&self, now_ms: u64) -> bool {
        let c = &self.control;
        let Some(guard) = c.guard.get() else { return false };
        if guard.lifted(self.shown_key(), now_ms) {
            c.guard.set(None);
            return false;
        }
        true
    }

    /// The video may hang: presses in a row, none followed by a new frame
    /// (`device_window_stall_presses`, `device_window_stall_wait_ms`).
    pub(super) fn stall_suspected(&self) -> bool {
        let c = &self.control;
        c.on_video_held() && c.stall.get().suspected(acui_model::tuning::get().device_window_stall_presses())
    }

    /// `held` on the live video, its end `expires_at_unix_ms`: at the takeover a span begins, at a
    /// poll a later end begins a new one.
    pub(super) fn video_held(&self, expires_at_unix_ms: u64) {
        let c = &self.control;
        let now = now_ms();
        let hold = match c.hold.get() {
            Some(mut hold) => {
                hold.answered(now, expires_at_unix_ms);
                hold
            }
            None => Hold::granted(now, expires_at_unix_ms),
        };
        c.hold.set(Some(hold));
        self.window.set_input_enabled(self.video_takes_presses());
    }

    /// The grant's end in the claim, as an answer of the live video gave it.
    fn held_until(&self, expires_at_unix_ms: u64) {
        let c = &self.control;
        if let Some(ControlState::Held { capabilities, .. }) = c.claim.get() {
            c.claim.set(Some(ControlState::Held { expires_at_unix_ms, capabilities }));
        }
    }

    /// A press was made: the grant renewed as the answer says, presence may keep the device again,
    /// and the wait for a new frame after it begins.
    pub(super) fn video_pressed_answer(&self, expires_at_unix_ms: u64) {
        let c = &self.control;
        let now = now_ms();
        self.held_until(expires_at_unix_ms);
        let mut hold = c.hold.get().unwrap_or_else(|| Hold::granted(now, expires_at_unix_ms));
        hold.pressed(now, expires_at_unix_ms);
        c.hold.set(Some(hold));
        c.guard.set(None);
        let mut stall = c.stall.get();
        let wait = acui_model::tuning::get().device_window_stall_wait_ms();
        stall.pressed(self.shown_key().map(|key| key.frame_seq), now, wait);
        c.stall.set(stall);
    }

    /// What `presence` answered. `renewed: false` with less than half of the span left stops
    /// presence until the next press (`Hold::present`); the grant's end stays shown.
    pub(super) fn video_present(&self, expires_at_unix_ms: u64, renewed: bool) {
        let c = &self.control;
        self.held_until(expires_at_unix_ms);
        if let Some(mut hold) = c.hold.get() {
            hold.present(now_ms(), expires_at_unix_ms, renewed);
            c.hold.set(Some(hold));
        }
    }

    /// A press the Runtime denied, the device kept: the run of presses is broken, and presses wait
    /// for a newer geometry (for the turn's wait at most) or frame where the refusal asks for one.
    pub(super) fn video_press_refused(&self, press: Press, error: &ControlError) {
        let c = &self.control;
        let mut stall = c.stall.get();
        stall.broken();
        c.stall.set(stall);
        let refusal = video_press::refused(&error.code, error.said.part.as_deref());
        let now = now_ms();
        let wait = acui_model::tuning::get().device_window_turn_wait_ms();
        c.guard.set(match video_press::after_press(refusal, false) {
            video_press::AfterPress::NewGeometry => Some(Guard::turned(press.geometry_seq, now, wait)),
            video_press::AfterPress::NewFrame => Some(Guard::Frame { frame_seq: press.frame_seq }),
            _ => None,
        });
    }

    /// The control tick's part on the live video: guards that lift, the wait after the last press,
    /// and presence, sent only for a person who moved the pointer in the window, less than half of the
    /// span left, and no request at all waiting for its answer (`video_press::presence_now`), the
    /// worker's own poll included. Never on a timer alone: a still pointer says nothing.
    pub(super) fn video_tick(&self) {
        let c = &self.control;
        if self.closing.get() || !c.on_video_held() {
            c.pointer.set(None);
            return;
        }
        let now = now_ms();
        self.video_guarded(now);
        let mut stall = c.stall.get();
        stall.observe(self.shown_key().map(|key| key.frame_seq), now);
        c.stall.set(stall);
        let handle = self.window.window().window_handle();
        let pointer = acui_glass::pointer_at(&handle);
        let moved = pointer.is_some() && c.pointer.get().is_some() && pointer != c.pointer.get();
        c.pointer.set(pointer);
        let Some(hold) = c.hold.get() else { return };
        // Any request waiting for its answer, the worker's own poll too (`Controls::in_flight`).
        if video_press::presence_now(hold, now, moved, c.in_flight()) {
            self.submit(Command::Presence);
        }
    }
}

/// `ms` as whole and tenth seconds, rounded down: `2.5`, `3`.
fn seconds(ms: u64) -> String {
    let tenths = ms / 100;
    if tenths % 10 == 0 {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

/// What a refusal of control on the live video says (Runtime 5ebf5782 `contracts/live-view.md:
/// 413-432`; the coordinator's notes of 01-03, §四): a press's (`press`), or the takeover's. The
/// milliseconds only where the receipt carried them.
pub(super) fn refusal(labels: &Labels, press: bool, e: &ControlError) -> String {
    let said = &e.said;
    let with = |template: &str, plain: &str, ms: Option<u64>| match ms {
        Some(ms) => fill(template, &[&seconds(ms)]),
        None => plain.to_owned(),
    };
    match video_press::refused(&e.code, said.part.as_deref()) {
        Refused::OldGeometry => labels.device_video_geometry.to_owned(),
        Refused::NewSize => labels.device_video_size.to_owned(),
        Refused::Turned => labels.device_video_turned.to_owned(),
        Refused::Behind => with(labels.device_video_behind, labels.device_video_behind_plain, said.elapsed_ms),
        Refused::Superseded => labels.device_video_superseded.to_owned(),
        Refused::Changing => with(labels.device_video_changing, labels.device_video_changing_plain, said.limit_ms),
        Refused::NotLive | Refused::GeometryUnknown => labels.device_video_unusable.to_owned(),
        Refused::TooLong => with(labels.device_video_too_long, labels.device_video_too_long_plain, said.limit_ms),
        Refused::Busy if press => labels.device_video_busy.to_owned(),
        Refused::Busy => labels.device_control_busy.to_owned(),
        Refused::Outside => labels.device_video_outside.to_owned(),
        Refused::Unavailable if press => labels.device_video_held_too_long.to_owned(),
        Refused::Unavailable => labels.device_control_unavailable.to_owned(),
        Refused::Full => labels.device_disk_full.to_owned(),
        Refused::Expired => labels.device_expired.to_owned(),
        Refused::Lost => labels.device_over_lost.to_owned(),
        Refused::Invalid => labels.device_over_invalid.to_owned(),
        Refused::OtherDisplay | Refused::Unsupported => labels.device_captures.to_owned(),
        Refused::Other => fill(labels.device_denied, &[&e.code]),
    }
}

/// That the control on the live video is over, the window watching on, and why: a wait or a grant
/// whose time ran out (`waited`; none, or the Runtime's word that it did), or the Runtime's refusal.
pub(super) fn over(labels: &Labels, waited: bool, why: Option<&ControlError>) -> String {
    let refused = why.map(|e| video_press::refused(&e.code, e.said.part.as_deref()));
    let reason = match refused {
        None | Some(Refused::Expired) if waited => labels.device_over_wait.to_owned(),
        None | Some(Refused::Expired) => labels.device_over_time.to_owned(),
        Some(Refused::Lost) => labels.device_over_lost.to_owned(),
        Some(Refused::Invalid) => labels.device_over_invalid.to_owned(),
        Some(Refused::Unavailable) => labels.device_over_unavailable.to_owned(),
        // The poll of a wait, where the device came, found the disk full (`live-view.md:323`).
        Some(Refused::Full) => labels.device_disk_full.to_owned(),
        Some(_) => fill(labels.device_over_code, &[why.map_or("", |e| e.code.as_str())]),
    };
    fill(labels.device_over, &[&reason])
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn milliseconds_read_as_seconds_to_a_tenth_rounded_down() {
        for (ms, said) in [(3_000, "3"), (2_950, "2.9"), (11_000, "11"), (8_999, "8.9"), (0, "0"), (450, "0.4")] {
            assert_eq!(seconds(ms), said, "{ms}");
        }
    }
}
