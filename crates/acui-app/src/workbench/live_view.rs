// SPDX-License-Identifier: GPL-3.0-only
//! The workbench's live view thread (`acui-live-view`; Runtime 0.12.182 on, `runtime-client` 34;
//! the coordinator's rulings of 12-20). It follows the device of the application whose picture
//! shows, the one the event loop names (`sync`), and nothing while it names none: it opens a view
//! of it (`acui_source::live_view::LiveView`), renews its lease, reads the surface's header a beat
//! at a time and the newest frame when it is new, and hands that to the event loop ready to show,
//! the newest only, so the event loop does no I/O and copies no more than once.
//!
//! Once a view is open the picture thread (`preview`), whose frames are on the disk, follows
//! nothing for that application (`Model::preview_target`, item 6 of the rulings). When the view
//! cannot be opened, or ends with a word that does not open it again (`LiveEnd::after`), or opens
//! too often within a minute (`ReopenPace`), it is down, and the stored picture comes back with
//! why. A view that lapsed, lost its connection, outgrew its surface, or whose writer stopped
//! beating, opens again at the pace's leave. Nothing here writes: the four requests are reads, of
//! which the Runtime records only that a view opened and that it ended (Runtime live view S5,
//! `ledger` 20), so each view opened again leaves two more records; the pixels never touch a file.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};
use std::io;

use acui_source::live_view::{
    AfterEnd, Beat, EmptyPreview, LiveFrameRead, LiveState, LiveStatus, LiveView, NotOpened, Opened, Reopen,
    ReopenPace, Tick,
};
use acui_source::reads_45::Reads45;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::paint;
use super::picture::{LiveDown, LiveFrameSeen};
use crate::launcher::spawn_worker;
use crate::report;
use crate::ui::Ui;

/// The thread's name, also what its lines in the technical log are under.
pub const THREAD: &str = "acui-live-view";

/// How often the surface's header is read while the view's own source gives no frames. While
/// frames come at the cap it is about half a frame's time at `live_view_max_fps` of the settings
/// file, 8 ms at sixty a second (`acui_model::tuning`, `live_view_beat`).
const BEAT_QUIET: Duration = Duration::from_millis(50);

/// What the event loop tells the thread.
pub enum Order {
    /// Follow the device of `alias` from now on, under `generation`.
    Follow { generation: u64, alias: String },
    /// Follow nothing.
    Stop,
}

/// What the thread hands to the event loop, under the generation it was for.
enum Seen {
    Opened { alias: String, opened: Opened },
    Status { alias: String, status: LiveStatus, empty: Option<Weak<EmptyPreview>> },
    Frame { alias: String, seen: LiveFrameSeen, pixels: SharedPixelBuffer<Rgba8Pixel> },
    Down { alias: String, why: LiveDown },
}

/// A frame ready that the event loop has not taken yet: only the newest waits.
type Waiting = Arc<Mutex<Option<(u64, Seen)>>>;

pub fn spawn(root: PathBuf) -> io::Result<Sender<Order>> {
    let (sender, orders) = mpsc::channel();
    spawn_worker(THREAD, move || run(&root, &orders))?;
    Ok(sender)
}

/// The device followed: its view while one is open, the pace of its opens, whether it is down
/// for good until the device is picked again, the status last handed over, and since when the
/// view has shown frames.
struct Following {
    generation: u64,
    alias: String,
    view: Option<LiveView>,
    pace: ReopenPace,
    open_at: Instant,
    given_up: bool,
    status: Option<LiveStatus>,
    showing_since: Option<Instant>,
}

fn run(root: &Path, orders: &Receiver<Order>) {
    let waiting: Waiting = Arc::new(Mutex::new(None));
    let mut following: Option<Following> = None;
    // Runtime 0.12.198: whether the views of an owner epoch's Runtime read the values of
    // `runtime-client` 45, judged once per epoch for every device this thread follows.
    let mut reads_45 = Reads45::default();
    loop {
        let wait = match &following {
            Some(Following { view: Some(_), status, .. }) => match status.as_ref().map(|s| s.state) {
                Some(LiveState::Live) | None => acui_model::tuning::get().live_view_beat(),
                Some(_) => BEAT_QUIET,
            },
            Some(Following { view: None, given_up: false, open_at, .. }) => {
                open_at.saturating_duration_since(Instant::now())
            }
            _ => Duration::from_secs(3600),
        };
        match orders.recv_timeout(wait) {
            Ok(order) => {
                if let Some(old) = following.take() {
                    close(old);
                }
                if let Order::Follow { generation, alias } = order {
                    following = Some(Following {
                        generation,
                        alias,
                        view: None,
                        pace: ReopenPace::default(),
                        open_at: Instant::now(),
                        given_up: false,
                        status: None,
                        showing_since: None,
                    });
                }
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(old) = following.take() {
                    close(old);
                }
                return;
            }
        }
        if let Some(following) = following.as_mut() {
            beat(root, following, &waiting, &mut reads_45);
        }
    }
}

