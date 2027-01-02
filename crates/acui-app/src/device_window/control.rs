// SPDX-License-Identifier: GPL-3.0-only
//! The window never substitutes a preview, stream sequence or wall-clock estimate for a
//! control grant. A refresh supplies a single-use capture. It is not an input target until
//! the window has drawn that very capture, and a press is sent only on the capture on screen
//! and usable at its button's down, never moved to a newer one (`acui_model::window_capture`).
//!
//! No button asks for a capture (the owner's word of 01-02): the window asks once after `held`,
//! once after each input's terminal and a settle, and, while a person is at it, as the capture on
//! screen nears its end. One refresh is in flight at most, and while it is the old picture stays,
//! marked as not yet usable. A press not sent keeps a usable capture on screen; one before the last
//! input's result shows changes nothing; one on a capture just put on screen says to look first.
//!
//! With `device_window_video_press = "on"` in the settings file, a window whose Runtime and video
//! allow it takes control on its live video instead (Runtime 0.12.206; `super::video`): no capture at
//! all, the video goes on, and each press names the frame that was on screen as its button went down.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use acui_model::shown_frame::VideoPress;
use acui_model::video_press::{Guard, Hold, Stall};
use acui_model::window_capture::{self, Capture, DownOn, Moment, Outcome, Pace, Shows, Standing};
use acui_model::window_gesture::{finish, Gesture as Motion, Position};
use acui_source::live_view::{Capabilities, ControlError, ControlState, Gesture};
use slint::{ComponentHandle, Image, RenderingState, Timer, TimerMode};

use super::{mouse, Panel, Picture, State};
use crate::strings::{fill, Labels};
use crate::ui;
use crate::{DeviceTool, DeviceWindow};

/// The Runtime's refusal of a capture or a gesture that was not fresh.
const STALE: &str = "live_view_control_frame_stale";
const UNSUPPORTED: &str = "live_view_control_unsupported";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    Take,
    Release,
    Refresh,
    Input(Capture, Gesture),
    Close,
    /// Control on the live video (`runtime-client` 57): the takeover, one press, and the word that
    /// somebody is there.
    TakeVideo,
    Press(Press),
    Presence,
}

/// One press on the live video: the frame on screen as its button went down, by its numbers, and the
/// gesture in that frame's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Press {
    pub frame_seq: u64,
    pub geometry_seq: u64,
    pub gesture: Gesture,
}

pub(super) enum Reply {
    /// The window may be controlled; `video`: on its live video.
    Available { video: bool },
    Claim(ControlState),
    Capture(Picture, u64),
    Committed,
    Released,
    Dismiss,
    /// `order` is the instruction refused, none for a poll; `lasts`, whether the control stays.
    Failed { error: ControlError, order: Option<Command>, lasts: bool },
    /// A deadline passed: of the wait for control, or of the control held.
    Expired { held: bool },
    /// On the live video: a press was made, the grant ending then.
    Pressed { expires_at_unix_ms: u64 },
    /// On the live video: what `presence` answered.
    Present { expires_at_unix_ms: u64, renewed: bool },
    /// The control on the live video is over, the window watching on: the Runtime's refusal that
    /// said so (`why`), of the takeover counted `taken` (`Controls::taken`). One of an earlier
    /// takeover than the window's last is stale, and changes nothing.
    Over { taken: u64, why: Option<ControlError> },
    /// The live video cannot be pressed on for this device, or any more: the window takes the device
    /// over on captures at once, for good.
    Captures(ControlError),
}

/// A press on the picture as its button went down.
#[derive(Clone, Copy)]
struct Down {
    began: Instant,
    position: Position,
    /// What the button went down on (`window_capture::down_on`).
    on: DownOn,
}

/// A press on the live video as its button went down.
#[derive(Clone, Copy)]
struct VideoDown {
    began: Instant,
    position: Position,
    /// The frame on screen at the down and the point on it; none when none was drawn.
    at: Option<VideoPress>,
    /// Presses were held back at the down: a newer geometry or frame awaited.
    held_back: bool,
}

/// What a button of the side card does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Take,
    Release,
    Close,
    Back,
    /// Close the window and open it again: the live video may hang.
    Reopen,
}

enum Note {
    Committed,
    Released,
    /// A press not sent: its picture took no press any more, or another replaced it.
    Again,
    /// A press not sent: the capture had only just come on screen at its down.
    TooSoon,
    /// An instruction refused, the control kept.
    Failed(ControlError),
    /// A refresh refused, the control kept: moot once a capture shows.
    Picture(ControlError),
    Disabled,
    /// The wait for control ran out.
    Expired,
    /// The control held ended: its time ran out (none), or the Runtime ended it.
    Ended(Option<ControlError>),
    /// On the live video: a press not sent, the last one not answered yet.
    Unanswered,
    /// On the live video: a press not sent, presses held back for a newer geometry or frame.
    HeldBack,
    /// On the live video: a request refused (a press's when `press`), the window as it was.
    VideoRefused { press: bool, error: ControlError },
    /// The live video cannot be pressed on: at the takeover (`takeover`), or any more.
    Captures { takeover: bool },
    /// The control on the live video is over, the window watching on: a wait (`waited`) or a grant,
    /// its time run out (none) or the Runtime's refusal.
    Over { waited: bool, why: Option<ControlError> },
    /// A takeover on captures after the live video was refused as unsupported was refused so too:
    /// this device can only be watched (the coordinator's notes of 01-03, §九 1).
    ViewOnly,
}

/// A fresh window first proves that its renderer actually sends notifications.
/// A refresh is also invalidated if the window goes away while the IPC is in flight.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Display {
    Unsupported,
    Probing,
    Idle,
    Refreshing,
    Pending(Capture),
    Presented(Capture),
}

