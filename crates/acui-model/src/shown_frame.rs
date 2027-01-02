// SPDX-License-Identifier: GPL-3.0-only
//! The live video frame a device window has actually drawn, and a press on it. Runtime 0.12.206
//! is to bind a press on the live video to a capture it takes at the click: the console sends the
//! press in video pixels with the `frame_seq` and `geometry_seq` of the frame on screen at the
//! click, and the Runtime refuses a stale geometry. So a frame read off the surface, or set on the
//! image, is not on screen until a draw of it has finished; one drawn stays on screen until the
//! next draw, or until the window's video stops.

use std::time::{Duration, Instant};

use crate::window_gesture::{Point, Position};

/// A video frame as the surface numbers it: no pixels and no time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameKey {
    pub frame_seq: u64,
    pub geometry_seq: u64,
    /// Its own width and height, in surface pixels.
    pub size: (u32, u32),
}

/// The video frame on screen, and when the draw that first put it there finished (monotonic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownFrame {
    pub key: FrameKey,
    pub shown_at: Instant,
}

/// A press on the frame on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoPress {
    pub frame: ShownFrame,
    /// Where the press was, in the frame's own pixels.
    pub point: Point,
    /// How long the frame had been on screen at the press.
    pub age: Duration,
}

/// What a window's finished draws left on screen, for a press on the live video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnScreen {
    shown: Option<ShownFrame>,
}

impl OnScreen {
    /// A draw finished at `at`, with `drawn` the video frame the image held as it began, or none
    /// when it held no video. The frame already on screen, drawn again, keeps the instant it was
    /// first shown; any other starts its own.
    pub fn drawn(&mut self, drawn: Option<FrameKey>, at: Instant) {
        let before = self.shown;
        self.shown = drawn.map(|key| match before {
            Some(shown) if shown.key == key => shown,
            _ => ShownFrame { key, shown_at: at },
        });
    }

    /// The video stopped, ended or gave way to a control capture, or the window is closing or
    /// hidden: no live video frame is on screen until the next draw of one.
    pub fn clear(&mut self) {
        self.shown = None;
    }

    pub fn shown(&self) -> Option<ShownFrame> {
        self.shown
    }

    /// The frame on screen at a press `pressed` at `position` on the image, the press in that
    /// frame's pixels, and the frame's age then. None with no frame on screen, for a press before
    /// it was shown (another frame, or none, was on screen then) and for one off the image.
    pub fn at_press(&self, position: Position, pressed: Instant) -> Option<VideoPress> {
        let frame = self.shown?;
        let since = age(frame.shown_at, pressed)?;
        let point = frame_point(position, frame.key.size)?;
        Some(VideoPress { frame, point, age: since })
    }
}

/// How long a frame shown at `shown_at` had been on screen at `pressed`; none for a press before it.
pub fn age(shown_at: Instant, pressed: Instant) -> Option<Duration> {
    pressed.checked_duration_since(shown_at)
}

/// A press on the image, relative to its top left in logical pixels with the image's own width and
/// height (`Position`, as `DeviceWindow`'s `picture-press` reports it), in the pixels of a frame of
/// `size`. The window letterboxes the frame into the largest rectangle of its aspect that fits its
/// stage, centred (`app.slint`, `DeviceWindow`, `screen`): the margins begin at that rectangle's
/// edges, and a rectangle of another aspect, by more than a logical pixel either way, was laid
/// out for another frame.
pub fn frame_point(position: Position, size: (u32, u32)) -> Option<Point> {
    if !fitted(position.width, position.height, size) {
        return None;
    }
    position.pixel(size)
}

