// SPDX-License-Identifier: GPL-3.0-only
//! A worker owns both the IPC connection and the mapping. Only the most recent unpainted
//! frame may wait for the event loop, and only a frame from this particular video window.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acui_source::live_view::{Beat, LivePause, LiveState, LiveView, Tick, HEARTBEAT_STALE};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::{Picture, State, Target, THREAD};
use crate::{report, ui};

type Pending = Arc<Mutex<Option<(State, Option<Picture>)>>>;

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

pub(super) fn run(id: u64, root: PathBuf, target: Target, stop: Receiver<()>) {
    let pending = Pending::default();
    if !matches!(stop.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
        return;
    }
    let mut view = match LiveView::open_window(
        &root, &target.alias, target.key, &target.epoch,
        || matches!(stop.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)),
    ) {
        Ok(Some(view)) => view,
        Ok(None) => return,
        Err(why) => {
            report::log(THREAD, &format!("window {id} could not open: {why:?}"));
            send(id, &pending, State::Failed(why), None);
            return;
        }
    };
    let view_id = view.opened().view_id;
    report::log_quiet(THREAD, &format!("window {id} opened view {view_id}"));
    let ended = match read(id, &mut view, stop, &pending) {
        Ok(()) => false,
        Err(reason) => {
            report::log(THREAD, &format!("view {view_id} ended: {reason}"));
            send(id, &pending, State::Lost, None);
            matches!(reason, Reason::Ended(_))
        }
    };
    // A terminal header is the Runtime's own end record. The connection is dropped in
    // either case. An unknown close is not retried on another connection.
    if !ended {
        match view.close() {
            Ok((sent, skipped)) => report::log_quiet(
                THREAD, &format!("view {view_id} closed: {sent} delivered, {skipped} dropped"),
            ),
            Err(error) => {
                report::log(THREAD, &format!("view {view_id} close not confirmed: {error:?}"));
                report::post(THREAD, || {
                    if let Some(ui) = ui::current() {
                        ui.device_windows.close_unconfirmed.set(true);
                        ui.paint_notices();
                    }
                });
            }
        }
    }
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

fn read(id: u64, view: &mut LiveView, stop: Receiver<()>, pending: &Pending) -> Result<(), Reason> {
    let mut unreadable_for = Duration::ZERO;
    let mut waiting_since = Instant::now();
    let mut last_frame = None;
    let mut state = State::Opening;
    loop {
        let interval = if state == State::Video { 8 } else { 40 };
        let started = Instant::now();
        match stop.recv_timeout(Duration::from_millis(interval)) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        let watching = started.elapsed();
        view.renew_if_due(Instant::now()).map_err(|why| Reason::Failed(format!("renew: {why:?}")))?;
        let now = Instant::now();
        let tick = view.tick(now).map_err(|why| Reason::Failed(format!("read: {why:?}")))?;
        let Tick::Read { status, beat, frame } = tick else {
            // Count consecutive unsuccessful probes, not time blocked on renewal.
            unreadable_for += watching;
            if unreadable_for >= HEARTBEAT_STALE {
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
        if let Some(mut frame) = frame {
            let expected = u64::from(frame.width) * u64::from(frame.height) * 4;
            if !frame.from_stream || expected == 0 || frame.pixels.len() as u64 != expected {
                return Err(Reason::Failed("invalid video frame".to_owned()));
            }
            let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                &frame.pixels, frame.width, frame.height,
            );
            frame.pixels = Vec::new();
            last_frame = Some(now);
            state = State::Video;
            send(id, pending, State::Video, Some(Picture { frame, pixels }));
        } else if state == State::Video
            && last_frame.is_some_and(|then| now.saturating_duration_since(then) >= HEARTBEAT_STALE)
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
    if now.saturating_duration_since(since) >= Duration::from_secs(10) {
        if *state != State::Waiting {
            *state = State::Waiting;
            send(id, pending, State::Waiting, None);
        }
    } else if *state != State::Opening {
        *state = State::Opening;
        send(id, pending, State::Opening, None);
    }
}
