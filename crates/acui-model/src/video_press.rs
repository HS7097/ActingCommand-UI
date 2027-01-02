// SPDX-License-Identifier: GPL-3.0-only
//! Control on a device window's live video (Runtime 0.12.206, `runtime-client` 57; Runtime 5ebf5782
//! `contracts/live-view.md:296-445`, "Control on the live video"): the person takes the device over,
//! the video goes on, and one press goes out for each time the left button goes down on the frame on
//! screen and comes up. There is no picture to ask for first. What this file decides, with no clock
//! and no toolkit (every time is given, in unix milliseconds, as the Runtime's are):
//!
//! - what a press is ([`gesture`]): a tap, a long tap or a drag, in the pixels of the frame on screen
//!   as the button went down, the end of a drag that left the picture taken to its edge
//!   (`live-view.md:333-338`);
//! - what a refusal leads to ([`refused`], [`after_press`], [`after_takeover`], [`after_poll`],
//!   [`after_presence`]): the Runtime's codes and the word beside them (`live-view.md:413-436`), with
//!   the code over the contract where the two differ (the coordinator's notes of 01-03, §九);
//! - which of a person's requests still go once the control ended while they waited in the queue
//!   ([`sends`]): none of a control the Runtime ended, whose end was said once;
//! - the grant's time as the answers give it, and when to say that somebody is there ([`Hold`],
//!   [`presence_now`]; `live-view.md:374-382`): only for a person who moves the pointer in the window,
//!   once less than half of the time last given is left, never on a timer;
//! - when presses are taken again after a turn of the screen or the video's return ([`Guard`];
//!   `live-view.md:434-436`, `:352-354`);
//! - when the video may hang ([`Stall`]; `live-view.md:438-440`): a number of presses in a row made,
//!   none followed by a new frame within a wait.

use std::time::Duration;

use crate::shown_frame::{FrameKey, VideoPress};
use crate::window_gesture::{Gesture, Point, Position};

/// The longest a press may be held: `duration_ms` is 1 to 60 000 (Runtime 5ebf5782
/// `crates/actingcommand-contract/src/runtime/live_view_control.rs:44-62`, `validate_duration`).
pub const MOST_MS: u64 = 60_000;

/// A point on the image at `position`, in the pixels of a frame of `size`, taken to the nearest
/// pixel of the frame's edge when it is off the image: the end of a drag that left the picture.
/// Inside the image it is the pixel `Position::pixel` gives. None for a rectangle of no size, and
/// for a value that is not a number.
pub fn to_edge(position: Position, size: (u32, u32)) -> Option<Point> {
    fn axis(value: f32, span: f32, size: u32) -> Option<u32> {
        if !value.is_finite() || !span.is_finite() || span <= 0.0 || size == 0 {
            return None;
        }
        let pixel = (f64::from(value) * f64::from(size) / f64::from(span)).floor();
        Some(pixel.clamp(0.0, f64::from(size - 1)) as u32)
    }
    Some(Point { x: axis(position.x, position.width, size.0)?, y: axis(position.y, position.height, size.1)? })
}

/// What a press is whose button went down on `down` (the frame on screen then, and the point on it
/// in that frame's pixels) at `start`, and came up at `end` after `held`: a drag when the pointer
/// moved `swipe_min_px` logical pixels or more to another pixel of that frame, its end taken to the
/// frame's edge when it left the picture; else a long tap when it was held `long_tap_ms` or more;
/// else a tap. Its duration is how long it was really held, 1 ms at least. The end counts in the
/// frame of the down however many frames came meanwhile (`live-view.md:333-337`). None when the image
/// was laid out anew in between (the window or the frame's rectangle changed size), and for a press
/// held longer than [`MOST_MS`].
pub fn gesture(
    down: VideoPress, start: Position, end: Position, held: Duration, long_tap_ms: u64, swipe_min_px: f32,
) -> Option<Gesture> {
    if (start.width, start.height) != (end.width, end.height) || held > Duration::from_millis(MOST_MS) {
        return None;
    }
    let ms = u64::try_from(held.as_millis()).unwrap_or(MOST_MS).max(1);
    let from = down.point;
    let to = to_edge(end, down.frame.key.size)?;
    let moved = (start.x - end.x).hypot(start.y - end.y);
    if to != from && moved >= swipe_min_px {
        Some(Gesture::Swipe(from, to, ms))
    } else if ms >= long_tap_ms {
        Some(Gesture::LongTap(from, ms))
    } else {
        Some(Gesture::Tap(from))
    }
}

