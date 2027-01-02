// SPDX-License-Identifier: GPL-3.0-only
//! A device window owns one video connection. It is independent of the workbench selection
//! and of the worker that follows the preview. A dropped connection never reopens on a new owner.

mod reader;
mod control;
mod video;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acui_model::shown_frame::{FrameKey, OnScreen};
use acui_source::live_view::{offers_empty_window, LiveFrameRead, LivePause, NotOpened, WindowFailure};
use acui_source::workbench::InstanceKey;
use slint::language::{PointerEvent, PointerEventButton, PointerEventKind};
use slint::{CloseRequestResponse, ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer};

use crate::report;
use crate::strings::{fill, Labels};
use crate::ui::{self, Ui};
use crate::workbench::picture::EmptyStamp;
use crate::{DeviceWindow, Look, Scale};

const THREAD: &str = "acui-device-window";

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub alias: String,
    pub key: InstanceKey,
    pub epoch: String,
}

#[derive(PartialEq, Eq)]
struct Entry {
    target: Target,
    empty: Option<EmptyStamp>,
}

#[derive(Default)]
pub(crate) struct Windows {
    next: Cell<u64>,
    offered: RefCell<Option<Entry>>,
    opening: Cell<Option<(Entry, ())>>,
    open: RefCell<BTreeMap<u64, Rc<Panel>>>,
    // A dismissed panel can still be waiting for its one close receipt.
    reading: RefCell<BTreeSet<u64>>,
    readers: RefCell<Vec<JoinHandle<()>>>,
    open_unconfirmed: RefCell<Option<WindowFailure>>,
    pub close_unconfirmed: Cell<bool>,
    pub control_unconfirmed: Cell<bool>,
    /// A window closed to be opened again (its live video may hang): its id and device, opened anew
    /// once its reader has closed its view.
    reopen: RefCell<Option<(u64, Target)>>,
}

struct Panel {
    id: u64,
    window: DeviceWindow,
    target: Target,
    mapped: Cell<bool>,
    closing: Cell<bool>,
    stop: Arc<AtomicBool>,
    control: control::Controls,
    state: RefCell<State>,
    // The identity, size and geometry of the picture last set on the image, without a second
    // pixel copy. Set is not yet drawn: `on_screen` is the video frame a finished draw showed.
    shown: RefCell<Option<LiveFrameRead>>,
    // For a press on the live video: written only by the render notifier's finished draws
    // (`control::install_display`) and cleared as soon as the image holds no video. A panel's
    // target never changes; another target is another panel, with nothing on screen.
    on_screen: RefCell<OnScreen>,
}

#[derive(Debug, PartialEq, Eq)]
enum State {
    Opening,
    Waiting,
    Video,
    Stale,
    Paused(LivePause),
    Failed(WindowFailure),
    Lost,
}

struct Picture {
    frame: LiveFrameRead,
    pixels: SharedPixelBuffer<Rgba8Pixel>,
}

// Slint also synthesizes left-button edges for touch. Require the mouse marker on
// both edges and compare the actual action, not a button label.
fn mouse<K: Eq, P>(
    pending: &Cell<Option<(K, P)>>, event: PointerEvent, target: Option<K>, origin: P,
) -> Option<(K, P)> {
    let mut held = pending.take();
    let left = event.button == PointerEventButton::Left
        && matches!(event.kind, PointerEventKind::Down | PointerEventKind::Up);
    let finished = acui_model::window_gesture::mouse_edge(
        &mut held, event.touch_finger_id, left, event.kind == PointerEventKind::Down, target, origin,
    );
    pending.set(held);
    finished
}

impl Windows {
    pub fn cancel_open(&self) {
        self.opening.set(None);
    }

    pub fn open_warning(&self, labels: &Labels) -> Option<String> {
        self.open_unconfirmed.borrow().as_ref().map(|why| open_error(labels, why))
    }

    // Neither the image nor a different selection can bypass an unresolved window.
    // Include the gap between hiding its panel and receiving its reader's conclusion.
    fn opening_blocked(&self) -> bool {
        if self.open_unconfirmed.borrow().is_some() || self.close_unconfirmed.get() {
            return true;
        }
        let open = self.open.borrow();
        self.reading.borrow().iter().any(|id| {
            open.get(id).is_none_or(|panel| {
                !panel.mapped.get() || panel.closing.get() || *panel.state.borrow() == State::Lost
            })
        })
    }