impl Display {
    fn verified(self) -> bool {
        !matches!(self, Self::Unsupported | Self::Probing)
    }
}

pub(super) struct Controls {
    tx: Sender<Command>,
    supported: Cell<bool>,
    pub(super) claim: Cell<Option<ControlState>>,
    pub(super) busy: Cell<Option<Command>>,
    display: Cell<Display>,
    revision: Cell<u64>,
    press: Cell<Option<((), Down)>>,
    button: Cell<Option<(Tool, DownOn)>>,
    note: RefCell<Option<Note>>,
    /// When the last refresh ended, its capture arrived or it was refused (unix ms).
    last_end: Cell<Option<u64>>,
    /// When the capture on screen was put there (unix ms), for the guard against a press on a
    /// capture the person has not seen yet.
    shown_at: Cell<u64>,
    /// An input was sent, and no capture since it has been put on screen.
    awaiting: Cell<bool>,
    /// When the capture after the last input is due (unix ms). Only a refresh sent, or the end of
    /// the control, clears it: no render event or hiding cancels it.
    follow_at: Cell<Option<u64>>,
    /// The Runtime refused a capture as unsupported: it could not prove that this device's
    /// captures and touches pair, which no retry changes. Nothing more is asked; hand back.
    unpaired: Cell<bool>,
    timer: Timer,
    settle: Timer,
    renew: Timer,
    /// The window acts on its live video (`Reply::Available`), until it took the device over on
    /// captures instead.
    pub(super) video_ok: Cell<bool>,
    /// The claim asked for or held is of the live video's kind.
    pub(super) on_video: Cell<bool>,
    /// The grant on the live video as its answers give it.
    pub(super) hold: Cell<Option<Hold>>,
    video_press: Cell<Option<((), VideoDown)>>,
    /// What holds presses on the live video back.
    pub(super) guard: Cell<Option<Guard>>,
    pub(super) stall: Cell<Stall>,
    /// A `presence` waits for its answer.
    pub(super) presence_out: Cell<bool>,
    /// Where the pointer was at the last look while a person was at the window.
    pub(super) pointer: Cell<Option<(i32, i32)>>,
    /// The takeover on the live video was refused as unsupported and the window went on captures.
    fell_back: Cell<bool>,
    /// How many takeovers on the live video this window asked for; its worker counts them alike, in
    /// the order asked, and says of each end which one it ends (`Reply::Over`).
    taken: Cell<u64>,
    /// The worker's request of the control on the live video waits for its answer, its own poll too.
    asking: Arc<AtomicBool>,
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

/// The settings file's numbers the captures follow.
fn pace() -> Pace {
    Pace::of(acui_model::tuning::get())
}

/// A poll that answers the same kind of claim, with the same gestures, leaves a press alone.
fn same_grant(before: Option<ControlState>, now: ControlState) -> bool {
    match (before, now) {
        (Some(ControlState::Waiting { .. }), ControlState::Waiting { .. }) => true,
        (Some(ControlState::Held { capabilities: was, .. }), ControlState::Held { capabilities, .. }) => {
            was == capabilities
        }
        _ => false,
    }
}

impl Controls {
    pub fn new(tx: Sender<Command>, asking: Arc<AtomicBool>) -> Self {
        Self {
            tx, supported: Cell::new(false), claim: Cell::new(None), busy: Cell::new(None),
            display: Cell::new(Display::Probing), revision: Cell::new(0),
            press: Cell::new(None), button: Cell::new(None), note: RefCell::new(None),
            last_end: Cell::new(None), shown_at: Cell::new(0), awaiting: Cell::new(false),
            follow_at: Cell::new(None), unpaired: Cell::new(false), timer: Timer::default(),
            settle: Timer::default(), renew: Timer::default(),
            video_ok: Cell::new(false), on_video: Cell::new(false), hold: Cell::new(None),
            video_press: Cell::new(None), guard: Cell::new(None), stall: Cell::new(Stall::default()),
            presence_out: Cell::new(false), pointer: Cell::new(None), fell_back: Cell::new(false),
            taken: Cell::new(0), asking,
        }
    }

    /// A request of the control on the live video waits for its answer: one the window asked for,
    /// a presence, or the worker's own poll.
    pub(super) fn in_flight(&self) -> bool {
        self.busy.get().is_some() || self.presence_out.get() || self.asking.load(Ordering::Acquire)
    }

    pub fn held(&self) -> bool {
        matches!(self.claim.get(), Some(ControlState::Held { .. }))
    }

    /// Held on captures: the window shows the captures it refreshes, and no video.
    pub fn on_captures(&self) -> bool {
        self.held() && !self.on_video.get()
    }

    /// Held on the live video.
    pub fn on_video_held(&self) -> bool {
        self.held() && self.on_video.get()
    }

    /// The claim, waiting or held, is of the live video's kind.
    pub(super) fn video_claim(&self) -> Option<ControlState> {
        self.claim.get().filter(|_| self.on_video.get())
    }

    /// No capture on screen is an input target any more. A press under way stays: as its button
    /// comes up it finds its capture gone, and nothing is sent.
    fn invalidate(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
        if self.display.get().verified() {
            self.display.set(Display::Idle);
        }
    }

    fn cancel_presses(&self) {
        self.press.set(None);
        self.button.set(None);
        self.video_press.set(None);
    }

    /// Nothing of a control on the live video is left: no hold, no guard, no presence under way.
    fn end_video(&self) {
        self.on_video.set(false);
        self.hold.set(None);
        self.guard.set(None);
        self.stall.set(Stall::default());
        self.presence_out.set(false);
        self.pointer.set(None);
        self.video_press.set(None);
    }

