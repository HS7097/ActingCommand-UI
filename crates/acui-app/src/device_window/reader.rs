// SPDX-License-Identifier: GPL-3.0-only
//! A worker owns both the IPC connection and the mapping. Only the most recent unpainted
//! frame may wait for the event loop, and only a frame from this particular video window.
//!
//! A window that acts on its live video (Runtime 5ebf5782 `contracts/live-view.md:296-445`) shows its
//! video while it holds the device, and while a request of that control waits for its answer: the
//! request is made on a thread of its own (`LiveView::press` and the rest), and every beat of the
//! surface meanwhile comes back here to be shown ([`watched`]). Nothing is sent again that was not
//! answered, and nothing a refusal refused.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acui_model::video_press::{self, AfterPress, AfterPresence, AfterTakeover, Refused};
use acui_model::window_capture;
use acui_source::live_view::{
    Beat, ControlError, ControlState, LiveFrameRead, LivePause, LiveState, LiveStatus, LiveView,
    NotOpened, Tick, Watch, WindowFailure,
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
    let video = view.video_control();
    report::log_quiet(THREAD, &format!("window {id} opened view {view_id}, on its video: {video}"));
    if view.control_supported() {
        reply(id, Reply::Available { video });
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
                said: Default::default(),
            }),
            Err(error) => Err(error),
        },
        Some(Command::Input(capture, gesture)) => view
            .send_input(capture.frame_seq, capture.geometry_seq, gesture)
            .map(|()| Reply::Committed),
        // The live video's are another worker's (`video_instruction`).
        Some(Command::Close | Command::TakeVideo | Command::Press(_) | Command::Presence) => return Ok(()),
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

/// What the loop saw of the surface, kept for the next beat and for the beats a request on the live
/// video shows while it waits.
struct Seen {
    unreadable_for: Duration,
    waiting_since: Instant,
    last_frame: Option<Instant>,
    state: State,
}

/// One beat's header: its status and frame, or none when it was not read (the writer was changing
/// it), `watching` counted against how long that may go on. A surface that ended or whose writer
/// stopped ends the window.
fn header(
    seen: &mut Seen, tick: Result<Tick, NotOpened>, watching: Duration,
) -> Result<Option<(LiveStatus, Option<LiveFrameRead>)>, Reason> {
    let tick = tick.map_err(|why| Reason::Failed(format!("read: {why:?}")))?;
    let Tick::Read { status, beat, frame } = tick else {
        // Count consecutive unsuccessful probes, not time spent blocked on an
        // IPC request. A collision just after a slow capture is not a dead writer.
        seen.unreadable_for += watching;
        if seen.unreadable_for >= acui_model::tuning::get().live_view_stale() {
            return Err(Reason::Failed("no stable header".to_owned()));
        }
        return Ok(None);
    };
    seen.unreadable_for = Duration::ZERO;
    if let LiveState::Ended { end } = status.state {
        return Err(Reason::Ended(end));
    }
    if beat == Beat::Stopped {
        return Err(Reason::Failed("writer heartbeat stopped".to_owned()));
    }
    Ok(Some((status, frame)))
}

/// What the video shows at `now`: a pause, a new frame, a picture gone still, or the wait for the
/// first. A window on its live video keeps a still screen's last frame: a still screen sends no
/// picture while the view stays `live` and its writer beats (`contracts/live-view.md:530-531`), and
/// a frame the screen still stands on may be pressed on however old it is (`:344-346`).
fn show(
    id: u64, pending: &Pending, seen: &mut Seen, status: LiveStatus, frame: Option<LiveFrameRead>,
    now: Instant, video: bool,
) -> Result<(), Reason> {
    let stale = acui_model::tuning::get().live_view_stale();
    if let LiveState::Paused { pause, .. } = status.state {
        if seen.last_frame.take().is_some() {
            seen.waiting_since = now;
        }
        if pause == LivePause::BackendNotStreaming {
            waiting(id, pending, &mut seen.state, seen.waiting_since, now);
        } else if seen.state != State::Paused(pause) {
            seen.state = State::Paused(pause);
            send(id, pending, State::Paused(pause), None);
        }
        return Ok(());
    }
    if let Some(frame) = frame {
        if !frame.from_stream {
            return Err(Reason::Failed("not a video frame".to_owned()));
        }
        seen.last_frame = Some(now);
        seen.state = State::Video;
        send(id, pending, State::Video, Some(picture(frame)?));
    } else if seen.state == State::Video
        && !video
        && seen.last_frame.is_some_and(|then| now.saturating_duration_since(then) >= stale)
    {
        seen.state = State::Stale;
        send(id, pending, State::Stale, None);
    } else if seen.last_frame.is_none() {
        waiting(id, pending, &mut seen.state, seen.waiting_since, now);
    }
    Ok(())
}

