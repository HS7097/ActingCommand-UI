// SPDX-License-Identifier: GPL-3.0-only
//! A worker owns both the IPC connection and the mapping. Only the most recent unpainted
//! frame may wait for the event loop, and only a frame from this particular video window.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acui_model::window_capture;
use acui_source::live_view::{
    Beat, ControlError, ControlState, LiveFrameRead, LivePause, LiveState, LiveView, Tick,
    WindowFailure,
};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::control::{deadline, now_ms, Command, Reply};
use super::{Picture, State, Target, THREAD};
use crate::{report, ui};

type Pending = Arc<Mutex<Option<(State, Option<Picture>)>>>;

// A previous frame may already have posted its wake before a grant. Replacing the frame
// with the final status would deliver that status *before* the intervening grant.
fn terminal(id: u64, state: State) {
    report::post(THREAD, move || {
        if let Some(ui) = ui::current() {
            let panel = ui.device_windows.open.borrow().get(&id).cloned();
            if let Some(panel) = panel {
                panel.update(&ui, state, None);
            }
            ui.device_windows.paint_empty(&ui);
        }
    });
}

fn send(id: u64, pending: &Pending, state: State, picture: Option<Picture>) {
    let previous = pending.lock().unwrap_or_else(PoisonError::into_inner).replace((state, picture));
    if previous.is_none() {
        let pending = Arc::clone(pending);
        report::post(THREAD, move || {
            let next = pending.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let (Some(ui), Some((state, picture))) = (ui::current(), next) {
                let panel = ui.device_windows.open.borrow().get(&id).cloned();
                if let Some(panel) = panel {
                    panel.update(&ui, state, picture);
                }
            }
        });
    }
}

// Unlike video, an instruction's answer may not be replaced by a newer picture.
fn reply(id: u64, answer: Reply) {
    report::post(THREAD, move || {
        if let Some(ui) = ui::current() {
            let panel = ui.device_windows.open.borrow().get(&id).cloned();
            if let Some(panel) = panel.filter(|panel| !panel.closing.get()) {
                panel.replied(answer);
            } else if matches!(&answer, Reply::Failed { error, .. } if error.unknown) {
                ui.device_windows.control_unconfirmed.set(true);
                ui.paint_notices();
            }
        }
    });
}

pub(super) enum Finish {
    Done,
    OpenFailed(WindowFailure),
    CloseUnknown,
}

pub(super) fn run(
    id: u64, root: PathBuf, target: Target, commands: Receiver<Command>, closing: Arc<AtomicBool>,
) -> Finish {
    // A failed worker must not leave a live-looking surface or a pending
    // control on the UI. Unwinding drops the dedicated connection.
    let result = catch_unwind(AssertUnwindSafe(|| {
        follow(id, root, target, commands, &closing)
    }));
    result.unwrap_or_else(|panic| {
        let why = crate::workbench::read::panic_message(&*panic);
        report::log(THREAD, &format!("window {id} interrupted: {why}"));
        terminal(id, State::Lost);
        Finish::CloseUnknown
    })
}

fn follow(
    id: u64, root: PathBuf, target: Target, commands: Receiver<Command>, closing: &AtomicBool,
) -> Finish {
    let pending = Pending::default();
    if closing.load(Ordering::Acquire) {
        return Finish::Done;
    }
    let mut view = match LiveView::open_window(
        &root, &target.alias, target.key, &target.epoch, || !closing.load(Ordering::Acquire),
    ) {
        Ok(Some(view)) => view,
        Ok(None) => return Finish::Done,
        Err(why) => {
            report::log(THREAD, &format!("window {id} start failed: {why:?}"));
            return Finish::OpenFailed(why);
        }
    };
    let view_id = view.opened().view_id;
    // A mapped view can still be waiting for its first picture. This also
    // applies to view-only clients that never advertise control.
    report::post(THREAD, move || {
        if let Some(ui) = ui::current() {
            if let Some(panel) = ui.device_windows.open.borrow().get(&id) {
                panel.mapped.set(true);
            }
            ui.device_windows.paint_empty(&ui);
        }
    });
    report::log_quiet(THREAD, &format!("window {id} opened view {view_id}"));
    if view.control_supported() {
        reply(id, Reply::Available);
    }
    let ended = match read(id, &mut view, commands, closing, &pending) {
        Ok(()) => false,
        Err(reason) => {
            report::log(THREAD, &format!("view {view_id} ended: {reason}"));
            pending.lock().unwrap_or_else(PoisonError::into_inner).take();
            terminal(id, State::Lost);
            matches!(reason, Reason::Ended(_))
        }
    };
    // Close alone returns this window's claim and withdraws its stream demand.
    // Do not Release first: that would ask for video again. A terminal header already ended it.
    if !ended {
        match view.close() {
            Ok((sent, skipped)) => report::log_quiet(
                THREAD, &format!("view {view_id} closed: {sent} delivered, {skipped} dropped"),
            ),
            Err(error) => {
                report::log(THREAD, &format!("view {view_id} close not confirmed: {error:?}"));
                return Finish::CloseUnknown;
            }
        }
    }
    Finish::Done
}