/// A refusal of a request on the live video, by its code and the word beside it (Runtime 5ebf5782
/// `crates/actingcommand-contract/src/outcome/keys.rs`: `live_view_geometry_part`,
/// `live_view_late_cause`, `live_view_video_problem`), which every detail of a receipt keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// `live_view_control_geometry_changed`, `sequence`: the press named an older geometry than the
    /// video has.
    OldGeometry,
    /// The same, `size` (or no word this file knows): the screen or the video's newest picture has
    /// another size, which the window does not show yet.
    NewSize,
    /// The same, `rotation`: the screen turned, and the window shows it as it is or cannot tell.
    Turned,
    /// `live_view_control_video_late`, `behind`: the video is behind the device by `elapsed_ms`.
    Behind,
    /// The same, `superseded` (or no word this file knows): the screen had changed before the press,
    /// or the video was gone since the frame came.
    Superseded,
    /// The same, `gesture`: the screen changed under a gesture longer than `limit_ms`.
    Changing,
    /// `live_view_control_video_unusable`, `not_live` (or no word this file knows): no video now, or
    /// none since it came back.
    NotLive,
    /// The same, `geometry_unknown`: no frame whose place on the screen is known.
    GeometryUnknown,
    /// `live_view_control_gesture_too_long`: the device's touch cannot make it; it must be shorter than
    /// `limit_ms`.
    TooLong,
    /// `live_view_control_busy`: other work at the device, another window's control, or (before
    /// `held`) a press or presence too soon.
    Busy,
    /// `live_view_control_point_outside`: a point off the frame, which this window never sends.
    Outside,
    /// `live_view_control_other_display`: the application's touches land on another display.
    OtherDisplay,
    /// `live_view_control_unsupported`: no such control of this device, or a `back`.
    Unsupported,
    /// `live_view_control_unavailable`: at a press, a gesture longer than what is left of the window or
    /// the grant, the device kept (Runtime 5ebf5782 `crates/runtime-host/src/tests/gate_live_view_s6/
    /// video_control.rs:1652-1662`); else a device fenced, lent, a host too busy, an emulator not
    /// confirmed.
    Unavailable,
    /// `live_view_control_expired`: the wait or the grant ran out.
    Expired,
    /// `live_view_control_lost`: more urgent work took the device.
    Lost,
    /// `live_view_control_invalid`: the window ended, the phone was unplugged, the device changed.
    Invalid,
    /// `capacity_admission_refused`: the disk is full.
    Full,
    /// Any other code.
    Other,
}

/// `code`, with `part` the word beside it when there is one.
pub fn refused(code: &str, part: Option<&str>) -> Refused {
    match (code, part) {
        ("live_view_control_geometry_changed", Some("sequence")) => Refused::OldGeometry,
        ("live_view_control_geometry_changed", Some("rotation")) => Refused::Turned,
        ("live_view_control_geometry_changed", _) => Refused::NewSize,
        ("live_view_control_video_late", Some("behind")) => Refused::Behind,
        ("live_view_control_video_late", Some("gesture")) => Refused::Changing,
        ("live_view_control_video_late", _) => Refused::Superseded,
        ("live_view_control_video_unusable", Some("geometry_unknown")) => Refused::GeometryUnknown,
        ("live_view_control_video_unusable", _) => Refused::NotLive,
        ("live_view_control_gesture_too_long", _) => Refused::TooLong,
        ("live_view_control_busy", _) => Refused::Busy,
        ("live_view_control_point_outside", _) => Refused::Outside,
        ("live_view_control_other_display", _) => Refused::OtherDisplay,
        ("live_view_control_unsupported", _) => Refused::Unsupported,
        ("live_view_control_unavailable", _) => Refused::Unavailable,
        ("live_view_control_expired", _) => Refused::Expired,
        ("live_view_control_lost", _) => Refused::Lost,
        ("live_view_control_invalid", _) => Refused::Invalid,
        ("capacity_admission_refused", _) => Refused::Full,
        _ => Refused::Other,
    }
}