/// What a request on the live video shows the surface through while it waits.
struct Showing<'a> {
    pending: &'a Pending,
    closing: &'a AtomicBool,
    seen: &'a mut Seen,
    video: bool,
}

/// `ask` with a watch that shows every beat of the surface meanwhile, as the loop does between
/// requests, until the window closes or the surface ends: its answer, and why the window ends when
/// the surface said so meanwhile. The answer is the caller's to hand on first.
fn watched<T>(id: u64, showing: &mut Showing<'_>, ask: impl FnOnce(Watch<'_>) -> T) -> (T, Option<Reason>) {
    let beat = acui_model::tuning::get().live_view_beat();
    let mut ended = None;
    let answer = {
        let (pending, closing, video) = (showing.pending, showing.closing, showing.video);
        let seen = &mut *showing.seen;
        let mut watch = |tick: Result<Tick, NotOpened>| -> bool {
            if closing.load(Ordering::Acquire) {
                return false;
            }
            let shown = match header(seen, tick, beat) {
                Ok(Some((status, frame))) => show(id, pending, seen, status, frame, Instant::now(), video),
                Ok(None) => Ok(()),
                Err(reason) => Err(reason),
            };
            match shown {
                Ok(()) => true,
                Err(reason) => {
                    ended = Some(reason);
                    false
                }
            }
        };
        ask(&mut watch)
    };
    (answer, ended)
}

/// The claim of a window on its live video, as the loop keeps it.
struct OnVideo<'a> {
    claim: &'a mut Option<ControlState>,
    /// The claim is of the live video's kind.
    on_video: &'a mut bool,
    /// The frame of the last press refused `geometry_unknown`, none since a press was made.
    unknown_on: &'a mut Option<u64>,
}

impl OnVideo<'_> {
    /// The Runtime said that the control is over; the window goes on showing the video.
    fn over(&mut self, id: u64, view: &mut LiveView, error: Option<ControlError>) {
        view.forget_control();
        *self.claim = None;
        *self.on_video = false;
        *self.unknown_on = None;
        reply(id, Reply::Over(error));
    }
}

/// A refusal of control on the live video, in the log: its code, its word and its milliseconds, the
/// request's own detail; never a serial or a device's key.
fn log_refused(what: &str, error: &ControlError) {
    let said = &error.said;
    report::log(THREAD, &format!(
        "video {what}: {} {:?}, limit {:?} ms, elapsed {:?} ms, required {:?} ms; {}",
        error.code, said.part, said.limit_ms, said.elapsed_ms, said.required_ms, error.detail,
    ));
}

/// An answer of unknown effect: the window says so and ends, nothing sent again.
fn unknown(id: u64, error: ControlError, order: Option<Command>) -> Result<(), Reason> {
    log_refused("result unknown", &error);
    reply(id, Reply::Failed { error, order, lasts: false });
    Err(Reason::Failed("control ended".to_owned()))
}

/// Asks after the takeover on the live video: a poll, the window renewed first. Refused, whatever its
/// code, the control is over (Runtime 5ebf5782 `crates/runtime-host/src/host/live_control.rs:901-905`).
fn poll_video(id: u64, view: &mut LiveView, held: &mut OnVideo<'_>, showing: &mut Showing<'_>) -> Result<(), Reason> {
    let (result, ended) = watched(id, showing, |watch| view.poll_video(watch));
    match result {
        Ok(state) => {
            *held.claim = Some(state);
            reply(id, Reply::Claim(state));
        }
        Err(error) if error.unknown => return unknown(id, error, None),
        Err(error) => {
            log_refused("poll refused", &error);
            held.over(id, view, Some(error));
        }
    }
    ended.map_or(Ok(()), Err)
}