enum Reason {
    Ended(acui_source::live_view::LiveEnd),
    Failed(String),
}

impl std::fmt::Display for Reason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ended(end) => write!(f, "{end:?}"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

fn picture(mut frame: LiveFrameRead) -> Result<Picture, Reason> {
    let expected = u64::from(frame.width) * u64::from(frame.height) * 4;
    if expected == 0 || frame.pixels.len() as u64 != expected {
        return Err(Reason::Failed("invalid window frame".to_owned()));
    }
    let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &frame.pixels, frame.width, frame.height,
    );
    frame.pixels = Vec::new();
    Ok(Picture { frame, pixels })
}

/// Service at most one instruction at a time. Waiting is not a grant. The source holds the
/// actual ticket and validates the frame reference and original terminal on this connection.
fn instruction(
    id: u64, view: &mut LiveView, order: Option<Command>, claim: &mut Option<ControlState>,
    closing: &AtomicBool,
) -> Result<(), Reason> {
    let keep_view_on_denial = matches!(order, Some(Command::Take));
    let result: Result<Reply, ControlError> = match order {
        None => view.poll_control().map(Reply::Claim),
        Some(Command::Take) => view.take_over().map(Reply::Claim),
        Some(Command::Release) => view.release_control().map(|()| Reply::Released),
        Some(Command::Refresh) => match view.refresh_control(|| !closing.load(Ordering::Acquire)) {
            Ok(Some(capture)) => Ok(Reply::Capture(picture(capture.frame)?, capture.expires_at_unix_ms)),
            // The source answers none only once `still_open` is false: the window closes, the loop
            // ends on its next check of `closing`, and a closing panel takes no answer. Were it
            // ever none otherwise, the window would wait for its capture for good: refuse it, and
            // the window asks again.
            Ok(None) if closing.load(Ordering::Acquire) => return Ok(()),
            Ok(None) => Err(ControlError {
                unknown: false,
                code: "live_view_control_frame_stale".to_owned(),
                detail: "the refresh answered no capture".to_owned(),
            }),
            Err(error) => Err(error),
        },
        Some(Command::Input(capture, gesture)) => view
            .send_input(capture.frame_seq, capture.geometry_seq, gesture)
            .map(|()| Reply::Committed),
        Some(Command::Close) => return Ok(()),
    };
    match result {
        Ok(answer) => {
            match &answer {
                Reply::Claim(state) => *claim = Some(*state),
                Reply::Released => *claim = None,
                _ => {}
            }
            reply(id, answer);
            Ok(())
        }
        Err(error) => {
            let recoverable = !error.unknown && (keep_view_on_denial
                || (matches!(order, Some(Command::Refresh | Command::Input(..)))
                    && matches!(error.code.as_str(),
                        "live_view_control_frame_stale" | "live_view_control_point_outside"
                        | "live_view_control_busy" | "live_view_control_unsupported")));
            report::log(THREAD, &format!("control: {}: {}", error.code, error.detail));
            reply(id, Reply::Failed { error, order, lasts: recoverable });
            if recoverable { Ok(()) } else { Err(Reason::Failed("control ended".to_owned())) }
        }
    }
}

