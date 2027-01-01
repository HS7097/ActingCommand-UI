// SPDX-License-Identifier: GPL-3.0-only
//! A window reports coordinates relative to the fitted image, in logical pixels.
//! The Runtime alone maps surface pixels to the device. In particular do not apply
//! the display transform a second time, or accept a point in the margins.

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap(Point),
    LongTap(Point, u64),
    Swipe(Point, Point, u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Position {
    pub fn pixel(self, image: (u32, u32)) -> Option<Point> {
        fn axis(value: f32, span: f32, size: u32) -> Option<u32> {
            if !span.is_finite() || !(0.0..span).contains(&value) || size == 0 {
                return None;
            }
            let i = (f64::from(value) * f64::from(size) / f64::from(span)).floor() as u32;
            (i < size).then_some(i)
        }
        Some(Point { x: axis(self.x, self.width, image.0)?, y: axis(self.y, self.height, image.1)? })
    }
}

/// A little pointer jitter while the button stays down is still a press, at its origin.
pub fn finish(start: Position, end: Position, image: (u32, u32), elapsed: Duration) -> Option<Gesture> {
    if (start.width, start.height) != (end.width, end.height) || elapsed > Duration::from_secs(60) {
        return None;
    }
    let from = start.pixel(image)?;
    let to = end.pixel(image)?;
    let ms = (elapsed.as_millis() as u64).max(1);
    if from != to && (start.x - end.x).hypot(start.y - end.y) >= 4.0 {
        Some(Gesture::Swipe(from, to, ms))
    } else if ms >= 500 {
        Some(Gesture::LongTap(from, ms))
    } else {
        Some(Gesture::Tap(from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_zoom_uses_the_two_fitted_axes_and_half_open_edges() {
        let pos = Position { x: 150.25, y: 70.0, width: 300.5, height: 700.0 };
        let image = (535, 1248);
        assert_eq!(pos.pixel(image), Some(Point { x: 267, y: 124 }));
        for invalid in [
            Position { x: -0.1, ..pos }, Position { x: pos.width, ..pos },
            Position { y: pos.height, ..pos }, Position { width: 0.0, ..pos },
            Position { height: f32::INFINITY, ..pos }, Position { x: f32::NAN, ..pos },
        ] {
            assert_eq!(invalid.pixel(image), None);
            assert_eq!(finish(pos, invalid, image, Duration::from_millis(600)), None);
        }
    }

    #[test]
    fn resize_cancels_and_motion_is_decided_before_rounding() {
        let image = (960, 540);
        let down = Position { x: 4.0, y: 8.0, width: 480.0, height: 270.0 };
        let from = Point { x: 8, y: 16 };
        let short = Duration::from_millis(80);
        assert_eq!(finish(down, Position { width: 481.0, ..down }, image, short), None);
        assert_eq!(finish(down, Position { x: 5.0, ..down }, image, short), Some(Gesture::Tap(from)));
        assert_eq!(finish(down, down, image, Duration::from_millis(675)), Some(Gesture::LongTap(from, 675)));
        assert_eq!(finish(down, Position { y: 211.0, ..down }, image, short),
            Some(Gesture::Swipe(from, Point { x: 8, y: 422 }, 80)));
    }
}