/// What the window does after the Runtime denied a press (a receipt `denied`; one `failed` has
/// handed the device back and says nothing of whether it was pressed, `live-view.md:270-272`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterPress {
    /// Drop it: the device is still held, and the person may press again at once.
    Again,
    /// Drop it, and take no press until a frame of a geometry after the one pressed is on screen,
    /// for the turn's wait at most.
    NewGeometry,
    /// Drop it, and take no press until a frame after the one pressed is on screen.
    NewFrame,
    /// The device may still be held (a gesture longer than the time left): renew the window, then
    /// poll to learn whether it is.
    Confirm,
    /// Hand this control back and take the device over again on captures (`take_over`): the video
    /// cannot be pressed on any more.
    Captures,
    /// The control is over; the window goes on showing the video.
    Over,
}

/// After a press denied `refused`. `again_unknown`: it was one more `GeometryUnknown`, on a frame
/// newer than the one refused so before, so a new frame did not help (`live-view.md:425`).
pub fn after_press(refused: Refused, again_unknown: bool) -> AfterPress {
    match refused {
        Refused::OldGeometry | Refused::NewSize => AfterPress::NewGeometry,
        Refused::GeometryUnknown if again_unknown => AfterPress::Captures,
        Refused::NotLive | Refused::GeometryUnknown => AfterPress::NewFrame,
        Refused::Unavailable => AfterPress::Confirm,
        Refused::OtherDisplay | Refused::Unsupported => AfterPress::Captures,
        Refused::Expired | Refused::Lost | Refused::Invalid => AfterPress::Over,
        Refused::Turned
        | Refused::Behind
        | Refused::Superseded
        | Refused::Changing
        | Refused::TooLong
        | Refused::Busy
        | Refused::Outside
        | Refused::Full
        | Refused::Other => AfterPress::Again,
    }
}

/// What the window does after the Runtime denied `take_over_video`: no control was granted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterTakeover {
    /// This device or application cannot be pressed on in its video: take it over on captures in the
    /// same window at once (`take_over`; `live-view.md:428-429`).
    Captures,
    /// Say why; the person may try again.
    Refused,
}

pub fn after_takeover(refused: Refused) -> AfterTakeover {
    match refused {
        Refused::OtherDisplay | Refused::Unsupported => AfterTakeover::Captures,
        _ => AfterTakeover::Refused,
    }
}

/// What the window does after the Runtime refused a `poll` of its takeover on the live video. Refused,
/// whatever its code, the control is over (Runtime 5ebf5782 `crates/runtime-host/src/host/
/// live_control.rs:901-905`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterPoll {
    /// The poll of a wait was where the device came and its screen was read (`live_control.rs:
    /// 788-798`, `live_video.rs:466-469`), and this device or application cannot be pressed on in its
    /// video: take it over on captures in the same window at once, as after a takeover refused so
    /// (`live-view.md:319-321`, `:428-429`).
    Captures,
    /// The window goes on showing the video.
    Over,
}

/// After a `poll` refused `refused`, the takeover waiting until then (`waited`) or held.
pub fn after_poll(refused: Refused, waited: bool) -> AfterPoll {
    match after_takeover(refused) {
        AfterTakeover::Captures if waited => AfterPoll::Captures,
        _ => AfterPoll::Over,
    }
}

/// What the window does after the Runtime refused `presence`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterPresence {
    /// Nothing: other work at the device just then.
    Nothing,
    /// Poll to learn whether the device is still held.
    Confirm,
    /// The control is over.
    Over,
}

/// After `presence` refused `refused`. `failed`: its receipt was `failed`, not `denied`, which has
/// handed the device back whatever the code (Runtime 5ebf5782 `crates/runtime-host/src/host/
/// live_control.rs:1013-1033`; the coordinator's notes of 01-03, §4.2).
pub fn after_presence(refused: Refused, failed: bool) -> AfterPresence {
    match refused {
        _ if failed => AfterPresence::Over,
        Refused::Busy => AfterPresence::Nothing,
        Refused::Expired | Refused::Lost | Refused::Invalid => AfterPresence::Over,
        _ => AfterPresence::Confirm,
    }
}

/// The claim the window's worker has as it takes a person's request from its queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claimed {
    /// None: never asked for, handed back, or ended by the Runtime, which has said so once.
    Nothing,
    /// A takeover that waits, of either kind.
    Waiting,
    /// The device held on the live video.
    OnVideo,
    /// The device held on captures.
    OnCaptures,
}

/// A request a person made on a window that acts on its live video, as its worker takes it from its
/// queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Press,
    Presence,
    /// Cancel the wait.
    Release,
}