    pub fn end(&self) {
        self.supported.set(false);
        self.claim.set(None);
        self.busy.set(None);
        self.invalidate();
        self.cancel_presses();
        self.awaiting.set(false);
        self.follow_at.set(None);
        self.unpaired.set(false);
        self.end_video();
        self.timer.stop();
        self.settle.stop();
        self.renew.stop();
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
                c.cancel_presses();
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
                        Display::Pending(capture) if panel.capabilities(capture).is_some() => {
                            c.display.set(Display::Presented(capture));
                            c.shown_at.set(now_ms());
                            // A capture since the last input is on screen: its result, or all
                            // there is to see of it.
                            c.awaiting.set(false);
                            panel.arm_renew();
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
            panel.control.cancel_presses();
            panel.window.set_input_enabled(false);
            // Minimized, nothing is on screen; the draw on restoring shows the video again.
            panel.on_screen.borrow_mut().clear();
        }
    });
    let weak = Rc::downgrade(panel);
    panel.window.on_tool_press(move |tool, event| {
        let Some(panel) = weak.upgrade() else { return };
        let action = panel.tool_action(tool);
        // For Back, what its button goes down on; the one kept is the down's.
        let on = panel.down_on();
        let Some((action, on)) = mouse(&panel.control.button, event, action, on) else { return };
        match action {
            Tool::Close => panel.dismiss(true),
            Tool::Take if panel.control.video_ok.get() => panel.submit(Command::TakeVideo),
            Tool::Take => panel.submit(Command::Take),
            Tool::Release => panel.submit(Command::Release),
            Tool::Back => panel.back(on),
            Tool::Reopen => panel.reopen(),
        }
    });
    let weak = Rc::downgrade(panel);
    panel.window.on_press_cancelled(move || {
        if let Some(panel) = weak.upgrade() {
            panel.control.cancel_presses();
        }
    });
    let weak = Rc::downgrade(panel);
    panel.window.on_picture_press(move |event, x, y, width, height| {
        let Some(panel) = weak.upgrade() else { return };
        let position = Position { x, y, width, height };
        // On the live video the press names the frame on screen (`super::video`).
        if panel.control.on_video.get() {
            panel.video_edge(event, position);
            return;
        }
        let target = panel.takes_presses().then_some(());
        let on = match panel.down_on() {
            DownOn::Capture(capture) if position.pixel(capture.size).is_none() => DownOn::Nothing,
            on => on,
        };
        let origin = Down { began: Instant::now(), position, on };
        let Some(((), down)) = mouse(&panel.control.press, event, target, origin) else { return };
        panel.pressed(down, position);
    });
}

impl Panel {
    fn tool_action(&self, tool: DeviceTool) -> Option<Tool> {
        let c = &self.control;
        if self.closing.get() || !self.visible() || !c.supported.get() {
            return None;
        }
        match tool {
            DeviceTool::Control if self.window.get_switch_enabled() => match c.claim.get() {
                Some(ControlState::Held { .. }) => Some(Tool::Close),
                Some(state) if now_ms() < deadline(state) => Some(Tool::Release),
                None if *self.state.borrow() == State::Video => Some(Tool::Take),
                _ => None,
            },
            DeviceTool::Back => match c.claim.get() {
                Some(ControlState::Held { capabilities, .. }) if capabilities.back && self.takes_presses() => {
                    Some(Tool::Back)
                }
                _ => None,
            },
            DeviceTool::Reopen if self.stall_suspected() => Some(Tool::Reopen),
            _ => None,
        }
    }

    pub(super) fn visible(&self) -> bool {
        let window = self.window.window();
        window.is_visible() && !window.is_minimized()
    }

    /// The grant's gestures, while `capture` is the one on the image, nothing is under way, and
    /// both the grant and the capture still take a press.
    fn capabilities(&self, capture: Capture) -> Option<Capabilities> {
        let c = &self.control;
        let ControlState::Held { expires_at_unix_ms, capabilities } = c.claim.get()? else {
            return None;
        };
        if c.on_video.get() {
            return None;
        }
        let shown = self.shown.borrow();
        let frame = shown.as_ref()?;
        let now = now_ms();
        (!self.closing.get() && self.visible() && c.supported.get() && c.busy.get().is_none()
            && self.window.get_frame_ready() && !frame.from_stream && frame.frame_id.is_some()
            && (frame.frame_seq, frame.geometry_seq) == (capture.frame_seq, capture.geometry_seq)
            && (frame.width, frame.height) == capture.size
            && now < expires_at_unix_ms && capture.usable(now, pace()))
            .then_some(capabilities)
    }

    /// The capture on screen, drawn, while it takes a press, and the grant's gestures.
    fn ready(&self) -> Option<(Capture, Capabilities)> {
        let Display::Presented(capture) = self.control.display.get() else { return None };
        let Some(caps) = self.capabilities(capture) else {
            self.control.invalidate();
            return None;
        };
        Some((capture, caps))
    }

    /// Whether a press on the picture reaches the window at all: control held on captures, the
    /// renderer proven, a capture on the image, a pairing not refused. Whether it is sent is decided
    /// as its button comes up.
    fn takes_presses(&self) -> bool {
        let c = &self.control;
        !self.closing.get() && self.visible() && c.supported.get() && c.on_captures() && c.display.get().verified()
            && !c.unpaired.get()
            && self.shown.borrow().as_ref().is_some_and(|frame| !frame.from_stream && frame.frame_id.is_some())
    }

    /// Whether a press on the picture reaches the window while it holds control on its live video:
    /// the renderer proven, the window shown, and the video live. Whether it is sent is decided as
    /// its button comes up (`super::video`).
    pub(super) fn video_takes_presses(&self) -> bool {
        let c = &self.control;
        !self.closing.get() && self.visible() && c.supported.get() && c.on_video_held()
            && c.display.get().verified() && *self.state.borrow() == State::Video
    }