fn fitted(width: f32, height: f32, size: (u32, u32)) -> bool {
    let (w, h) = (f64::from(width), f64::from(height));
    let (fw, fh) = (f64::from(size.0), f64::from(size.1));
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 && fw > 0.0 && fh > 0.0) {
        return false;
    }
    (h - w * fh / fw).abs() <= 1.0 && (w - h * fw / fh).abs() <= 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The image rectangle `DeviceWindow` fits a frame into on a stage, in f32 as Slint lays it
    /// out: `fit` is the smaller scale, the rectangle is centred.
    fn letterbox(stage: (f32, f32), frame: (u32, u32)) -> (f32, f32, f32, f32) {
        let fit = (stage.0 / frame.0 as f32).min(stage.1 / frame.1 as f32);
        let (w, h) = (frame.0 as f32 * fit, frame.1 as f32 * fit);
        ((stage.0 - w) / 2.0, (stage.1 - h) / 2.0, w, h)
    }

    /// A press at a point of the stage, as the image's mouse area reports it.
    fn on_stage(stage: (f32, f32), frame: (u32, u32), x: f32, y: f32) -> Position {
        let (left, top, width, height) = letterbox(stage, frame);
        Position { x: x - left, y: y - top, width, height }
    }

    fn key(frame_seq: u64, geometry_seq: u64, size: (u32, u32)) -> FrameKey {
        FrameKey { frame_seq, geometry_seq, size }
    }

    #[test]
    fn a_landscape_frame_is_letterboxed_above_and_below() {
        let (stage, frame) = ((800.0, 600.0), (1920, 1080));
        assert_eq!(letterbox(stage, frame), (0.0, 75.0, 800.0, 450.0));
        let at = |x, y| frame_point(on_stage(stage, frame, x, y), frame);
        assert_eq!(at(0.0, 75.0), Some(Point { x: 0, y: 0 }));
        assert_eq!(at(400.0, 300.0), Some(Point { x: 960, y: 540 }));
        assert_eq!(at(799.5, 524.5), Some(Point { x: 1918, y: 1078 }));
        // The margins: the bands above and below the image, and its own far edges.
        for (x, y) in [(400.0, 74.5), (400.0, 0.0), (400.0, 525.0), (400.0, 599.0), (800.0, 300.0)] {
            assert_eq!(at(x, y), None, "({x}, {y})");
        }
    }

    #[test]
    fn a_portrait_frame_is_letterboxed_left_and_right() {
        let (stage, frame) = ((800.0, 600.0), (1080, 1920));
        assert_eq!(letterbox(stage, frame), (231.25, 0.0, 337.5, 600.0));
        let at = |x, y| frame_point(on_stage(stage, frame, x, y), frame);
        assert_eq!(at(231.25, 0.0), Some(Point { x: 0, y: 0 }));
        assert_eq!(at(400.0, 300.0), Some(Point { x: 540, y: 960 }));
        for (x, y) in [(231.0, 300.0), (10.0, 300.0), (568.75, 300.0), (790.0, 300.0), (400.0, 600.0)] {
            assert_eq!(at(x, y), None, "({x}, {y})");
        }
    }

    #[test]
    fn pixel_edges_round_down_and_the_far_edge_is_off_the_image() {
        // Two frame pixels to a logical pixel: 0.5 begins pixel 1, the float just below it is 0.
        let frame = (1920, 1080);
        let rect = |x: f32, y: f32| Position { x, y, width: 960.0, height: 540.0 };
        let below = |v: f32| f32::from_bits(v.to_bits() - 1);
        assert_eq!(frame_point(rect(0.5, 0.5), frame), Some(Point { x: 1, y: 1 }));
        assert_eq!(frame_point(rect(below(0.5), below(0.5)), frame), Some(Point { x: 0, y: 0 }));
        assert_eq!(frame_point(rect(below(960.0), below(540.0)), frame), Some(Point { x: 1919, y: 1079 }));
        assert_eq!(frame_point(rect(960.0, 0.0), frame), None);
        assert_eq!(frame_point(rect(0.0, 540.0), frame), None);
        assert_eq!(frame_point(rect(-0.0001, 0.0), frame), None);
        // A scale with no exact float: f32 layout of a 1080 x 2340 frame on a 1000 x 700 stage.
        let (stage, frame) = ((1000.0, 700.0), (1080, 2340));
        let (left, top, width, height) = letterbox(stage, frame);
        let last = on_stage(stage, frame, left + below(width), top + below(height));
        assert_eq!(frame_point(last, frame), Some(Point { x: 1079, y: 2339 }));
        assert_eq!(frame_point(Position { x: 0.0, y: 0.0, width, height }, frame), Some(Point { x: 0, y: 0 }));
    }

    #[test]
    fn a_rectangle_laid_out_for_another_aspect_is_not_this_frame() {
        let middle = |width: f32, height: f32| Position { x: width / 2.0, y: height / 2.0, width, height };
        // A rotation between the layout and the draw, and 16:10 drawn where 16:9 was laid out.
        assert_eq!(frame_point(middle(800.0, 450.0), (1080, 1920)), None);
        assert_eq!(frame_point(middle(800.0, 450.0), (1280, 800)), None);
        // Within a logical pixel of the frame's aspect it is this frame's rectangle.
        assert_eq!(frame_point(middle(800.9, 450.0), (1920, 1080)), Some(Point { x: 960, y: 540 }));
        assert_eq!(frame_point(middle(801.2, 450.0), (1920, 1080)), None);
        assert_eq!(frame_point(middle(800.0, 450.9), (1920, 1080)), None);
        for (width, height, size) in [(0.0, 0.0, (1920, 1080)), (f32::NAN, 450.0, (1920, 1080)),
            (800.0, f32::INFINITY, (1920, 1080)), (800.0, 450.0, (0, 1080)), (800.0, 450.0, (1920, 0))]
        {
            let position = Position { x: 1.0, y: 1.0, width, height };
            assert_eq!(frame_point(position, size), None, "{width} x {height} for {size:?}");
        }
    }

    #[test]
    fn only_a_finished_draw_puts_a_frame_on_screen_until_it_is_cleared() {
        let t0 = Instant::now();
        let later = |ms| t0 + Duration::from_millis(ms);
        let (a, b) = (key(7, 1, (1920, 1080)), key(8, 1, (1920, 1080)));
        let mut screen = OnScreen::default();
        // A frame read or set on the image, with no draw finished, is not on screen.
        assert_eq!(screen.shown(), None);
        screen.drawn(Some(a), t0);
        assert_eq!(screen.shown(), Some(ShownFrame { key: a, shown_at: t0 }));
        // Drawn again (a status line changed) it keeps the instant it was first shown.
        screen.drawn(Some(a), later(30));
        assert_eq!(screen.shown(), Some(ShownFrame { key: a, shown_at: t0 }));
        // A newer frame, a new geometry, or another size is another frame, shown from its own draw.
        screen.drawn(Some(b), later(40));
        assert_eq!(screen.shown(), Some(ShownFrame { key: b, shown_at: later(40) }));
        let rotated = key(8, 2, (1080, 1920));
        screen.drawn(Some(rotated), later(50));
        assert_eq!(screen.shown(), Some(ShownFrame { key: rotated, shown_at: later(50) }));
        // A draw with no video on the image leaves none on screen.
        screen.drawn(None, later(60));
        assert_eq!(screen.shown(), None);
        // Cleared, the same frame drawn again is shown again from that draw.
        screen.drawn(Some(b), later(70));
        screen.clear();
        assert_eq!(screen.shown(), None);
        assert_eq!(screen.at_press(Position { x: 1.0, y: 1.0, width: 960.0, height: 540.0 }, later(80)), None);
        screen.drawn(Some(b), later(90));
        assert_eq!(screen.shown(), Some(ShownFrame { key: b, shown_at: later(90) }));
    }

    #[test]
    fn a_press_carries_the_frame_on_screen_its_pixel_and_its_age() {
        let t0 = Instant::now();
        let later = |ms| t0 + Duration::from_millis(ms);
        assert_eq!(age(t0, later(40)), Some(Duration::from_millis(40)));
        assert_eq!(age(t0, t0), Some(Duration::ZERO));
        assert_eq!(age(later(1), t0), None);
        let frame = key(12, 3, (1920, 1080));
        let mut screen = OnScreen::default();
        screen.drawn(Some(frame), later(10));
        let press = Position { x: 100.0, y: 50.0, width: 960.0, height: 540.0 };
        assert_eq!(screen.at_press(press, later(45)), Some(VideoPress {
            frame: ShownFrame { key: frame, shown_at: later(10) },
            point: Point { x: 200, y: 100 },
            age: Duration::from_millis(35),
        }));
        // A frame drawn after the press was not on screen at it, and a press in a margin is none.
        assert_eq!(screen.at_press(press, later(5)), None);
        assert_eq!(screen.at_press(Position { y: -1.0, ..press }, later(45)), None);
        assert_eq!(screen.at_press(Position { x: 960.0, ..press }, later(45)), None);
    }
}