/// Whether the worker sends `asked`, the claim standing as `claimed`: a press or presence while the
/// device is held on the live video, a release while there is a claim to release. Otherwise the
/// control ended while the request waited in the queue, and the window has said why once already:
/// the request goes nowhere, with no word more, and the window watches on.
pub fn sends(asked: Asked, claimed: Claimed) -> bool {
    match asked {
        Asked::Press | Asked::Presence => claimed == Claimed::OnVideo,
        Asked::Release => claimed != Claimed::Nothing,
    }
}

/// The grant's end as the Runtime's answers give it, and how long the grant was when it was last
/// given or renewed: each answer whose end is later than the one known begins a new span from now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub expires_at_ms: u64,
    pub span_ms: u64,
    /// Presence keeps the device no more (`renewed: false` with less than half of the span left): no
    /// presence is sent until the next press is made.
    pub quiet: bool,
}

impl Hold {
    /// `held`, its end `expires_at_ms`, answered at `now_ms`.
    pub const fn granted(now_ms: u64, expires_at_ms: u64) -> Self {
        Self { expires_at_ms, span_ms: expires_at_ms.saturating_sub(now_ms), quiet: false }
    }

    /// Another answer with the grant's end: a `poll`'s `held`.
    pub fn answered(&mut self, now_ms: u64, expires_at_ms: u64) {
        if expires_at_ms > self.expires_at_ms {
            self.span_ms = expires_at_ms.saturating_sub(now_ms);
        }
        self.expires_at_ms = expires_at_ms;
    }

    /// A press was made: presence may keep the device again.
    pub fn pressed(&mut self, now_ms: u64, expires_at_ms: u64) {
        self.answered(now_ms, expires_at_ms);
        self.quiet = false;
    }

    /// `present`: `renewed: false` with less than half of the span left stops presence
    /// (`live-view.md:379-382`); with more left, something else renewed the grant already.
    pub fn present(&mut self, now_ms: u64, expires_at_ms: u64, renewed: bool) {
        self.answered(now_ms, expires_at_ms);
        if !renewed && self.under_half(now_ms) {
            self.quiet = true;
        }
    }

    pub const fn left_ms(&self, now_ms: u64) -> u64 {
        self.expires_at_ms.saturating_sub(now_ms)
    }

    /// Less than half of the span is left.
    pub const fn under_half(&self, now_ms: u64) -> bool {
        self.left_ms(now_ms).saturating_mul(2) < self.span_ms
    }
}

/// Whether to send `presence` now: the person moved the pointer in the window since the last look
/// (`moved`), less than half of the span is left but the grant has not ended, presence still keeps the
/// device, and no other request is waiting for its answer.
pub fn presence_now(hold: Hold, now_ms: u64, moved: bool, in_flight: bool) -> bool {
    moved && !in_flight && !hold.quiet && now_ms < hold.expires_at_ms && hold.under_half(now_ms)
}

/// What holds presses back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    /// After a turn: until a frame of a geometry after `geometry_seq` is on screen, or `until_ms` at
    /// the latest, since a screen turned and back may leave the geometry as it was.
    Geometry { geometry_seq: u64, until_ms: u64 },
    /// Until a frame after `frame_seq` is on screen: the video came back, or had none to press on.
    Frame { frame_seq: u64 },
}

impl Guard {
    /// After a refusal that asks for a new geometry, the press having named `geometry_seq`, at
    /// `now_ms`, with `wait_ms` the turn's wait.
    pub const fn turned(geometry_seq: u64, now_ms: u64, wait_ms: u64) -> Self {
        Self::Geometry { geometry_seq, until_ms: now_ms.saturating_add(wait_ms) }
    }

    /// Whether presses are taken again, `shown` the frame on screen.
    pub fn lifted(self, shown: Option<FrameKey>, now_ms: u64) -> bool {
        match self {
            Self::Geometry { geometry_seq, until_ms } => {
                now_ms >= until_ms || shown.is_some_and(|frame| frame.geometry_seq > geometry_seq)
            }
            Self::Frame { frame_seq } => shown.is_some_and(|frame| frame.frame_seq > frame_seq),
        }
    }
}

