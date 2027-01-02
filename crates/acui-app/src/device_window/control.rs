// SPDX-License-Identifier: GPL-3.0-only
//! The window never substitutes a preview, stream sequence or wall-clock estimate for a
//! control grant. A refresh supplies a single-use capture. It is not an input target until
//! the window has drawn that very capture; replacing it invalidates any press in progress.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use acui_model::shown_frame::VideoPress;
use acui_model::window_gesture::{finish, Gesture as Motion, Position};
use acui_source::live_view::{Capabilities, ControlError, ControlState, Gesture};
use slint::{ComponentHandle, Image, RenderingState, Timer, TimerMode};

use super::{mouse, Panel, Picture, State};
use crate::strings::{fill, Labels};
use crate::ui;
use crate::{DeviceTool, DeviceWindow};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Basis {
    pub sequence: u64,
    pub geometry: u64,
    pub size: (u32, u32),
    pub expires: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    Take,
    Release,
    Refresh,
    Input(Basis, Gesture),
    Close,
}

pub(super) enum Reply {
    Available,
    Claim(ControlState),
    Capture(Picture, u64),
    Committed,
    Released,
    Dismiss,
    Failed(ControlError),
    Expired,
}

#[derive(Clone, Copy)]
struct Press {
    began: Instant,
    position: Position,
}

enum Note {
    Committed,
    Released,
    Failed(ControlError),
    Disabled,
    Expired,
}

/// A fresh window first proves that its renderer actually sends notifications.
/// A refresh is also invalidated if the window goes away while the IPC is in flight.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Display {
    Unsupported,
    Probing,
    Idle,
    Refreshing,
    Pending(Basis),
    Presented(Basis),
}

impl Display {
    fn verified(self) -> bool {
        !matches!(self, Self::Unsupported | Self::Probing)
    }
}

pub(super) struct Controls {
    tx: Sender<Command>,
    supported: Cell<bool>,
    claim: Cell<Option<ControlState>>,
    busy: Cell<Option<Command>>,
    display: Cell<Display>,
    revision: Cell<u64>,
    press: Cell<Option<(Basis, Press)>>,
    button: Cell<Option<(Command, ())>>,
    note: RefCell<Option<Note>>,
    timer: Timer,
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH)
        .map_or(u64::MAX, |age| age.as_millis().min(u128::from(u64::MAX)) as u64)
}

pub(super) fn deadline(claim: ControlState) -> u64 {
    match claim {
        ControlState::Waiting { expires_at_unix_ms }
        | ControlState::Held { expires_at_unix_ms, .. } => expires_at_unix_ms,
    }
}

impl Controls {
    pub fn new(tx: Sender<Command>) -> Self {
        Self {
            tx, supported: Cell::new(false), claim: Cell::new(None), busy: Cell::new(None),
            display: Cell::new(Display::Probing), revision: Cell::new(0),
            press: Cell::new(None), button: Cell::new(None), note: RefCell::new(None),
            timer: Timer::default(),
        }
    }

    pub fn held(&self) -> bool {
        matches!(self.claim.get(), Some(ControlState::Held { .. }))
    }

    fn invalidate(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
        self.press.set(None);
        self.button.set(None);
        if self.display.get().verified() {
            self.display.set(Display::Idle);
        }
    }

    pub fn end(&self) {
        self.supported.set(false);
        self.claim.set(None);
        self.busy.set(None);
        self.invalidate();
        self.timer.stop();
    }

    pub fn close(&self, window: &DeviceWindow) {
        self.end();
        window.set_input_enabled(false);
        window.set_switch_enabled(false);
        if self.tx.send(Command::Close).is_err() {
            crate::report::log_quiet(super::THREAD, "video reader already ended");
        }
    }
}