/// Ends the view of a device no longer followed, and says so in the log.
fn close(following: Following) {
    let Some(view) = following.view else {
        return;
    };
    let view_id = view.opened().view_id;
    let line = match view.close() {
        Ok((delivered, dropped)) => format!(
            "view {view_id} of {} closed: {delivered} frames written, {dropped} left out",
            following.alias
        ),
        Err(failure) => format!(
            "view {view_id} of {} not closed ({} {}): it ends with its connection",
            following.alias, failure.code, failure.operation
        ),
    };
    report::log_quiet(THREAD, &line);
}

/// One beat of the device followed: an open when one is due, else the view's lease and header.
fn beat(root: &Path, following: &mut Following, waiting: &Waiting, reads_45: &mut Reads45) {
    let now = Instant::now();
    let Some(view) = following.view.as_mut() else {
        if following.given_up || now < following.open_at {
            return;
        }
        open(root, following, now, reads_45);
        return;
    };
    if let Err(failure) = view.renew_if_due(now) {
        let line = format!(
            "view {} of {}: the lease was not renewed ({} {}); opened again",
            view.opened().view_id,
            following.alias,
            failure.code,
            failure.operation
        );
        report::log_quiet(THREAD, &line);
        again(following, now);
        return;
    }
    match view.tick(now) {
        Ok(Tick::NotRead) => {}
        Ok(Tick::Read { status, beat, frame }) => {
            let changed = following.status != Some(status);
            let empty = if changed {
                match view.watch_empty(status) {
                    Ok(watch) => watch,
                    Err(why) => {
                        report::log(THREAD, &format!("empty preview window unavailable: {why}"));
                        None
                    }
                }
            } else {
                None
            };
            if let Some(frame) = frame {
                hand_frame(following, frame, waiting);
                let since = *following.showing_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= acui_model::tuning::get().live_view_reopen_window() {
                    following.pace.settled();
                }
            }
            if changed {
                following.status = Some(status);
                post(following.generation, Seen::Status { alias: following.alias.clone(), status, empty });
            }
            if let LiveState::Ended { end } = status.state {
                let line = format!("view of {} ended: {end:?}", following.alias);
                report::log_quiet(THREAD, &line);
                match end.after() {
                    AfterEnd::Reopen => again(following, now),
                    AfterEnd::FallBack => down(following, LiveDown::Ended(end)),
                }
            } else if beat == Beat::Stopped {
                let line = format!(
                    "view of {}: its heartbeat stood still; opened again",
                    following.alias
                );
                report::log_quiet(THREAD, &line);
                again(following, now);
            }
        }
        Err(why) => {
            report::log(THREAD, &format!("view of {} failed: {why:?}; opened again", following.alias));
            again(following, now);
        }
    }
}

/// Opens a view of the device followed, at the pace's leave.
fn open(root: &Path, following: &mut Following, now: Instant, reads_45: &mut Reads45) {
    match following.pace.allows(now) {
        Reopen::Now => {}
        Reopen::After(wait) => {
            following.open_at = now + wait;
            return;
        }
        Reopen::GiveUp => {
            down(following, LiveDown::GaveUp);
            return;
        }
    }
    following.pace.opened(now);
    match LiveView::open(root, &following.alias, now, reads_45) {
        Ok(view) => {
            let opened = view.opened().clone();
            let line = format!(
                "view {} of {} opened: {:?}, {} at most {} frames a second ({:?}), {} bytes mapped",
                opened.view_id,
                following.alias,
                opened.source,
                opened.capture_backend,
                opened.fps_cap,
                opened.cap_reason,
                opened.surface_bytes
            );
            report::log_quiet(THREAD, &line);
            following.view = Some(view);
            following.status = None;
            following.showing_since = None;
            post(following.generation, Seen::Opened { alias: following.alias.clone(), opened });
        }
        Err(why) => {
            let line = format!("no view of {}: {why:?}", following.alias);
            if lasting(&why) {
                report::log_quiet(THREAD, &line);
                down(following, LiveDown::NotOpened(why));
            } else {
                report::log(THREAD, &format!("{line}; tried again"));
                post(
                    following.generation,
                    Seen::Down { alias: following.alias.clone(), why: LiveDown::NotOpened(why) },
                );
                following.open_at = now;
            }
        }
    }
}