    fn empty_entry(&self, ui: &Ui) -> Option<Entry> {
        let launcher = ui.launcher.as_ref().ok()?;
        // As the status read: a run checked against a root, in root mode or from a standard pair
        // of acui.toml (`place::checked_root`), every connection passing that check.
        if !offers_empty_window(launcher.checked_root.as_deref()) {
            return None;
        }
        let window = ui.workbench()?;
        if window.get_picture_ready() || !window.window().is_visible() || window.window().is_minimized()
            || window.get_page() != crate::WorkbenchPage::Main
            || window.get_right_tab() != crate::WorkbenchTab::Picture
            || window.get_rescue().rules_open || window.get_device_page()
            || window.get_picture_withdrawn()
            || self.control_unconfirmed.get()
        {
            return None;
        }
        let (target, stamp) = ui.model.borrow().empty_window()?;
        if window.get_picture_account() != target.alias.as_str()
            || self.open.borrow().values().any(|panel| panel.target == target)
        {
            return None;
        }
        Some(Entry { target, empty: Some(stamp) })
    }

    /// Refresh from local evidence only, including as a heartbeat ages out.
    pub fn paint_empty(&self, ui: &Ui) {
        let Some(window) = ui.workbench() else { return };
        let blocked = self.opening_blocked();
        if window.get_device_open_blocked() != blocked {
            self.cancel_open();
            window.set_device_open_blocked(blocked);
        }
        let entry = if blocked { None } else { self.empty_entry(ui) };
        if *self.offered.borrow() != entry {
            self.cancel_open();
            let visible = entry.is_some();
            self.offered.replace(entry);
            window.set_offer_empty_window(visible);
        }
    }

    pub fn open(&self, ui: &Ui, event: PointerEvent, from_empty: bool) {
        if self.opening_blocked() {
            self.cancel_open();
            self.paint_empty(ui);
            return;
        }
        let current = if from_empty {
            self.empty_entry(ui).filter(|entry| self.offered.borrow().as_ref() == Some(entry))
        } else {
            ui.model.borrow().window_target().map(|target| Entry { target, empty: None })
        };
        let unavailable = !from_empty && current.is_none() && event.kind == PointerEventKind::Up;
        let Some((entry, ())) = mouse(&self.opening, event, current, ()) else {
            if from_empty {
                self.paint_empty(ui);
            } else if unavailable {
                ui.notices.borrow_mut().window = Some(ui.labels().device_unavailable.to_owned());
                ui.paint_notices();
            }
            return;
        };
        self.launch(ui, entry.target, from_empty);
    }