    /// What a button going down now goes down on: the usable capture on screen, unless it was
    /// put there too recently to have been seen.
    fn down_on(&self) -> DownOn {
        let shown = self.ready().map(|(capture, _)| (capture, self.control.shown_at.get()));
        window_capture::down_on(shown, now_ms(), pace())
    }

    /// A refresh or an input is under way, or a capture that arrived is being drawn.
    fn under_way(&self) -> bool {
        let c = &self.control;
        c.busy.get().is_some() || matches!(c.display.get(), Display::Refreshing | Display::Pending(_))
    }

    /// A new capture is coming without asking: one under way, or the one after an input owed.
    fn coming(&self) -> bool {
        self.under_way() || self.control.follow_at.get().is_some()
    }

    /// The pointer is over this window and the window is in front, read now.
    fn attended(&self) -> bool {
        let handle = self.window.window().window_handle();
        acui_glass::attended(&handle).unwrap_or(false)
    }

    /// The click path's one reading of the live video: the video frame on screen at a press on
    /// the picture at `position` (`picture-press`'s coordinates in the fitted image), that press
    /// in the frame's own pixels, and how long the frame had been on screen at `pressed`. None
    /// while the window closes, is hidden or minimized, with no video frame drawn, and for a
    /// press in the margins around the image. Never a frame read or set but not yet drawn.
    pub(super) fn video_at_press(&self, position: Position, pressed: Instant) -> Option<VideoPress> {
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
            if self.control.video_ok.get() { labels.device_take_hint_video } else { labels.device_take_hint }
        } else {
            labels.device_live
        }
    }

    /// The control this window held has ended: its time ran out, or the Runtime ended it.
    pub(super) fn control_ended(&self) -> bool {
        matches!(*self.control.note.borrow(), Some(Note::Ended(_)))
    }

    pub(super) fn repaint(&self) {
        if let Some(ui) = ui::current() {
            self.paint(ui.labels());
        }
    }

    /// The capture owed after an input once it is due, whoever is at the window; otherwise, while
    /// a person is at the window, renew the capture on screen as it stops taking presses, or ask
    /// for one when none shows: nothing under way, never within the gap after the last refresh,
    /// and nothing for a pairing the Runtime could not prove (`acui_model::window_capture`).
    fn renew_if_due(&self) {
        let c = &self.control;
        if self.closing.get() || !c.supported.get() || !c.on_captures() || !c.display.get().verified()
            || !self.visible()
        {
            return;
        }
        let shown = match c.display.get() {
            Display::Presented(capture) => Some(capture),
            _ => None,
        };
        let moment = Moment {
            now_ms: now_ms(),
            attended: self.attended(),
            under_way: self.under_way(),
            follow_at_ms: c.follow_at.get(),
            unpaired: c.unpaired.get(),
            shown,
            last_end_ms: c.last_end.get(),
        };
        if window_capture::renew_now(moment, pace()) {
            self.submit(Command::Refresh);
        }
    }

    /// The capture just drawn is renewed on time, the person at the window then; the control
    /// tick catches a person who comes back later.
    fn arm_renew(self: &Rc<Self>) {
        let c = &self.control;
        let Display::Presented(capture) = c.display.get() else { return };
        let at = window_capture::renew_at(Some(capture), c.last_end.get(), pace());
        // A millisecond late rather than early, when it would find the capture still usable.
        let wait = Duration::from_millis(at.saturating_sub(now_ms()).saturating_add(1));
        let weak = Rc::downgrade(self);
        c.renew.start(TimerMode::SingleShot, wait, move || {
            if let Some(panel) = weak.upgrade() {
                panel.renew_if_due();
                panel.repaint();
            }
        });
    }

    /// A press whose button went down on `on` has come up: the capture to send it on and the
    /// grant's gestures, or none, the press settled otherwise (`window_capture::press_outcome`).
    fn settle_press(&self, on: DownOn) -> Option<(Capture, Capabilities)> {
        let c = &self.control;
        let shown = self.ready();
        let standing = Standing {
            shown: shown.map(|(capture, _)| capture),
            awaiting_result: c.awaiting.get(),
            coming: self.coming(),
        };
        match window_capture::press_outcome(on, standing, now_ms(), pace()) {
            Outcome::Send(capture) => return shown.filter(|(current, _)| *current == capture),
            // What the window says of the last input stands: 操作已记录 stays, no retry asked.
            Outcome::Wait => {}
            Outcome::TooSoon => {
                c.note.replace(Some(Note::TooSoon));
            }
            Outcome::Again { fetch } => {
                c.note.replace(Some(Note::Again));
                if fetch {
                    self.submit(Command::Refresh);
                }
            }
        }
        self.repaint();
        None
    }

    /// A press on the picture has come up at `up`: sent on the capture it went down on, or not at
    /// all.
    fn pressed(&self, down: Down, up: Position) {
        let Some((capture, caps)) = self.settle_press(down.on) else { return };
        let gesture = match finish(down.position, up, capture.size, down.began.elapsed()) {
            Some(Motion::Tap(p)) if caps.tap => Gesture::Tap { x: p.x, y: p.y },
            Some(Motion::LongTap(p, duration_ms)) if caps.long_tap =>
                Gesture::LongTap { x: p.x, y: p.y, duration_ms },
            Some(Motion::Swipe(a, b, duration_ms)) if caps.swipe => Gesture::Swipe {
                from_x: a.x, from_y: a.y, to_x: b.x, to_y: b.y, duration_ms,
            },
            _ => {
                self.control.note.replace(Some(Note::Disabled));
                self.repaint();
                return;
            }
        };
        self.submit(Command::Input(capture, gesture));
    }

    /// Back has come up, its button having gone down on `on`.
    fn back(&self, on: DownOn) {
        let Some((capture, caps)) = self.settle_press(on) else { return };
        if caps.back {
            self.submit(Command::Input(capture, Gesture::Back));
        } else {
            self.control.note.replace(Some(Note::Disabled));
            self.repaint();
        }
    }

    /// A press on the live video has come up at `up`: sent naming the frame on screen as its button
    /// went down, or not at all. One still unanswered drops it with a word, never to be sent later;
    /// so do presses held back.
    fn video_pressed(&self, down: VideoDown, up: Position) {
        let c = &self.control;
        // No frame was on screen at the down: there was nothing to press on.
        let Some(at) = down.at else { return };
        let dropped = if c.busy.get().is_some() {
            Some(Note::Unanswered)
        } else if down.held_back || self.video_guarded(now_ms()) {
            Some(Note::HeldBack)
        } else {
            None
        };
        if let Some(note) = dropped {
            c.note.replace(Some(note));
            self.repaint();
            return;
        }
        let tuned = acui_model::tuning::get();
        let motion = acui_model::video_press::gesture(
            at, down.position, up, down.began.elapsed(), tuned.device_window_long_tap_ms(),
            tuned.device_window_swipe_min_px(),
        );
        let gesture = match motion {
            Some(Motion::Tap(p)) => Gesture::Tap { x: p.x, y: p.y },
            Some(Motion::LongTap(p, duration_ms)) => Gesture::LongTap { x: p.x, y: p.y, duration_ms },
            Some(Motion::Swipe(a, b, duration_ms)) => Gesture::Swipe {
                from_x: a.x, from_y: a.y, to_x: b.x, to_y: b.y, duration_ms,
            },
            None => {
                c.note.replace(Some(Note::Disabled));
                self.repaint();
                return;
            }
        };
        let key = at.frame.key;
        self.submit(Command::Press(Press { frame_seq: key.frame_seq, geometry_seq: key.geometry_seq, gesture }));
    }

    /// A press's button on the live video went down or came up at `position`.
    fn video_edge(&self, event: slint::language::PointerEvent, position: Position) {
        let c = &self.control;
        let pressed = Instant::now();
        let target = self.video_takes_presses().then_some(());
        let origin = VideoDown {
            began: pressed,
            position,
            at: self.video_at_press(position, pressed),
            held_back: self.video_guarded(now_ms()),
        };
        let Some(((), down)) = mouse(&c.video_press, event, target, origin) else { return };
        self.video_pressed(down, position);
    }

    pub(super) fn submit(&self, command: Command) {
        let c = &self.control;
        if self.closing.get() || !c.supported.get() {
            return;
        }
        // Presence goes beside a press, never instead of one, never twice at once, and never behind
        // another request.
        if command == Command::Presence {
            if c.in_flight() || !c.on_video_held() {
                return;
            }
            c.presence_out.set(true);
            if c.tx.send(command).is_err() {
                c.end();
                self.state.replace(State::Lost);
                crate::report::log(super::THREAD, "control request not submitted: reader stopped");
            }
            return;
        }
        if c.busy.get().is_some() {
            return;
        }
        let offered = match command {
            Command::Take => c.display.get().verified() && self.visible()
                && c.claim.get().is_none() && *self.state.borrow() == State::Video,
            Command::TakeVideo => c.video_ok.get() && c.display.get().verified() && self.visible()
                && c.claim.get().is_none() && *self.state.borrow() == State::Video,
            Command::Release => matches!(c.claim.get(), Some(ControlState::Waiting { .. })),
            Command::Refresh => c.display.get().verified() && self.visible()
                && c.claim.get().is_some_and(|s| c.on_captures() && deadline(s) > now_ms()),
            Command::Input(capture, _) => self.ready().is_some_and(|(shown, _)| shown == capture),
            Command::Press(_) => self.video_takes_presses(),
            Command::Close | Command::Presence => false,
        };
        if !offered {
            return;
        }
        // Invalidate before the worker can see the request, not after the receipt.
        c.invalidate();
        match command {
            Command::Refresh => {
                c.display.set(Display::Refreshing);
                // This is the capture owed after an input, if one was.
                c.follow_at.set(None);
            }
            Command::Take | Command::Release => {
                c.cancel_presses();
                self.window.set_input_enabled(false);
            }
            Command::TakeVideo => {
                c.cancel_presses();
                self.window.set_input_enabled(false);
                c.on_video.set(true);
                c.taken.set(c.taken.get().wrapping_add(1));
            }
            // Until a capture since it is on screen, a press not sent changes nothing.
            Command::Input(..) => c.awaiting.set(true),
            Command::Press(_) | Command::Close | Command::Presence => {}
        }
        c.busy.set(Some(command));
        // A capture asked for leaves what the last press came to on show.
        if !matches!(command, Command::Refresh) {
            c.note.replace(None);
        }
        if c.tx.send(command).is_err() {
            c.end();
            self.state.replace(State::Lost);
            crate::report::log(super::THREAD, "control request not submitted: reader stopped");
        }
        self.repaint();
    }

    /// An input reached its terminal: the capture that shows its result is owed `wait_ms` from now.
    /// It is owed until a refresh is sent or the control ends: a render event, hiding or a
    /// minimized window only puts it off until the window can ask (`renew_if_due`).
    fn follow_input(self: &Rc<Self>, wait_ms: u64) {
        let c = &self.control;
        c.invalidate();
        if !c.on_captures() {
            return;
        }
        c.follow_at.set(Some(now_ms().saturating_add(wait_ms)));
        let weak = Rc::downgrade(self);
        c.settle.start(TimerMode::SingleShot, Duration::from_millis(wait_ms.saturating_add(1)), move || {
            if let Some(panel) = weak.upgrade() {
                panel.renew_if_due();
                panel.repaint();
            }
        });
    }

    pub(super) fn replied(self: &Rc<Self>, reply: Reply) {
        if self.closing.get() {
            return;
        }
        let c = &self.control;
        if matches!(*self.state.borrow(), State::Failed(_) | State::Lost)
            && !matches!(&reply, Reply::Failed { .. } | Reply::Expired { .. })
        {
            return;
        }
        match reply {
            Reply::Available { video } => {
                c.supported.set(true);
                c.video_ok.set(video);
            }
            Reply::Claim(claim) => {
                match c.busy.get() {
                    // A poll may have been in flight when the person cancelled the wait.
                    Some(Command::Release) => return,
                    Some(Command::Take | Command::TakeVideo) => c.busy.set(None),
                    // A poll of the grant while a refresh or an input is under way answers
                    // for the grant alone.
                    _ => {}
                }
                let before = c.claim.replace(Some(claim));
                if !same_grant(before, claim) {
                    // A press on Cancel cannot become Hand back when a poll grants control.
                    c.cancel_presses();
                }
                if !c.timer.running() {
                    let weak = Rc::downgrade(self);
                    c.timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
                        let Some(panel) = weak.upgrade() else { return };
                        panel.renew_if_due();
                        panel.video_tick();
                        panel.repaint();
                    });
                }
                if c.on_video.get() {
                    if let ControlState::Held { expires_at_unix_ms, .. } = claim {
                        self.video_held(expires_at_unix_ms);
                    }
                } else if c.held() && !matches!(before, Some(ControlState::Held { .. })) {
                    self.shown.take();
                    self.window.set_frame(Image::default());
                    self.submit(Command::Refresh);
                }
            }
            Reply::Capture(picture, expires) => {
                let requested = c.display.get() == Display::Refreshing;
                c.busy.set(None);
                c.last_end.set(Some(now_ms()));
                c.invalidate();
                let frame = picture.frame;
                let capture = Capture {
                    frame_seq: frame.frame_seq, geometry_seq: frame.geometry_seq,
                    size: (frame.width, frame.height), expires_at_unix_ms: expires,
                };
                let captured = !frame.from_stream && frame.frame_id.is_some();
                self.shown.replace(Some(frame));
                // The old picture stays on the image until this one is set: nothing blanks between.
                self.window.set_frame(Image::from_rgba8(picture.pixels));
                // Arm the notifier only after the image and its visibility are both set.
                self.window.set_frame_ready(captured);
                if matches!(*c.note.borrow(), Some(Note::Picture(_))) {
                    c.note.replace(None);
                }
                if requested && self.capabilities(capture).is_some() {
                    c.display.set(Display::Pending(capture));
                    self.window.window().request_redraw();
                }
            }
            Reply::Committed => {
                c.busy.set(None);
                c.note.replace(Some(Note::Committed));
                self.follow_input(pace().after_input_ms);
            }
            Reply::Pressed { expires_at_unix_ms } => {
                c.busy.set(None);
                self.video_pressed_answer(expires_at_unix_ms);
                c.note.replace(Some(Note::Committed));
            }
            Reply::Present { expires_at_unix_ms, renewed } => {
                c.presence_out.set(false);
                self.video_present(expires_at_unix_ms, renewed);
            }
            // The end of a control before the takeover asked for last: that one's wait or grant stays.
            Reply::Over { taken, why } if taken != c.taken.get() => {
                let code = why.as_ref().map_or("none", |e| e.code.as_str());
                crate::report::log_quiet(super::THREAD, &format!("stale end of control on the video ignored: {code}"));
            }
            Reply::Over { why, .. } => {
                let waited = matches!(c.claim.get(), Some(ControlState::Waiting { .. }));
                c.claim.set(None);
                c.busy.set(None);
                c.cancel_presses();
                c.end_video();
                c.timer.stop();
                self.window.set_input_enabled(false);
                c.note.replace(Some(Note::Over { waited, why }));
            }
            Reply::Captures(error) => {
                // At the takeover, or at the poll of its wait: the live video was never held.
                let takeover = !c.held();
                crate::report::log(super::THREAD, &format!("on captures instead of the live video: {}", error.code));
                c.claim.set(None);
                c.cancel_presses();
                c.end_video();
                c.video_ok.set(false);
                c.fell_back.set(takeover && error.code == UNSUPPORTED);
                // The worker asks for the takeover on captures at once.
                c.busy.set(Some(Command::Take));
                self.window.set_input_enabled(false);
                c.note.replace(Some(Note::Captures { takeover }));
            }
            Reply::Released => {
                let video = c.on_video.get();
                c.end();
                c.supported.set(true);
                c.note.replace(Some(Note::Released));
                // Released on captures, the video comes anew; the live video never stopped.
                if !video {
                    self.shown.take();
                    self.window.set_frame(Image::default());
                    self.state.replace(State::Opening);
                }
            }
            Reply::Dismiss => {
                self.dismiss(true);
                return;
            }
            // What a presence refused came to says nothing to the person: the grant's end stays
            // shown, and a poll follows where the grant may have changed.
            Reply::Failed { order: Some(Command::Presence), lasts: true, .. } => c.presence_out.set(false),
            Reply::Failed { error, order: Some(Command::Press(press)), lasts: true } => {
                c.busy.set(None);
                self.video_press_refused(press, &error);
                c.note.replace(Some(Note::VideoRefused { press: true, error }));
            }
            Reply::Failed { error, order: Some(Command::TakeVideo), lasts: true } => {
                c.busy.set(None);
                c.on_video.set(false);
                c.note.replace(Some(Note::VideoRefused { press: false, error }));
            }
            Reply::Failed { error, order, lasts } => {
                let held = c.held();
                c.busy.set(None);
                c.presence_out.set(false);
                c.invalidate();
                if matches!(order, Some(Command::Refresh)) {
                    c.last_end.set(Some(now_ms()));
                }
                if error.unknown {
                    c.end();
                    self.state.replace(State::Lost);
                    self.shown.take();
                    self.window.set_frame(Image::default());
                    c.note.replace(Some(Note::Failed(error)));
                } else if !lasts && held {
                    // The Runtime ended the control: end it here at once, before the control
                    // tick can ask for another capture, and say so until the window closes.
                    c.end();
                    self.state.replace(State::Lost);
                    self.shown.take();
                    self.window.set_frame(Image::default());
                    c.note.replace(Some(Note::Ended(Some(error))));
                } else {
                    match order {
                        // Used once: a stale picture, or a gesture out of it, asks for the next,
                        // at once, since the Runtime did nothing with it.
                        Some(Command::Input(..)) if lasts => {
                            c.note.replace(Some(if error.code == STALE { Note::Again } else { Note::Failed(error) }));
                            self.follow_input(0);
                        }
                        Some(Command::Refresh) if lasts && window_capture::refusal_unpairs(&error.code) => {
                            c.unpaired.set(true);
                            c.note.replace(None);
                        }
                        Some(Command::Refresh) if lasts => {
                            c.note.replace(Some(Note::Picture(error)));
                        }
                        // The takeover on captures after the live video was refused as
                        // unsupported: this device can only be watched.
                        Some(Command::Take) if c.fell_back.get() && error.code == UNSUPPORTED => {
                            c.note.replace(Some(Note::ViewOnly));
                        }
                        _ => {
                            c.note.replace(Some(Note::Failed(error)));
                        }
                    }
                }
            }
            Reply::Expired { held } => {
                c.end();
                c.note.replace(Some(if held { Note::Ended(None) } else { Note::Expired }));
                self.state.replace(State::Lost);
            }
        }
        self.repaint();
    }

    /// What the window says of the last thing it did or was told, and whether that is a failure.
    fn note_text(&self, labels: &Labels, ready: bool, held: bool, verified: bool, available: bool) -> (bool, String) {
        let c = &self.control;
        match c.note.borrow().as_ref() {
            Some(Note::Committed) => (false, labels.device_committed.to_owned()),
            Some(Note::Released) => (false, labels.device_released.to_owned()),
            // The owner's words once the new picture is there; while it is still coming, that
            // it is coming.
            Some(Note::Again) if ready => (false, labels.device_again.to_owned()),
            Some(Note::Again) => (false, labels.device_again_coming.to_owned()),
            Some(Note::TooSoon) => (false, labels.device_fresh_guard.to_owned()),
            Some(Note::Expired) => (true, labels.device_expired.to_owned()),
            Some(Note::Ended(why)) => (true, ended(labels, why.as_ref())),
            Some(Note::Disabled) => (true, labels.device_gesture_off.to_owned()),
            Some(Note::Failed(e) | Note::Picture(e)) if e.unknown => (true, fill(labels.device_uncertain, &[&e.code])),
            Some(Note::Picture(e)) if e.code == STALE => (true, labels.device_no_capture.to_owned()),
            Some(Note::Failed(e) | Note::Picture(e)) => (true, refusal(labels, e)),
            Some(Note::Unanswered) => (false, labels.device_unanswered.to_owned()),
            Some(Note::HeldBack) => (false, labels.device_held_back.to_owned()),
            Some(Note::VideoRefused { press, error }) => (true, super::video::refusal(labels, *press, error)),
            Some(Note::Captures { takeover: true }) => (false, labels.device_captures.to_owned()),
            Some(Note::Captures { takeover: false }) => (false, labels.device_recapture.to_owned()),
            Some(Note::Over { waited, why }) => (true, super::video::over(labels, *waited, why.as_ref())),
            Some(Note::ViewOnly) => (true, labels.device_view_only.to_owned()),
            None if !held && !verified && (available || c.display.get() == Display::Unsupported) =>
                (true, labels.device_no_render.to_owned()),
            None => (false, String::new()),
        }
    }

    pub(super) fn paint_control(&self, labels: &Labels) -> bool {
        let c = &self.control;
        if let Some(claim) = c.video_claim() {
            return self.paint_video(labels, claim);
        }
        let window = &self.window;
        window.set_drag_out(false);
        window.set_reopen_visible(false);
        let now = now_ms();
        let busy = c.busy.get().is_some();
        let claim = c.claim.get();
        let held = c.held();
        let expired = claim.is_some_and(|s| now >= deadline(s));
        let available = c.supported.get() && !self.closing.get();
        let verified = c.display.get().verified();
        if let Display::Pending(capture) | Display::Presented(capture) = c.display.get() {
            if expired || !capture.usable(now, pace()) || !self.visible() {
                c.invalidate();
            }
        }
        let ready = self.ready();
        let remaining = |until: u64| window_capture::seconds_left(until, now).to_string();
        let (error, result) = self.note_text(labels, ready.is_some(), held, verified, available);
        window.set_result_error(error);
        window.set_result_text(result.into());
        window.set_controlled(held);
        window.set_back_visible(false);
        window.set_back_text(labels.device_back.into());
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
            } else if claim.is_some() {
                labels.device_queue
            } else if self.control_ended() {
                labels.device_ended_mode
            } else { labels.device_watch }.into());
            window.set_source_text(if *self.state.borrow() == State::Video { labels.device_video } else { "" }.into());
            window.set_input_enabled(false);
            window.set_frame_usable(false);
            window.set_frame_note("".into());
            return false;
        };
        let captured = self.shown.borrow().as_ref().is_some_and(|f| !f.from_stream && f.frame_id.is_some());
        window.set_mode_text(if expired { labels.device_expired_mode } else { labels.device_grant }.into());
        window.set_source_text(if captured { labels.device_authority } else { "" }.into());
        window.set_back_visible(capabilities.back);
        window.set_touch_enabled(capabilities.tap || capabilities.long_tap || capabilities.swipe);
        window.set_input_enabled(self.takes_presses());
        window.set_frame_ready(captured);
        // The old picture stays while the next one comes, marked as not yet usable.
        let marked = window_capture::shows(ready.is_some(), self.coming(), c.unpaired.get());
        window.set_frame_usable(marked == Shows::Usable);
        window.set_frame_note(match marked {
            Shows::Usable => "",
            Shows::Coming => labels.device_coming,
            Shows::OutOfDate => labels.device_out_of_date,
            Shows::Unpaired => labels.device_unpaired,
        }.into());
        let message = if matches!(c.busy.get(), Some(Command::Input(..))) || now >= expires_at_unix_ms {
            labels.device_busy.to_owned()
        } else if !verified {
            labels.device_no_render.to_owned()
        } else if marked == Shows::Unpaired {
            labels.device_unpaired.to_owned()
        } else if !captured {
            // 正在取画面 only while one is coming.
            let first = if marked == Shows::Coming { labels.device_first_capture } else { labels.device_no_picture };
            first.to_owned()
        } else {
            let actions: Vec<_> = [capabilities.tap, capabilities.long_tap, capabilities.swipe, capabilities.back]
                .into_iter().zip(labels.device_gestures)
                .filter_map(|(permitted, label)| permitted.then_some(label)).collect();
            fill(labels.device_instructions, &[&actions.join(" · ")])
        };
        window.set_status_error(!verified || marked == Shows::Unpaired);
        window.set_status_text(message.as_str().into());
        window.set_empty_text(message.into());
        true
    }

    /// The side card and the picture while the window waits for, or holds, control on its live
    /// video: the wait's end as the upper bound it is, the grant's end, whether a press is taken now
    /// and why not. False while it waits: the window's own state says the rest.
    fn paint_video(&self, labels: &Labels, claim: ControlState) -> bool {
        let c = &self.control;
        let window = &self.window;
        let now = now_ms();
        let held = matches!(claim, ControlState::Held { .. });
        let busy = c.busy.get().is_some();
        let available = c.supported.get() && !self.closing.get();
        let verified = c.display.get().verified();
        let (error, result) = self.note_text(labels, false, held, verified, available);
        let seconds = window_capture::seconds_left(deadline(claim), now).to_string();
        window.set_result_error(error);
        window.set_result_text(result.into());
        window.set_controlled(held);
        window.set_back_visible(false);
        window.set_drag_out(true);
        window.set_switch_text(if !available { "" } else if held { labels.device_return } else { labels.device_cancel }.into());
        window.set_switch_enabled(available && (held || (now < deadline(claim) && !busy)));
        window.set_remaining_text(fill(if held { labels.device_until } else { labels.device_wait_most }, &[&seconds]).into());
        window.set_mode_text(if held { labels.device_grant } else { labels.device_queue }.into());
        window.set_source_text(labels.device_video.into());
        let stalled = self.stall_suspected();
        window.set_reopen_visible(stalled);
        window.set_reopen_text(labels.device_reopen.into());
        if !held {
            window.set_input_enabled(false);
            window.set_frame_usable(false);
            window.set_frame_note("".into());
            return false;
        }
        let live = *self.state.borrow() == State::Video;
        let takes = self.video_takes_presses();
        let guarded = self.video_guarded(now);
        window.set_frame_ready(live);
        window.set_touch_enabled(true);
        window.set_input_enabled(takes);
        let usable = takes && !guarded && !busy;
        window.set_frame_usable(usable);
        window.set_frame_note(if usable || !live {
            ""
        } else if busy {
            labels.device_sending
        } else if guarded {
            labels.device_frame_wait
        } else {
            labels.device_no_render
        }.into());
        let message = if !verified {
            labels.device_no_render.to_owned()
        } else if !live {
            labels.device_video_paused.to_owned()
        } else if stalled {
            labels.device_stall.to_owned()
        } else {
            fill(labels.device_video_instructions, &[&labels.device_gestures[..3].join(" · ")])
        };
        window.set_status_error(!verified || !live);
        window.set_status_text(message.as_str().into());
        window.set_empty_text(message.into());
        true
    }
}

/// What a refusal says.
fn refusal(labels: &Labels, e: &ControlError) -> String {
    match e.code.as_str() {
        UNSUPPORTED => labels.device_not_paired.to_owned(),
        STALE => labels.device_again.to_owned(),
        "live_view_control_expired" => labels.device_expired.to_owned(),
        "live_view_control_point_outside" | "invalid_live_view_control" => labels.device_gesture_off.to_owned(),
        "live_view_control_busy" => labels.device_control_busy.to_owned(),
        "live_view_control_unavailable" => labels.device_control_unavailable.to_owned(),
        "live_view_control_lost" | "live_view_control_invalid" => labels.device_grant_lost.to_owned(),
        code => fill(labels.device_denied, &[code]),
    }
}

/// That the control held ended, and why: its time ran out (none, or the Runtime's word that it
/// did), or the Runtime's refusal that ended it.
fn ended(labels: &Labels, why: Option<&ControlError>) -> String {
    let reason = match why {
        Some(e) if e.code != "live_view_control_expired" => refusal(labels, e),
        _ => labels.device_time_up.to_owned(),
    };
    fill(labels.device_ended, &[&reason])
}