/// Whether no view of this device is to be asked again until it is picked again: a Runtime that
/// takes none, a platform that maps none, or the Runtime's own refusal of this device.
fn lasting(why: &NotOpened) -> bool {
    match why {
        NotOpened::RuntimeTooOld(_) | NotOpened::RevisionUnread(_) | NotOpened::Platform => true,
        NotOpened::Refused(failure) => failure.runtime_code.is_some(),
        NotOpened::NoConnection(_) | NotOpened::Surface(_) => false,
    }
}

/// The view is let go, its connection with it, and opened again at the pace's leave; the stored
/// picture shows meanwhile.
fn again(following: &mut Following, now: Instant) {
    following.view = None;
    following.status = None;
    following.showing_since = None;
    following.open_at = now;
    post(following.generation, Seen::Down { alias: following.alias.clone(), why: LiveDown::Reopening });
}

/// The view is down until the device is picked again; its connection goes with it.
fn down(following: &mut Following, why: LiveDown) {
    following.view = None;
    following.given_up = true;
    following.status = None;
    post(following.generation, Seen::Down { alias: following.alias.clone(), why });
}

/// A frame for the event loop, which takes only the newest of those it has not taken yet.
fn hand_frame(following: &Following, frame: LiveFrameRead, waiting: &Waiting) {
    let expected = u64::from(frame.width) * u64::from(frame.height) * 4;
    if frame.pixels.len() as u64 != expected {
        let line = format!(
            "frame {} of {}: {} bytes for {} x {}; not shown",
            frame.frame_seq,
            following.alias,
            frame.pixels.len(),
            frame.width,
            frame.height
        );
        report::log(THREAD, &line);
        return;
    }
    let pixels =
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&frame.pixels, frame.width, frame.height);
    let seen = LiveFrameSeen {
        captured_at_ms: frame.captured_at_unix_ms,
        session_alias: frame.session_alias,
        size: (frame.width, frame.height),
        run_id: frame.run_id,
    };
    let first = waiting
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace((
            following.generation,
            Seen::Frame { alias: following.alias.clone(), seen, pixels },
        ))
        .is_none();
    if first {
        let waiting = Arc::clone(waiting);
        report::post(THREAD, move || {
            let held = waiting.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some((generation, seen)) = held {
                landed(generation, seen);
            }
        });
    }
}

fn post(generation: u64, seen: Seen) {
    report::post(THREAD, move || landed(generation, seen));
}

/// Starts or stops following on what the window shows now (`Model::live_target`). Called by
/// `preview::sync`, the one way an order goes to the picture thread, so the two follow one
/// application.
pub fn sync(ui: &Ui) {
    let target = ui.model.borrow().window_target();
    let changed = ui.model.borrow_mut().pictures_mut().live_sync(target);
    let Some((generation, alias)) = changed else {
        return;
    };
    let order = match alias {
        Some(alias) => Order::Follow { generation, alias },
        None => Order::Stop,
    };
    let sent =
        ui.reading.borrow_mut().as_mut().map_or(Ok(()), |reading| reading.send_live_view(order));
    if let Err(why) = sent {
        report::log(THREAD, &format!("no live view thread: {why}"));
        ui.model.borrow_mut().pictures_mut().live_lost(why);
    }
}

/// What the thread handed over, on the event loop: one of another generation is let go.
fn landed(generation: u64, seen: Seen) {
    let Some(ui) = crate::ui::current() else {
        return;
    };
    match seen {
        Seen::Opened { alias, opened } => {
            if ui.model.borrow_mut().pictures_mut().live_opened(&alias, generation, opened) {
                // The picture thread lets go of it once the first frame lands (`Seen::Frame`).
                super::preview::sync(&ui);
                paint::picture(&ui);
            }
        }
        Seen::Status { alias, status, empty } => {
            if ui.model.borrow_mut().pictures_mut().live_status(&alias, generation, status, empty) {
                // Into or out of `host_busy` the live frame or the stored picture shows
                // (`Pictures::live_frame_of`): the picture thread follows by it now, not at the
                // next `Status` read's landing, which syncs it too, every 3 s.
                super::preview::sync(&ui);
                paint::picture(&ui);
            }
        }
        Seen::Frame { alias, seen, pixels } => {
            let shown = ui.model.borrow_mut().pictures_mut().live_frame(&alias, generation, seen);
            if let Some(first) = shown {
                paint::picture_pixels(&ui, pixels);
                if first {
                    // The first frame of the view: the picture thread lets go of it now.
                    super::preview::sync(&ui);
                    paint::picture(&ui);
                }
            }
        }
        Seen::Down { alias, why } => {
            if ui.model.borrow_mut().pictures_mut().live_down(&alias, generation, why) {
                // The picture thread follows it again.
                super::preview::sync(&ui);
                paint::picture(&ui);
            }
        }
    }
}