    /// Shows the window of `target` that is open, or opens one with its own connection and reader.
    fn launch(&self, ui: &Ui, target: Target, from_empty: bool) {
        let existing = self.open.borrow().values().find(|panel| {
            !panel.closing.get() && panel.target == target
                && !matches!(*panel.state.borrow(), State::Failed(_) | State::Lost)
        }).cloned();
        if let Some(panel) = existing {
            if from_empty {
                return;
            }
            panel.window.window().set_minimized(false);
            ui.window_shown(panel.window.show());
            return;
        }
        let Ok(launcher) = &ui.launcher else {
            ui.paint_notices();
            return;
        };
        let window = match DeviceWindow::new() {
            Ok(window) => window,
            Err(error) => {
                ui.window_shown(Err(error));
                return;
            }
        };
        let id = self.next.get();
        self.next.set(id + 1);
        let (sender, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let asking = Arc::new(AtomicBool::new(false));
        let panel = Rc::new(Panel {
            id,
            window,
            target: target.clone(),
            mapped: Cell::new(false),
            closing: Cell::new(false),
            stop: Arc::clone(&stop),
            control: control::Controls::new(sender, Arc::clone(&asking)),
            state: RefCell::new(State::Opening),
            shown: RefCell::new(None),
            on_screen: RefCell::new(OnScreen::default()),
        });
        panel.refresh(ui);
        control::install(&panel);
        let weak = Rc::downgrade(&panel);
        panel.window.window().on_close_requested(move || {
            if let Some(panel) = weak.upgrade() {
                panel.dismiss(false);
            }
            CloseRequestResponse::HideWindow
        });
        if let Err(error) = panel.window.show() {
            ui.window_shown(Err(error));
            return;
        }
        ui.window_shown(Ok(()));
        self.open.borrow_mut().insert(id, Rc::clone(&panel));
        self.reap(false);
        let root = launcher.state_root.clone();
        let start = thread::Builder::new().name(THREAD.to_owned()).spawn(move || {
            let finish = reader::run(id, root, target, receiver, stop, asking);
            report::post(THREAD, move || {
                if let Some(ui) = ui::current() {
                    ui.device_windows.finished(&ui, id, finish);
                }
            });
        });
        match start {
            Ok(worker) => {
                self.reading.borrow_mut().insert(id);
                self.readers.borrow_mut().push(worker);
            }
            Err(error) => {
                report::log(THREAD, &format!("reader thread: {error}"));
                panel.update(ui, State::Lost, None);
            }
        }
        self.paint_empty(ui);
    }

    fn finished(&self, ui: &Ui, id: u64, finish: reader::Finish) {
        let done = matches!(finish, reader::Finish::Done);
        // Latch the result before retiring this reader, even if the panel is gone.
        match finish {
            reader::Finish::Done => {}
            reader::Finish::OpenFailed(why) => {
                if why.unconfirmed() {
                    self.open_unconfirmed.borrow_mut().get_or_insert_with(|| why.clone());
                    ui.paint_notices();
                }
                let panel = self.open.borrow().get(&id).cloned();
                if let Some(panel) = panel {
                    panel.update(ui, State::Failed(why), None);
                }
            }
            reader::Finish::CloseUnknown => {
                self.close_unconfirmed.set(true);
                ui.paint_notices();
            }
        }
        self.reading.borrow_mut().remove(&id);
        // A window closed to be opened again opens once its view is closed, nothing unresolved.
        let again = self.reopen.borrow().as_ref().is_some_and(|(closed, _)| *closed == id);
        if again {
            if let Some((_, target)) = self.reopen.take() {
                if done && !self.opening_blocked() {
                    self.launch(ui, target, false);
                } else {
                    report::log(THREAD, &format!("window {id} not opened again: its close did not settle"));
                }
            }
        }
        self.paint_empty(ui);
    }

    pub fn refresh(&self, ui: &Ui) {
        for panel in self.open.borrow().values() {
            panel.refresh(ui);
        }
    }

    fn reap(&self, all: bool) {
        let mut readers = self.readers.borrow_mut();
        for index in (0..readers.len()).rev() {
            if (all || readers[index].is_finished()) && readers.swap_remove(index).join().is_err() {
                report::log(THREAD, "the video reader exited unexpectedly");
            }
        }
    }

    /// After the event loop: request every close before waiting for the readers' final receipts.
    pub fn close_all(&self) {
        for (_, panel) in self.open.take() {
            panel.stop();
            if let Err(error) = panel.window.hide() {
                report::log(THREAD, &format!("hide: {error}"));
            }
        }
        self.reap(true);
    }
}

impl Panel {
    /// When held, returning the device also withdraws the window's stream demand.
    /// Stop input synchronously, then leave the callback before hiding or dropping a window.
    fn dismiss(&self, hide: bool) {
        self.stop();
        let id = self.id;
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(ui) = ui::current() {
                let removed = ui.device_windows.open.borrow_mut().remove(&id);
                if let Some(panel) = removed.filter(|_| hide) {
                    ui.window_shown(panel.window.hide());
                }
                ui.device_windows.reap(false);
                ui.device_windows.paint_empty(&ui);
            }
        });
    }

    /// Closes this window to open it again on the same device: its live video may hang, and a new
    /// view of it ends that where no other view has the same video (Runtime 5ebf5782
    /// `contracts/live-view.md:438-445`; the coordinator's notes of 01-03, §九 5). The new window opens
    /// once this one's reader has closed its view.
    fn reopen(&self) {
        if let Some(ui) = ui::current() {
            ui.device_windows.reopen.replace(Some((self.id, self.target.clone())));
        }
        self.dismiss(true);
    }

    fn stop(&self) {
        if self.closing.replace(true) {
            return;
        }
        self.on_screen.borrow_mut().clear();
        self.stop.store(true, Ordering::Release);
        self.control.close(&self.window);
    }

    fn refresh(&self, ui: &Ui) {
        let labels = ui.labels();
        let window = &self.window;
        window.set_application(self.target.alias.clone().into());
        window.set_caption(fill(labels.device_title, &[&self.target.alias]).into());
        window.global::<Scale>().set_factor(ui.text_size.get().factor());
        let look = window.global::<Look>();
        if let Some(main) = ui.workbench() {
            look.set_skin(main.global::<Look>().get_skin());
        }
        look.set_scheme(ui.color_scheme.get().index());
        look.set_shown(ui.color_scheme.get().shown(ui::system_dark()).index());
        look.set_chrome(false);
        look.set_appear(true);
        self.paint(labels);
    }

    /// The video frame set on the image for showing, drawn or not yet: none while the window
    /// closes, while a grant shows its control captures, and in any state but video.
    fn video_on_image(&self) -> Option<FrameKey> {
        if self.closing.get() || self.control.on_captures() || *self.state.borrow() != State::Video {
            return None;
        }
        let shown = self.shown.borrow();
        let frame = shown.as_ref().filter(|frame| frame.from_stream)?;
        Some(FrameKey {
            frame_seq: frame.frame_seq,
            geometry_seq: frame.geometry_seq,
            size: (frame.width, frame.height),
        })
    }

    fn paint(&self, labels: &Labels) {
        // Every change of state or grant is painted: once the image holds no video (it stopped,
        // paused, went stale or ended, or a grant switched to captures) none is on screen for a press.
        if self.video_on_image().is_none() {
            self.on_screen.borrow_mut().clear();
        }
        let window = &self.window;
        let state = self.state.borrow();
        let (message, error) = match &*state {
            State::Opening => (labels.device_wait.to_owned(), false),
            State::Waiting => (labels.device_delayed.to_owned(), true),
            State::Video => (self.video_hint(labels).to_owned(), false),
            State::Stale => (labels.device_stale.to_owned(), true),
            State::Paused(pause) => (match pause {
                LivePause::HostBusy => labels.live_pause_host_busy,
                LivePause::CaptureFailed => labels.live_pause_capture_failed,
                LivePause::BackendNotStreaming | LivePause::SessionClosed => labels.device_unavailable,
                LivePause::InstanceFenced => labels.device_fenced,
                LivePause::DeviceLent => labels.device_lent,
            }.to_owned(), true),
            State::Failed(why) => (open_error(labels, why), true),
            State::Lost if self.control_ended() => (labels.device_control_over.to_owned(), true),
            State::Lost => (labels.device_lost.to_owned(), true),
        };
        if self.paint_control(labels) {
            return;
        }
        window.set_status_error(error);
        let visible = *state == State::Video;
        window.set_status_text(if visible { message.as_str() } else { "" }.into());
        window.set_empty_text(if visible { "" } else { &message }.into());
        window.set_frame_ready(visible);
    }

    fn update(&self, ui: &Ui, state: State, picture: Option<Picture>) {
        if self.closing.get() || matches!(*self.state.borrow(), State::Lost | State::Failed(_)) {
            return;
        }
        if matches!(state, State::Lost | State::Failed(_)) {
            self.control.end();
        } else if self.control.on_captures() {
            // A video callback already queued as the grant arrived is not its input frame.
            return;
        }
        if let Some(Picture { frame, pixels }) = picture {
            self.shown.replace(Some(frame));
            self.window.set_frame(Image::from_rgba8(pixels));
        } else if state != State::Video {
            self.shown.take();
            self.window.set_frame(Image::default());
        }
        if *self.state.borrow() != state {
            self.state.replace(state);
            self.paint(ui.labels());
        }
    }
}

fn open_error(labels: &Labels, why: &WindowFailure) -> String {
    match why {
        WindowFailure::NotSent(reason) => match reason {
            NotOpened::RuntimeTooOld(_) => labels.device_old,
            NotOpened::RevisionUnread(_) => labels.device_unverified,
            NotOpened::Platform => labels.live_down_platform,
            _ => labels.device_open_not_sent,
        }.to_owned(),
        WindowFailure::OpenUnknown { .. } => labels.device_open_unknown.to_owned(),
        WindowFailure::Mapping(map) if map.closed.is_ok() => labels.device_map_closed.to_owned(),
        WindowFailure::Mapping(_) => labels.device_map_unknown.to_owned(),
        WindowFailure::Denied { code, .. } => match code.as_str() {
            "live_view_streams_exhausted" => labels.live_down_exhausted.to_owned(),
            "live_view_unsupported" => labels.device_window_unsupported.to_owned(),
            code => fill(labels.live_down_refused, &[code]),
        },
    }
}