/// Whether the video may hang (it looks like a screen that stands still): `presses` presses made in
/// a row, and after none of them a frame newer than the one on screen at its answer within `wait_ms`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stall {
    streak: u32,
    /// The frame on screen at the last press's answer (0 for none), and when its wait ends.
    watch: Option<(u64, u64)>,
}

impl Stall {
    /// A press was made, answered at `now_ms`, `shown` the frame on screen then. A press before the
    /// last one's wait ended, with no new frame meanwhile, leaves that one undecided: it counts for
    /// neither.
    pub fn pressed(&mut self, shown: Option<u64>, now_ms: u64, wait_ms: u64) {
        self.observe(shown, now_ms);
        self.watch = Some((shown.unwrap_or(0), now_ms.saturating_add(wait_ms)));
    }

    /// What is on screen at `now_ms`: a newer frame ends the run; a wait ended without one counts.
    pub fn observe(&mut self, shown: Option<u64>, now_ms: u64) {
        let Some((frame_seq, due_ms)) = self.watch else { return };
        if shown.is_some_and(|seq| seq > frame_seq) {
            *self = Self::default();
        } else if now_ms >= due_ms {
            self.streak = self.streak.saturating_add(1);
            self.watch = None;
        }
    }

    /// A press refused, or the control over: the run of presses is broken.
    pub fn broken(&mut self) {
        *self = Self::default();
    }