/// FemtoVG calls AfterRendering *before* presenting its surface. Only record the pair
/// here; do not call window code, set properties or wait in either renderer callback.
/// The zero timer runs on the next event-loop turn, after the renderer has returned.
/// The video frame on the image as a draw begins is on screen once that draw finishes
/// (`Panel::on_screen`, Rust state only); without this notifier no frame is ever on screen.
fn install_display(panel: &Rc<Panel>) {
    let weak = Rc::downgrade(panel);
    let mut drawing = None;
    let mut posted = None;
    let mut video = None;
    let installed = panel.window.window().set_rendering_notifier(move |event, _| {
        let Some(panel) = weak.upgrade() else { return };
        let c = &panel.control;
        if panel.closing.get() || c.display.get() == Display::Unsupported {
            return;
        }
        match event {
            RenderingState::RenderingSetup | RenderingState::RenderingTeardown => {
                drawing = None;
                video = None;
                panel.on_screen.borrow_mut().clear();
                c.invalidate();
                c.display.set(Display::Probing);
            }
            RenderingState::BeforeRendering => {
                video = Some(panel.video_on_image());
                let display = c.display.get();
                drawing = matches!(display, Display::Probing | Display::Pending(_))
                    .then_some((c.revision.get(), display));
            }
            RenderingState::AfterRendering => {
                if let Some(frame) = video.take() {
                    panel.on_screen.borrow_mut().drawn(frame, Instant::now());
                }
                let Some((revision, display)) = drawing.take() else { return };
                if posted == Some(revision) || c.revision.get() != revision || c.display.get() != display {
                    return;
                }
                posted = Some(revision);
                let weak = weak.clone();
                Timer::single_shot(Duration::ZERO, move || {
                    let Some(panel) = weak.upgrade() else { return };
                    let c = &panel.control;
                    if panel.closing.get() || c.revision.get() != revision || c.display.get() != display {
                        return;
                    }
                    match display {
                        Display::Probing if panel.visible() => c.display.set(Display::Idle),
                        Display::Pending(basis) if panel.capabilities(basis).is_some() => {
                            c.display.set(Display::Presented(basis));
                        }
                        _ => c.invalidate(),
                    }
                    panel.repaint();
                });
            }
            _ => {}
        }
    });
    if let Err(error) = installed {
        panel.control.display.set(Display::Unsupported);
        crate::report::log(super::THREAD, &format!("render notification unavailable: {error}"));
    }
}

pub(super) fn install(panel: &Rc<Panel>) {
    install_display(panel);
    let weak = Rc::downgrade(panel);
    panel.window.on_capture_hidden(move || {
        if let Some(panel) = weak.upgrade() {
            panel.control.invalidate();
            panel.window.set_input_enabled(false);
            // Minimized, nothing is on screen; the draw on restoring shows the video again.
            panel.on_screen.borrow_mut().clear();
        }
    });
    let weak = Rc::downgrade(panel);
    panel.window.on_tool_press(move |tool, event| {
        let Some(panel) = weak.upgrade() else { return };
        let command = panel.tool_command(tool);
        if let Some((action, ())) = mouse(&panel.control.button, event, command, ()) {
            if action == Command::Close {
                panel.dismiss(true);
            } else {
                panel.submit(action);
            }
        }
    });
    let weak = Rc::downgrade(panel);
    panel.window.on_press_cancelled(move || {
        if let Some(panel) = weak.upgrade() {
            panel.control.press.set(None);
            panel.control.button.set(None);
        }
    });
    let weak = Rc::downgrade(panel);
    panel.window.on_picture_press(move |event, x, y, width, height| {
        let Some(panel) = weak.upgrade() else { return };
        let position = Position { x, y, width, height };
        // TODO(video-press, Runtime 0.12.206): a press on the live video while the window holds
        // control is sent from here once that request's members are fixed, with the frame_seq and
        // geometry_seq of `panel.video_at_press(position, Instant::now())`, the frame on screen.
        let Some((frame, caps)) = panel.ready().filter(|(basis, _)| position.pixel(basis.size).is_some()) else {
            panel.control.press.set(None);
            return;
        };
        let origin = Press { began: Instant::now(), position };
        let Some((_, down)) = mouse(&panel.control.press, event, Some(frame), origin) else { return };
        let gesture = match finish(down.position, position, frame.size, down.began.elapsed()) {
            Some(Motion::Tap(p)) if caps.tap => Gesture::Tap { x: p.x, y: p.y },
            Some(Motion::LongTap(p, duration_ms)) if caps.long_tap =>
                Gesture::LongTap { x: p.x, y: p.y, duration_ms },
            Some(Motion::Swipe(a, b, duration_ms)) if caps.swipe => Gesture::Swipe {
                from_x: a.x, from_y: a.y, to_x: b.x, to_y: b.y, duration_ms,
            },
            _ => {
                panel.control.note.replace(Some(Note::Disabled));
                panel.repaint();
                return;
            }
        };
        panel.submit(Command::Input(frame, gesture));
    });
}