fn read(
    id: u64, view: &mut LiveView, commands: Receiver<Command>, closing: &AtomicBool, pending: &Pending,
) -> Result<(), Reason> {
    // The settings file's times (`acui_model::tuning`): the beat, how long the heartbeat may stand
    // still (`live_view_stale_ms`), and how often a claim is asked after (`device_window_claim_poll_ms`).
    let tuned = acui_model::tuning::get();
    let mut unreadable_for = Duration::ZERO;
    let mut waiting_since = Instant::now();
    let mut last_frame = None;
    let mut state = State::Opening;
    let mut claim: Option<ControlState> = None;
    let mut poll_at = waiting_since;
    // Held, the grant's deadline as last answered moves with a person's refresh or gesture
    // (`acui_model::window_capture`): asked after each, and once more as it comes, before the
    // window says control ended. A poll renews nothing.
    let mut acted = false;
    loop {
        // The header about every half frame at the cap while video comes (`live_view_beat`), and every
        // 40 ms while none does or control is held.
        let interval = if state == State::Video && !matches!(claim, Some(ControlState::Held { .. })) {
            tuned.live_view_beat()
        } else {
            Duration::from_millis(40)
        };
        let started = Instant::now();
        let order = match commands.recv_timeout(interval) {
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
        };
        let watching = started.elapsed();
        if closing.load(Ordering::Acquire) {
            return Ok(());
        }
        // Cancellation raced a poll that obtained control. The person never accepted
        // that grant: withdraw the window, never refresh it or send a second request.
        if matches!(order, Some(Command::Release)) && matches!(claim, Some(ControlState::Held { .. })) {
            reply(id, Reply::Dismiss);
            return Ok(());
        }
        let now = Instant::now();
        if let Some(ControlState::Waiting { expires_at_unix_ms }) = claim {
            if now_ms() >= expires_at_unix_ms {
                reply(id, Reply::Expired { held: false });
                return Err(Reason::Failed("control expired".to_owned()));
            }
        }
        // Refresh always renews immediately before capture, even if the regular
        // heartbeat is not due yet.
        if !matches!(order, Some(Command::Refresh)) {
            view.renew_if_due(now).map_err(|why| Reason::Failed(format!("renew: {why:?}")))?;
        }
        if closing.load(Ordering::Acquire) {
            return Ok(());
        }
        // Before any instruction: the source refuses one past the deadline it last read.
        if let Some(ControlState::Held { expires_at_unix_ms, .. }) = claim {
            if window_capture::ask_grant(now_ms(), expires_at_unix_ms, acted) {
                acted = false;
                instruction(id, view, None, &mut claim, closing)?;
                if closing.load(Ordering::Acquire) {
                    return Ok(());
                }
                if claim.is_some_and(|state| window_capture::grant_ended(now_ms(), deadline(state))) {
                    reply(id, Reply::Expired { held: true });
                    return Err(Reason::Failed("control expired".to_owned()));
                }
            }
        }
        let now = Instant::now();
        let poll = matches!(claim, Some(ControlState::Waiting { .. })) && now >= poll_at;
        if order.is_some() || poll {
            instruction(id, view, order, &mut claim, closing)?;
            if closing.load(Ordering::Acquire) {
                return Ok(());
            }
            acted |= matches!(order, Some(Command::Refresh | Command::Input(..)));
            poll_at = Instant::now() + tuned.device_window_claim_poll();
            if matches!(order, Some(Command::Release)) {
                state = State::Opening;
                waiting_since = Instant::now();
                last_frame = None;
            }
            continue;
        }
        let tick = view.tick(now).map_err(|why| Reason::Failed(format!("read: {why:?}")))?;
        let Tick::Read { status, beat, frame } = tick else {
            // Count consecutive unsuccessful probes, not time spent blocked on an
            // IPC request. A collision just after a slow capture is not a dead writer.
            unreadable_for += watching;
            if unreadable_for >= tuned.live_view_stale() {
                return Err(Reason::Failed("no stable header".to_owned()));
            }
            continue;
        };
        unreadable_for = Duration::ZERO;
        if let LiveState::Ended { end } = status.state {
            return Err(Reason::Ended(end));
        }
        if beat == Beat::Stopped {
            return Err(Reason::Failed("writer heartbeat stopped".to_owned()));
        }
        if matches!(claim, Some(ControlState::Held { .. })) {
            // A grant is not a video stream. Only a verified refresh reaches the window. The
            // surface following no work, or video on it again, is the Runtime taking the control
            // back by itself (its sweep, a lease lost, a group no longer available): it resumes the
            // window's video as it detaches the control. Ask it why at once, at the claim poll's
            // pace at most, and the window says that control ended.
            let following = matches!(status.state, LiveState::FollowingWork { .. });
            let video = frame.as_ref().is_some_and(|frame| frame.from_stream);
            if window_capture::taken_back(following, video) && now >= poll_at {
                acted = true;
                poll_at = now + tuned.device_window_claim_poll();
            }
            continue;
        }
        if let LiveState::Paused { pause, .. } = status.state {
            if last_frame.take().is_some() {
                waiting_since = now;
            }
            if pause == LivePause::BackendNotStreaming {
                waiting(id, pending, &mut state, waiting_since, now);
            } else if state != State::Paused(pause) {
                state = State::Paused(pause);
                send(id, pending, State::Paused(pause), None);
            }
            continue;
        }
        if let Some(frame) = frame {
            if !frame.from_stream {
                return Err(Reason::Failed("not a video frame".to_owned()));
            }
            last_frame = Some(now);
            state = State::Video;
            send(id, pending, State::Video, Some(picture(frame)?));
        } else if state == State::Video
            && last_frame.is_some_and(|then| now.saturating_duration_since(then) >= tuned.live_view_stale())
        {
            state = State::Stale;
            send(id, pending, State::Stale, None);
        } else if last_frame.is_none() {
            waiting(id, pending, &mut state, waiting_since, now);
        }
    }
}

// A live connection can have a healthy heartbeat while its first picture is still pending.
// Surface the delay without launching another stream or falling back to a stored frame.
fn waiting(id: u64, pending: &Pending, state: &mut State, since: Instant, now: Instant) {
    if now.saturating_duration_since(since) >= acui_model::tuning::get().device_window_first_frame_wait() {
        if *state != State::Waiting {
            *state = State::Waiting;
            send(id, pending, State::Waiting, None);
        }
    } else if *state != State::Opening {
        *state = State::Opening;
        send(id, pending, State::Opening, None);
    }
}