    pub const fn suspected(&self, presses: u32) -> bool {
        self.streak >= presses
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::shown_frame::ShownFrame;

    const LONG: u64 = 500;
    const SWIPE: f32 = 4.0;

    fn key(frame_seq: u64, geometry_seq: u64) -> FrameKey {
        FrameKey { frame_seq, geometry_seq, size: (1280, 720) }
    }

    /// A press at `(x, y)` of an image 640 x 360 logical pixels, a 1280 x 720 frame on it.
    fn at(x: f32, y: f32) -> Position {
        Position { x, y, width: 640.0, height: 360.0 }
    }

    fn down(x: f32, y: f32) -> VideoPress {
        let frame = ShownFrame { key: key(9, 2), shown_at: Instant::now() };
        let point = crate::shown_frame::frame_point(at(x, y), frame.key.size).expect("on the image");
        VideoPress { frame, point, age: Duration::ZERO }
    }

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn a_press_held_still_is_a_tap_until_it_is_held_long_enough_for_a_long_tap() {
        let start = at(100.0, 50.0);
        let p = Point { x: 200, y: 100 };
        assert_eq!(gesture(down(100.0, 50.0), start, start, ms(80), LONG, SWIPE), Some(Gesture::Tap(p)));
        assert_eq!(gesture(down(100.0, 50.0), start, start, ms(499), LONG, SWIPE), Some(Gesture::Tap(p)));
        assert_eq!(gesture(down(100.0, 50.0), start, start, ms(500), LONG, SWIPE), Some(Gesture::LongTap(p, 500)));
        // A jitter under the least a drag moves is still a press where it went down.
        let jitter = at(102.0, 51.0);
        assert_eq!(gesture(down(100.0, 50.0), start, jitter, ms(900), LONG, SWIPE), Some(Gesture::LongTap(p, 900)));
        // Its duration is how long it was held, one millisecond at least.
        assert_eq!(gesture(down(100.0, 50.0), start, start, Duration::ZERO, 0, SWIPE), Some(Gesture::LongTap(p, 1)));
    }

    #[test]
    fn a_drag_keeps_the_frame_of_its_down_and_an_end_off_the_picture_is_taken_to_its_edge() {
        let start = at(100.0, 50.0);
        let from = Point { x: 200, y: 100 };
        assert_eq!(
            gesture(down(100.0, 50.0), start, at(300.0, 50.0), ms(250), LONG, SWIPE),
            Some(Gesture::Swipe(from, Point { x: 600, y: 100 }, 250)),
        );
        // Past the right and the bottom edge, and before the left and the top one.
        assert_eq!(
            gesture(down(100.0, 50.0), start, at(900.0, 400.0), ms(250), LONG, SWIPE),
            Some(Gesture::Swipe(from, Point { x: 1279, y: 719 }, 250)),
        );
        assert_eq!(
            gesture(down(100.0, 50.0), start, at(-40.0, -1.0), ms(250), LONG, SWIPE),
            Some(Gesture::Swipe(from, Point { x: 0, y: 0 }, 250)),
        );
        // Exactly on the far edge is off the image: its last pixel.
        assert_eq!(to_edge(at(640.0, 360.0), (1280, 720)), Some(Point { x: 1279, y: 719 }));
        // Inside, the same pixel as the image's own.
        let inside = at(320.25, 180.75);
        assert_eq!(to_edge(inside, (1280, 720)), inside.pixel((1280, 720)));
        // A drag that comes back where it began is a press there.
        assert_eq!(gesture(down(100.0, 50.0), start, start, ms(700), LONG, SWIPE), Some(Gesture::LongTap(from, 700)));
    }

    #[test]
    fn a_press_laid_out_anew_held_too_long_or_off_any_number_is_none() {
        let start = at(100.0, 50.0);
        let resized = Position { width: 641.0, ..at(100.0, 50.0) };
        assert_eq!(gesture(down(100.0, 50.0), start, resized, ms(80), LONG, SWIPE), None);
        assert_eq!(gesture(down(100.0, 50.0), start, start, ms(MOST_MS + 1), LONG, SWIPE), None);
        assert_eq!(
            gesture(down(100.0, 50.0), start, start, ms(MOST_MS), LONG, SWIPE),
            Some(Gesture::LongTap(Point { x: 200, y: 100 }, MOST_MS)),
        );
        for end in [at(f32::NAN, 1.0), at(1.0, f32::INFINITY)] {
            assert_eq!(gesture(down(100.0, 50.0), start, end, ms(80), LONG, SWIPE), None);
        }
        assert_eq!(to_edge(Position { x: 1.0, y: 1.0, width: 0.0, height: 360.0 }, (1280, 720)), None);
        assert_eq!(to_edge(at(1.0, 1.0), (0, 720)), None);
    }

    #[test]
    fn every_code_and_word_is_read_and_an_unknown_word_waits_as_the_nearest() {
        for (code, part, expected) in [
            ("live_view_control_geometry_changed", Some("sequence"), Refused::OldGeometry),
            ("live_view_control_geometry_changed", Some("size"), Refused::NewSize),
            ("live_view_control_geometry_changed", Some("rotation"), Refused::Turned),
            ("live_view_control_geometry_changed", None, Refused::NewSize),
            ("live_view_control_video_late", Some("behind"), Refused::Behind),
            ("live_view_control_video_late", Some("superseded"), Refused::Superseded),
            ("live_view_control_video_late", Some("gesture"), Refused::Changing),
            ("live_view_control_video_late", Some("later"), Refused::Superseded),
            ("live_view_control_video_unusable", Some("not_live"), Refused::NotLive),
            ("live_view_control_video_unusable", Some("geometry_unknown"), Refused::GeometryUnknown),
            ("live_view_control_video_unusable", None, Refused::NotLive),
            ("live_view_control_gesture_too_long", None, Refused::TooLong),
            ("live_view_control_busy", None, Refused::Busy),
            ("live_view_control_point_outside", None, Refused::Outside),
            ("live_view_control_other_display", None, Refused::OtherDisplay),
            ("live_view_control_unsupported", None, Refused::Unsupported),
            ("live_view_control_unavailable", None, Refused::Unavailable),
            ("live_view_control_expired", None, Refused::Expired),
            ("live_view_control_lost", None, Refused::Lost),
            ("live_view_control_invalid", None, Refused::Invalid),
            ("capacity_admission_refused", None, Refused::Full),
            ("input_backend_operation_failed", None, Refused::Other),
        ] {
            assert_eq!(refused(code, part), expected, "{code} {part:?}");
        }
    }

    #[test]
    fn a_denied_press_keeps_the_device_but_for_the_codes_that_end_the_control() {
        use AfterPress::*;
        for (refusal, expected) in [
            (Refused::OldGeometry, NewGeometry),
            (Refused::NewSize, NewGeometry),
            (Refused::Turned, Again),
            (Refused::Behind, Again),
            (Refused::Superseded, Again),
            (Refused::Changing, Again),
            (Refused::NotLive, NewFrame),
            (Refused::GeometryUnknown, NewFrame),
            (Refused::TooLong, Again),
            (Refused::Busy, Again),
            (Refused::Outside, Again),
            (Refused::OtherDisplay, Captures),
            (Refused::Unsupported, Captures),
            (Refused::Unavailable, Confirm),
            (Refused::Expired, Over),
            (Refused::Lost, Over),
            (Refused::Invalid, Over),
            (Refused::Other, Again),
        ] {
            assert_eq!(after_press(refusal, false), expected, "{refusal:?}");
        }
        // A geometry still unknown on a newer frame: a new frame does not help.
        assert_eq!(after_press(Refused::GeometryUnknown, true), Captures);
        assert_eq!(after_press(Refused::NotLive, true), NewFrame);
    }

    #[test]
    fn a_takeover_on_another_display_or_an_unsupported_touch_goes_on_captures() {
        assert_eq!(after_takeover(Refused::OtherDisplay), AfterTakeover::Captures);
        assert_eq!(after_takeover(Refused::Unsupported), AfterTakeover::Captures);
        for refusal in [Refused::Busy, Refused::Full, Refused::Unavailable, Refused::Invalid, Refused::Other] {
            assert_eq!(after_takeover(refusal), AfterTakeover::Refused, "{refusal:?}");
        }
        assert_eq!(after_presence(Refused::Busy, false), AfterPresence::Nothing);
        for refusal in [Refused::Expired, Refused::Lost, Refused::Invalid] {
            assert_eq!(after_presence(refusal, false), AfterPresence::Over, "{refusal:?}");
        }
        for refusal in [Refused::Unavailable, Refused::NotLive, Refused::Other] {
            assert_eq!(after_presence(refusal, false), AfterPresence::Confirm, "{refusal:?}");
        }
        // A `failed` receipt has handed the device back, whatever its code: no poll to learn it.
        for refusal in [Refused::Busy, Refused::Unavailable, Refused::Other, Refused::Lost] {
            assert_eq!(after_presence(refusal, true), AfterPresence::Over, "{refusal:?}");
        }
    }

    #[test]
    fn a_poll_refused_ends_the_control_and_a_wait_refused_for_the_video_goes_on_captures() {
        // The poll of a wait that read the screen: another display or a touch of another kind goes on
        // captures in the same window, as a takeover refused so.
        assert_eq!(after_poll(Refused::OtherDisplay, true), AfterPoll::Captures);
        assert_eq!(after_poll(Refused::Unsupported, true), AfterPoll::Captures);
        // A grant polled is over, whatever the code.
        assert_eq!(after_poll(Refused::OtherDisplay, false), AfterPoll::Over);
        assert_eq!(after_poll(Refused::Unsupported, false), AfterPoll::Over);
        for refusal in [
            Refused::Full, Refused::Expired, Refused::Lost, Refused::Invalid, Refused::Unavailable,
            Refused::Busy, Refused::Other,
        ] {
            assert_eq!(after_poll(refusal, true), AfterPoll::Over, "{refusal:?}");
            assert_eq!(after_poll(refusal, false), AfterPoll::Over, "{refusal:?}");
        }
    }

    #[test]
    fn a_request_queued_behind_the_end_of_its_control_goes_nowhere() {
        use Claimed::*;
        for (asked, claimed, sent) in [
            (Asked::Press, OnVideo, true),
            (Asked::Press, Nothing, false),
            (Asked::Press, Waiting, false),
            (Asked::Press, OnCaptures, false),
            (Asked::Presence, OnVideo, true),
            (Asked::Presence, Nothing, false),
            (Asked::Presence, Waiting, false),
            (Asked::Presence, OnCaptures, false),
            // Cancelling a wait the Runtime ended meanwhile cancels nothing: the window watches on.
            (Asked::Release, Nothing, false),
            (Asked::Release, Waiting, true),
            (Asked::Release, OnVideo, true),
            (Asked::Release, OnCaptures, true),
        ] {
            assert_eq!(sends(asked, claimed), sent, "{asked:?} {claimed:?}");
        }
    }

    #[test]
    fn the_span_is_the_time_given_at_each_later_end_and_half_of_it_is_read_off_the_answers() {
        // Held at 0 for 120 s.
        let mut hold = Hold::granted(0, 120_000);
        assert_eq!(hold.span_ms, 120_000);
        assert!(!hold.under_half(60_000));
        assert!(hold.under_half(60_001));
        // A poll with the same end moves nothing.
        hold.answered(70_000, 120_000);
        assert_eq!((hold.expires_at_ms, hold.span_ms), (120_000, 120_000));
        // A press renewed it at 70 s: a new span of 120 s from then.
        hold.pressed(70_000, 190_000);
        assert_eq!((hold.expires_at_ms, hold.span_ms), (190_000, 120_000));
        assert_eq!(hold.left_ms(130_000), 60_000);
        assert!(!hold.under_half(130_000) && hold.under_half(130_001));
        // A set hold of a minute: the half is thirty seconds, not sixty.
        let short = Hold::granted(1_000, 61_000);
        assert!(!short.under_half(31_000) && short.under_half(31_001));
        // An earlier end, as a poll may answer, is taken, the span kept.
        hold.answered(131_000, 150_000);
        assert_eq!((hold.expires_at_ms, hold.span_ms), (150_000, 120_000));
        assert_eq!(hold.left_ms(200_000), 0);
    }

    #[test]
    fn presence_goes_only_for_a_person_who_moves_past_half_the_span_and_stops_when_it_keeps_nothing() {
        let hold = Hold::granted(0, 120_000);
        assert!(!presence_now(hold, 59_000, true, false));
        assert!(presence_now(hold, 61_000, true, false));
        // Nobody moved, another request waiting, or the grant over: none.
        assert!(!presence_now(hold, 61_000, false, false));
        assert!(!presence_now(hold, 61_000, true, true));
        assert!(!presence_now(hold, 120_000, true, false));
        // Renewed: a new span from the answer.
        let mut renewed = hold;
        renewed.present(61_000, 181_000, true);
        assert!(!renewed.quiet && !presence_now(renewed, 100_000, true, false));
        // Not renewed with more than half left: something else renewed it; go on by the new end.
        let mut already = hold;
        already.present(61_000, 170_000, false);
        assert!(!already.quiet);
        assert_eq!(already.expires_at_ms, 170_000);
        // Not renewed with less than half left: presence keeps the device no more until a press.
        let mut spent = hold;
        spent.present(61_000, 120_000, false);
        assert!(spent.quiet && !presence_now(spent, 90_000, true, false));
        spent.pressed(90_000, 210_000);
        assert!(!spent.quiet && presence_now(spent, 151_000, true, false));
    }

    #[test]
    fn after_a_turn_presses_wait_for_a_newer_geometry_two_seconds_at_most_and_a_frame_guard_for_its_frame() {
        let guard = Guard::turned(2, 10_000, 2_000);
        assert_eq!(guard, Guard::Geometry { geometry_seq: 2, until_ms: 12_000 });
        assert!(!guard.lifted(Some(key(12, 2)), 11_999));
        assert!(!guard.lifted(None, 11_999));
        assert!(guard.lifted(Some(key(13, 3)), 10_500));
        // A screen turned and back may leave the number as it was: not for ever.
        assert!(guard.lifted(Some(key(12, 2)), 12_000));
        assert!(guard.lifted(None, 12_000));
        // A frame newer than the one pressed, whatever its geometry, and no time.
        let frame = Guard::Frame { frame_seq: 40 };
        assert!(!frame.lifted(Some(key(40, 2)), u64::MAX));
        assert!(!frame.lifted(None, u64::MAX));
        assert!(frame.lifted(Some(key(41, 2)), 0));
    }

    #[test]
    fn three_presses_with_no_new_frame_within_their_waits_are_a_video_that_may_hang() {
        let mut stall = Stall::default();
        for (n, at) in [(1u32, 0u64), (2, 3_000), (3, 6_000)] {
            stall.pressed(Some(50), at, 2_000);
            stall.observe(Some(50), at + 1_999);
            assert!(!stall.suspected(n), "{n} before its wait ends");
            stall.observe(Some(50), at + 2_000);
            assert!(stall.suspected(n) && !stall.suspected(n + 1), "{n}");
        }
        // A new frame ends the run.
        stall.pressed(Some(50), 9_000, 2_000);
        stall.observe(Some(51), 9_500);
        assert!(!stall.suspected(1));
        // A press before the last one's wait ended leaves it undecided.
        let mut quick = Stall::default();
        quick.pressed(Some(7), 0, 2_000);
        quick.pressed(Some(7), 1_000, 2_000);
        quick.observe(Some(7), 3_000);
        assert!(quick.suspected(1) && !quick.suspected(2));
        // A refusal breaks the run; nothing on screen counts any frame as new.
        quick.broken();
        assert!(!quick.suspected(1));
        quick.pressed(None, 0, 2_000);
        quick.observe(Some(1), 100);
        quick.observe(Some(1), 5_000);
        assert!(!quick.suspected(1));
    }
}