impl Panel {
    fn tool_command(&self, tool: DeviceTool) -> Option<Command> {
        let c = &self.control;
        if self.closing.get() || !self.visible() || !c.supported.get() {
            return None;
        }
        match tool {
            DeviceTool::Control if self.window.get_switch_enabled() => match c.claim.get() {
                Some(ControlState::Held { .. }) => Some(Command::Close),
                Some(state) if now_ms() < deadline(state) => Some(Command::Release),
                None if *self.state.borrow() == State::Video => Some(Command::Take),
                _ => None,
            },
            DeviceTool::Refresh if self.window.get_refresh_enabled() => Some(Command::Refresh),
            DeviceTool::Back => {
                let (frame, caps) = self.ready()?;
                caps.back.then_some(Command::Input(frame, Gesture::Back))
            }
            _ => None,
        }
    }

    fn visible(&self) -> bool {
        let window = self.window.window();
        window.is_visible() && !window.is_minimized()
    }

    fn capabilities(&self, basis: Basis) -> Option<Capabilities> {
        let c = &self.control;
        let ControlState::Held { expires_at_unix_ms, capabilities } = c.claim.get()? else {
            return None;
        };
        let shown = self.shown.borrow();
        let frame = shown.as_ref()?;
        (!self.closing.get() && self.visible() && c.supported.get() && c.busy.get().is_none()
            && self.window.get_frame_ready() && !frame.from_stream && frame.frame_id.is_some()
            && (frame.frame_seq, frame.geometry_seq) == (basis.sequence, basis.geometry)
            && (frame.width, frame.height) == basis.size
            && now_ms() < expires_at_unix_ms.min(basis.expires))
            .then_some(capabilities)
    }

    fn ready(&self) -> Option<(Basis, Capabilities)> {
        let Display::Presented(basis) = self.control.display.get() else { return None };
        let Some(caps) = self.capabilities(basis) else {
            self.control.invalidate();
            return None;
        };
        Some((basis, caps))
    }

    /// The click path's one reading of the live video: the video frame on screen at a press on
    /// the picture at `position` (`picture-press`'s coordinates in the fitted image), that press
    /// in the frame's own pixels, and how long the frame had been on screen at `pressed`. None
    /// while the window closes, is hidden or minimized, with no video frame drawn, and for a
    /// press in the margins around the image. Never a frame read or set but not yet drawn.
    #[allow(dead_code)] // Nothing sends it yet: Runtime 0.12.206's press on the video, a later slice.
    fn video_at_press(&self, position: Position, pressed: Instant) -> Option<VideoPress> {
        if self.closing.get() || !self.visible() {
            return None;
        }
        self.on_screen.borrow().at_press(position, pressed)
    }