/// Hands the control on the live video back and takes the device over on captures in the same
/// window: the video cannot be pressed on any more (another display, a touch of another kind, a
/// place on the screen that no new frame gave; `contracts/live-view.md:425-430`).
fn recapture(
    id: u64, view: &mut LiveView, held: &mut OnVideo<'_>, showing: &mut Showing<'_>,
) -> Result<(), Reason> {
    let (released, ended) = watched(id, showing, |watch| view.release_video(watch));
    *held.claim = None;
    *held.on_video = false;
    *held.unknown_on = None;
    if let Some(reason) = ended {
        return Err(reason);
    }
    match released {
        Ok(()) => instruction(id, view, Some(Command::Take), held.claim, showing.closing),
        Err(error) if error.unknown => unknown(id, error, Some(Command::Take)),
        Err(error) => {
            log_refused("release refused", &error);
            held.over(id, view, Some(error));
            Ok(())
        }
    }
}

/// One request of the control on the live video (`take_over_video`, `press`, `presence`, a poll, a
/// wait cancelled), and what its refusal leads to (`acui_model::video_press`).
fn video_instruction(
    id: u64, view: &mut LiveView, order: Option<Command>, held: &mut OnVideo<'_>, showing: &mut Showing<'_>,
) -> Result<(), Reason> {
    match order {
        None => poll_video(id, view, held, showing),
        Some(Command::TakeVideo) => {
            let (result, ended) = watched(id, showing, |watch| view.take_over_video(watch));
            match result {
                Ok(state) => {
                    *held.claim = Some(state);
                    *held.on_video = true;
                    reply(id, Reply::Claim(state));
                }
                Err(error) if error.unknown => return unknown(id, error, order),
                Err(error) => {
                    log_refused("takeover refused", &error);
                    let refusal = video_press::refused(&error.code, error.said.part.as_deref());
                    match video_press::after_takeover(refusal) {
                        // The same window takes it over on captures at once (`live-view.md:428-429`).
                        AfterTakeover::Captures if ended.is_none() => {
                            reply(id, Reply::Captures(error));
                            return instruction(id, view, Some(Command::Take), held.claim, showing.closing);
                        }
                        _ => reply(id, Reply::Failed { error, order, lasts: true }),
                    }
                }
            }
            ended.map_or(Ok(()), Err)
        }
        Some(Command::Press(press)) => {
            let (result, ended) = watched(id, showing, |watch| {
                view.press(press.frame_seq, press.geometry_seq, press.gesture, watch)
            });
            match result {
                Ok(pressed) => {
                    *held.unknown_on = None;
                    if let Some(ControlState::Held { expires_at_unix_ms, .. }) = held.claim.as_mut() {
                        *expires_at_unix_ms = pressed.expires_at_unix_ms;
                    }
                    let picture = if pressed.pictured { "bound" } else { "none" };
                    report::log_quiet(THREAD, &format!("video press made, picture {picture}"));
                    reply(id, Reply::Pressed { expires_at_unix_ms: pressed.expires_at_unix_ms });
                }
                Err(error) if error.unknown => return unknown(id, error, order),
                Err(error) => {
                    log_refused("press refused", &error);
                    let refusal = video_press::refused(&error.code, error.said.part.as_deref());
                    let again_unknown = refusal == Refused::GeometryUnknown
                        && held.unknown_on.is_some_and(|frame_seq| press.frame_seq > frame_seq);
                    if refusal == Refused::GeometryUnknown {
                        *held.unknown_on = Some(held.unknown_on.map_or(press.frame_seq, |seq| seq.max(press.frame_seq)));
                    }
                    match video_press::after_press(refusal, again_unknown) {
                        AfterPress::Over => held.over(id, view, Some(error)),
                        AfterPress::Confirm => {
                            reply(id, Reply::Failed { error, order, lasts: true });
                            if ended.is_none() {
                                return poll_video(id, view, held, showing);
                            }
                        }
                        AfterPress::Captures => {
                            reply(id, Reply::Captures(error));
                            if ended.is_none() {
                                return recapture(id, view, held, showing);
                            }
                        }
                        AfterPress::Again | AfterPress::NewGeometry | AfterPress::NewFrame => {
                            reply(id, Reply::Failed { error, order, lasts: true });
                        }
                    }
                }
            }
            ended.map_or(Ok(()), Err)
        }
        Some(Command::Presence) => {
            let (result, ended) = watched(id, showing, |watch| view.presence(watch));
            match result {
                Ok(present) => {
                    if let Some(ControlState::Held { expires_at_unix_ms, .. }) = held.claim.as_mut() {
                        *expires_at_unix_ms = present.expires_at_unix_ms;
                    }
                    reply(id, Reply::Present {
                        expires_at_unix_ms: present.expires_at_unix_ms,
                        renewed: present.renewed,
                    });
                }
                Err(error) if error.unknown => return unknown(id, error, order),
                Err(error) => {
                    log_refused("presence refused", &error);
                    let refusal = video_press::refused(&error.code, error.said.part.as_deref());
                    match video_press::after_presence(refusal) {
                        AfterPresence::Over => held.over(id, view, Some(error)),
                        AfterPresence::Confirm => {
                            reply(id, Reply::Failed { error, order, lasts: true });
                            if ended.is_none() {
                                return poll_video(id, view, held, showing);
                            }
                        }
                        AfterPresence::Nothing => reply(id, Reply::Failed { error, order, lasts: true }),
                    }
                }
            }
            ended.map_or(Ok(()), Err)
        }
        Some(Command::Release) => {
            let (result, ended) = watched(id, showing, |watch| view.release_video(watch));
            *held.claim = None;
            *held.on_video = false;
            *held.unknown_on = None;
            match result {
                Ok(()) => reply(id, Reply::Released),
                Err(error) if error.unknown => return unknown(id, error, order),
                Err(error) => {
                    log_refused("release refused", &error);
                    held.over(id, view, Some(error));
                }
            }
            ended.map_or(Ok(()), Err)
        }
        Some(Command::Close) => Ok(()),
        // Captures are the other worker's.
        Some(Command::Take | Command::Refresh | Command::Input(..)) => {
            instruction(id, view, order, held.claim, showing.closing)
        }
    }
}

