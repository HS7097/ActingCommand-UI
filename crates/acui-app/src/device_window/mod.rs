// SPDX-License-Identifier: GPL-3.0-only
//! A device window owns one video connection. It is independent of the workbench selection
//! and of the worker that follows the preview. A dropped connection never reopens on a new owner.

mod reader;
mod control;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acui_source::live_view::{LiveFrameRead, LivePause, NotOpened};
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
    reading: RefCell<BTreeMap<u64, Target>>,
    readers: RefCell<Vec<JoinHandle<()>>>,
    pub close_unconfirmed: Cell<bool>,
    pub control_unconfirmed: Cell<bool>,
}

struct Panel {
    id: u64,
    window: DeviceWindow,
    target: Target,
    closing: Cell<bool>,
    stop: Arc<AtomicBool>,
    control: control::Controls,
    state: RefCell<State>,
    // The identity, size and geometry of exactly what was painted, without a second pixel copy.
    shown: RefCell<Option<LiveFrameRead>>,
}

#[derive(Debug, PartialEq, Eq)]
enum State {
    Opening,
    Waiting,
    Video,
    Stale,
    Paused(LivePause),
    Failed(NotOpened),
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

    fn empty_entry(&self, ui: &Ui) -> Option<Entry> {
        let launcher = ui.launcher.as_ref().ok()?;
        if launcher.root.as_ref()? != launcher.checked_root.as_ref()? {
            return None;
        }
        let window = ui.workbench()?;
        if window.get_picture_ready() || !window.window().is_visible() || window.window().is_minimized()
            || window.get_page() != crate::WorkbenchPage::Main
            || window.get_right_tab() != crate::WorkbenchTab::Picture
            || window.get_rescue().rules_open || window.get_device_page()
            || window.get_picture_withdrawn()
            || self.close_unconfirmed.get() || self.control_unconfirmed.get()
        {
            return None;
        }
        let (target, stamp) = ui.model.borrow().empty_window()?;
        if window.get_picture_account() != target.alias.as_str()
            || self.open.borrow().values().any(|panel| panel.target == target)
            || self.reading.borrow().values().any(|reading| *reading == target)
        {
            return None;
        }
        Some(Entry { target, empty: Some(stamp) })
    }

    /// Refresh from local evidence only, including as a heartbeat ages out.
    pub fn paint_empty(&self, ui: &Ui) {
        let Some(window) = ui.workbench() else { return };
        let entry = self.empty_entry(ui);
        if *self.offered.borrow() != entry {
            self.cancel_open();
            let visible = entry.is_some();
            self.offered.replace(entry);
            window.set_offer_empty_window(visible);
        }
    }

    pub fn open(&self, ui: &Ui, event: PointerEvent, from_empty: bool) {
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
        let target = entry.target;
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
        let panel = Rc::new(Panel {
            id,
            window,
            target: target.clone(),
            closing: Cell::new(false),
            stop: Arc::clone(&stop),
            control: control::Controls::new(sender),
            state: RefCell::new(State::Opening),
            shown: RefCell::new(None),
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
        self.paint_empty(ui);
        self.reap(false);
        let root = launcher.state_root.clone();
        let start = thread::Builder::new().name(THREAD.to_owned()).spawn(move || {
            reader::run(id, root, target, receiver, stop);
            // Queued after any unconfirmed-close notice on this same reader.
            report::post(THREAD, move || {
                if let Some(ui) = ui::current() {
                    ui.device_windows.reading.borrow_mut().remove(&id);
                    ui.device_windows.paint_empty(&ui);
                }
            });
        });
        match start {
            Ok(worker) => {
                self.reading.borrow_mut().insert(id, panel.target.clone());
                self.readers.borrow_mut().push(worker);
            }
            Err(error) => {
                report::log(THREAD, &format!("reader thread: {error}"));
                panel.update(ui, State::Lost, None);
            }
        }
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

    fn stop(&self) {
        if self.closing.replace(true) {
            return;
        }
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

    fn paint(&self, labels: &Labels) {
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
        } else if self.control.held() {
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

fn open_error(labels: &Labels, why: &NotOpened) -> String {
    match why {
        NotOpened::RuntimeTooOld(_) => labels.device_old.to_owned(),
        NotOpened::RevisionUnread(_) => labels.device_unverified.to_owned(),
        NotOpened::Platform => labels.live_down_platform.to_owned(),
        NotOpened::NoConnection(_) => labels.device_lost.to_owned(),
        NotOpened::Surface(_) => labels.live_down_surface.to_owned(),
        NotOpened::Refused(failure) => match failure.runtime_code.as_deref().unwrap_or(failure.code) {
            "live_view_streams_exhausted" => labels.live_down_exhausted.to_owned(),
            "live_view_unsupported" => labels.device_window_unsupported.to_owned(),
            code => fill(labels.live_down_refused, &[code]),
        },
    }
}