    pub(super) fn video_hint<'a>(&self, labels: &'a Labels) -> &'a str {
        if self.control.busy.get().is_some() {
            labels.device_busy
        } else if self.control.claim.get().is_some() {
            labels.device_wait_turn
        } else if self.control.supported.get() && self.control.display.get().verified() {
            labels.device_take_hint
        } else {
            labels.device_live
        }
    }

    fn repaint(&self) {
        if let Some(ui) = ui::current() {
            self.paint(ui.labels());
        }
    }

    fn submit(&self, command: Command) {
        let c = &self.control;
        if self.closing.get() || !c.supported.get() || c.busy.get().is_some() {
            return;
        }
        let offered = match command {
            Command::Take => c.display.get().verified() && self.visible()
                && c.claim.get().is_none() && *self.state.borrow() == State::Video,
            Command::Release => matches!(c.claim.get(), Some(ControlState::Waiting { .. })),
            Command::Refresh => c.display.get().verified() && self.visible()
                && c.claim.get().is_some_and(|s| c.held() && deadline(s) > now_ms()),
            Command::Input(frame, _) => self.ready().is_some_and(|(shown, _)| shown == frame),
            Command::Close => false,
        };
        if !offered {
            return;
        }
        // Invalidate before the worker can see the request, not after the receipt.
        c.invalidate();
        self.window.set_input_enabled(false);
        if matches!(command, Command::Refresh) {
            c.display.set(Display::Refreshing);
        }
        c.busy.set(Some(command));
        if !matches!(command, Command::Refresh) || !matches!(*c.note.borrow(), Some(Note::Committed)) {
            c.note.replace(None);
        }
        if c.tx.send(command).is_err() {
            c.end();
            self.state.replace(State::Lost);
            crate::report::log(super::THREAD, "control request not submitted: reader stopped");
        }
        self.repaint();
    }

    pub(super) fn replied(self: &Rc<Self>, reply: Reply) {
        if self.closing.get() {
            return;
        }
        let c = &self.control;
        if matches!(*self.state.borrow(), State::Failed(_) | State::Lost)
            && !matches!(&reply, Reply::Failed(_) | Reply::Expired)
        {
            return;
        }
        match reply {
            Reply::Available => c.supported.set(true),
            Reply::Claim(claim) => {
                // A poll may have been in flight when the person cancelled the wait.
                if matches!(c.busy.get(), Some(Command::Release)) {
                    return;
                }
                c.busy.set(None);
                if c.claim.replace(Some(claim)) != Some(claim) {
                    // A press on Cancel cannot become Hand back when a poll grants control.
                    c.press.set(None);
                    c.button.set(None);
                }
                if !c.timer.running() {
                    let weak = Rc::downgrade(self);
                    c.timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
                        let Some(panel) = weak.upgrade() else { return };
                        panel.repaint();
                    });
                }
                if c.held() {
                    self.shown.take();
                    self.window.set_frame(Image::default());
                    self.submit(Command::Refresh);
                }
            }
            Reply::Capture(picture, expires) => {
                let requested = c.display.get() == Display::Refreshing;
                c.busy.set(None);
                c.invalidate();
                self.window.set_input_enabled(false);
                let frame = picture.frame;
                let basis = Basis {
                    sequence: frame.frame_seq, geometry: frame.geometry_seq,
                    size: (frame.width, frame.height), expires,
                };
                let captured = !frame.from_stream && frame.frame_id.is_some();
                self.shown.replace(Some(frame));
                self.window.set_frame(Image::from_rgba8(picture.pixels));
                // Arm the notifier only after the image and its visibility are both set.
                self.window.set_frame_ready(captured);
                if requested && self.capabilities(basis).is_some() {
                    c.display.set(Display::Pending(basis));
                    self.window.window().request_redraw();
                }
            }
            Reply::Committed => {
                c.busy.set(None);
                c.note.replace(Some(Note::Committed));
                self.submit(Command::Refresh);
            }
            Reply::Released => {
                c.end();
                c.supported.set(true);
                c.note.replace(Some(Note::Released));
                self.shown.take();
                self.window.set_frame(Image::default());
                self.state.replace(State::Opening);
            }
            Reply::Dismiss => {
                self.dismiss(true);
                return;
            }
            Reply::Failed(error) => {
                c.busy.set(None);
                c.invalidate();
                if error.unknown {
                    c.end();
                    self.state.replace(State::Lost);
                    self.shown.take();
                    self.window.set_frame(Image::default());
                }
                c.note.replace(Some(Note::Failed(error)));
            }
            Reply::Expired => {
                c.end();
                c.note.replace(Some(Note::Expired));
                self.state.replace(State::Lost);
            }
        }
        self.repaint();
    }

    pub(super) fn paint_control(&self, labels: &Labels) -> bool {
        let c = &self.control;
        let window = &self.window;
        let now = now_ms();
        let busy = c.busy.get().is_some();
        let claim = c.claim.get();
        let held = c.held();
        let expired = claim.is_some_and(|s| now >= deadline(s));
        let available = c.supported.get() && !self.closing.get();
        let verified = c.display.get().verified();
        if let Display::Pending(basis) | Display::Presented(basis) = c.display.get() {
            if expired || now >= basis.expires || !self.visible() {
                c.invalidate();
            }
        }
        let ready = self.ready();
        let remaining = |until: u64| until.saturating_sub(now).div_ceil(1000).to_string();
        let (error, result) = match c.note.borrow().as_ref() {
            Some(Note::Committed) => (false, labels.device_committed.to_owned()),
            Some(Note::Released) => (false, labels.device_released.to_owned()),
            Some(Note::Expired) => (true, labels.device_expired.to_owned()),
            Some(Note::Disabled) => (true, labels.device_gesture_off.to_owned()),
            Some(Note::Failed(e)) if e.unknown => (true, fill(labels.device_uncertain, &[&e.code])),
            Some(Note::Failed(e)) => (true, match e.code.as_str() {
                "live_view_control_unsupported" => labels.device_not_paired.to_owned(),
                "live_view_control_frame_stale" => labels.device_fresh_needed.to_owned(),
                "live_view_control_expired" => labels.device_expired.to_owned(),
                "live_view_control_point_outside" | "invalid_live_view_control" => labels.device_gesture_off.to_owned(),
                "live_view_control_busy" => labels.device_control_busy.to_owned(),
                "live_view_control_unavailable" => labels.device_control_unavailable.to_owned(),
                "live_view_control_lost" | "live_view_control_invalid" => labels.device_grant_lost.to_owned(),
                _ => fill(labels.device_denied, &[&e.code]),
            }),
            None if !held && !verified && (available || c.display.get() == Display::Unsupported) =>
                (true, labels.device_no_render.to_owned()),
            None => (false, String::new()),
        };
        window.set_result_error(error);
        window.set_result_text(result.into());
        window.set_controlled(held);
        window.set_input_enabled(ready.is_some());
        window.set_back_text(labels.device_back.into());
        window.set_refresh_text(labels.device_refresh.into());
        window.set_switch_text(if !available { "" } else if held {
            labels.device_return
        } else if claim.is_some() { labels.device_cancel } else { labels.device_take }.into());
        window.set_switch_enabled(available && (held || (!expired && !busy))
            && (claim.is_some() || (verified && *self.state.borrow() == State::Video)));
        window.set_remaining_text(claim.map_or_else(String::new, |state| {
            fill(labels.device_until, &[&remaining(deadline(state))])
        }).into());
        let Some(ControlState::Held { expires_at_unix_ms, capabilities }) = claim else {
            window.set_mode_text(if expired {
                labels.device_expired_mode
            } else if claim.is_some() { labels.device_queue } else { labels.device_watch }.into());
            window.set_source_text(if *self.state.borrow() == State::Video { labels.device_video } else { "" }.into());
            window.set_back_visible(false);
            window.set_refresh_enabled(false);
            return false;
        };
        let captured = self.shown.borrow().as_ref().is_some_and(|f| !f.from_stream && f.frame_id.is_some());
        window.set_mode_text(if expired { labels.device_expired_mode } else { labels.device_grant }.into());
        window.set_source_text(if captured { labels.device_authority } else { "" }.into());
        window.set_back_visible(capabilities.back);
        window.set_touch_enabled(capabilities.tap || capabilities.long_tap || capabilities.swipe);
        window.set_refresh_enabled(available && verified && !busy && now < expires_at_unix_ms);
        window.set_frame_ready(captured);
        let pending = matches!(c.display.get(), Display::Pending(_));
        let message = if busy {
            labels.device_busy.to_owned()
        } else if now >= expires_at_unix_ms {
            labels.device_expired.to_owned()
        } else if !verified {
            labels.device_no_render.to_owned()
        } else if pending {
            labels.device_painting.to_owned()
        } else if let Some((basis, _)) = ready {
            let actions: Vec<_> = [capabilities.tap, capabilities.long_tap, capabilities.swipe, capabilities.back]
                .into_iter().zip(labels.device_gestures)
                .filter_map(|(permitted, label)| permitted.then_some(label)).collect();
            format!("{}\n{}", fill(labels.device_frame_until, &[&remaining(basis.expires)]),
                fill(labels.device_instructions, &[&actions.join(" · ")]))
        } else {
            labels.device_fresh_needed.to_owned()
        };
        window.set_status_error(!busy && !pending && ready.is_none());
        window.set_status_text(message.as_str().into());
        window.set_empty_text(message.into());
        true
    }
}