/// While held on the live video, the surface paused by a host too busy, a fence or a loan: the Runtime
/// hands the device back then (Runtime 5ebf5782 `crates/runtime-host/src/host/live_view.rs:1422-1430`,
/// `live_control.rs:687-750`), and only a poll says so.
fn hands_back(state: LiveState) -> bool {
    matches!(
        state,
        LiveState::Paused { pause: LivePause::HostBusy | LivePause::InstanceFenced | LivePause::DeviceLent, .. }
    )
}

fn read(
    id: u64, view: &mut LiveView, commands: Receiver<Command>, closing: &AtomicBool, pending: &Pending,
) -> Result<(), Reason> {
    // The settings file's times (`acui_model::tuning`): the beat, how long the heartbeat may stand
    // still (`live_view_stale_ms`), how often a claim is asked after (`device_window_claim_poll_ms`),
    // and on the live video how often a takeover that waits is (`device_window_video_poll_seconds`).
    let tuned = acui_model::tuning::get();
    let video = view.video_control();
    let mut seen = Seen {
        unreadable_for: Duration::ZERO,
        waiting_since: Instant::now(),
        last_frame: None,
        state: State::Opening,
    };
    let mut claim: Option<ControlState> = None;
    let mut on_video = false;
    let mut unknown_on = None;
    let mut poll_at = seen.waiting_since;
    // Held on captures, the grant's deadline as last answered moves with a person's refresh or
    // gesture (`acui_model::window_capture`): asked after each, and once more as it comes, before the
    // window says control ended. A poll renews nothing.
    let mut acted = false;
    loop {
        let captures = !on_video && matches!(claim, Some(ControlState::Held { .. }));
        // The header about every half frame at the cap while video comes (`live_view_beat`), and every
        // 40 ms while none does or control is held on captures.
        let interval = if seen.state == State::Video && !captures {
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
        // On captures a wait that ran out ends the window; on the live video the next poll says so,
        // and the window goes on (`live_view_control_expired`, Runtime 5ebf5782
        // `crates/runtime-host/src/host/live_control.rs:371-374`).
        if let Some(ControlState::Waiting { expires_at_unix_ms }) = claim {
            if !on_video && now_ms() >= expires_at_unix_ms {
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
        let mut held = OnVideo { claim: &mut claim, on_video: &mut on_video, unknown_on: &mut unknown_on };
        let mut showing = Showing { pending, closing, seen: &mut seen, video };
        // Before any instruction: the source refuses one past the deadline it last read.
        if let Some(ControlState::Held { expires_at_unix_ms, .. }) = *held.claim {
            if *held.on_video {
                // The end last answered has come: ask whether the grant still holds, since a press
                // refused just before the finger renewed it without saying so (`live-view.md:371-372`).
                if order.is_none() && now_ms() >= expires_at_unix_ms && now >= poll_at {
                    poll_at = now + tuned.device_window_claim_poll();
                    poll_video(id, view, &mut held, &mut showing)?;
                    if closing.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    continue;
                }
            } else if window_capture::ask_grant(now_ms(), expires_at_unix_ms, acted) {
                acted = false;
                instruction(id, view, None, held.claim, closing)?;
                if closing.load(Ordering::Acquire) {
                    return Ok(());
                }
                if held.claim.is_some_and(|state| window_capture::grant_ended(now_ms(), deadline(state))) {
                    reply(id, Reply::Expired { held: true });
                    return Err(Reason::Failed("control expired".to_owned()));
                }
            }
        }
        let now = Instant::now();
        let poll = match *held.claim {
            // On the live video: at its own pace, and once its deadline, an upper bound, has come.
            Some(ControlState::Waiting { expires_at_unix_ms }) if *held.on_video => {
                now >= poll_at || now_ms() >= expires_at_unix_ms
            }
            Some(ControlState::Waiting { .. }) => now >= poll_at,
            _ => false,
        };
        if order.is_some() || poll {
            let of_video = matches!(order, Some(Command::TakeVideo | Command::Press(_) | Command::Presence))
                || (*held.on_video && matches!(order, None | Some(Command::Release)));
            if of_video {
                video_instruction(id, view, order, &mut held, &mut showing)?;
            } else {
                instruction(id, view, order, held.claim, closing)?;
            }
            if closing.load(Ordering::Acquire) {
                return Ok(());
            }
            acted |= matches!(order, Some(Command::Refresh | Command::Input(..)));
            let waiting_on_video = *held.on_video && matches!(*held.claim, Some(ControlState::Waiting { .. }));
            poll_at = Instant::now() + if waiting_on_video {
                tuned.device_window_video_poll()
            } else {
                tuned.device_window_claim_poll()
            };
            // Released on captures, the window's video comes anew; the live video never stopped.
            if matches!(order, Some(Command::Release)) && !of_video {
                seen.state = State::Opening;
                seen.waiting_since = Instant::now();
                seen.last_frame = None;
            }
            continue;
        }
        let on_live_video = *held.on_video && matches!(*held.claim, Some(ControlState::Held { .. }));
        let tick = view.tick(now);
        let Some((status, frame)) = header(showing.seen, tick, watching)? else { continue };
        if captures {
            // A grant is not a video stream. Only a verified refresh reaches the window. The
            // surface following no work, or video on it again, is the Runtime taking the control
            // back by itself (its sweep, a lease lost, a group no longer available): it resumes the
            // window's video as it detaches the control. Ask it why at once, at the claim poll's
            // pace at most, and the window says that control ended.
            let following = matches!(status.state, LiveState::FollowingWork { .. });
            let video_frame = frame.as_ref().is_some_and(|frame| frame.from_stream);
            if window_capture::taken_back(following, video_frame) && now >= poll_at {
                acted = true;
                poll_at = now + tuned.device_window_claim_poll();
            }
            continue;
        }
        if on_live_video && hands_back(status.state) && now >= poll_at {
            poll_at = now + tuned.device_window_claim_poll();
            show(id, pending, showing.seen, status, frame, now, video)?;
            poll_video(id, view, &mut held, &mut showing)?;
            continue;
        }
        show(id, pending, showing.seen, status, frame, now, video)?;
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
