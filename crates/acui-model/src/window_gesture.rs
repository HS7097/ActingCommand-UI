// SPDX-License-Identifier: GPL-3.0-only
//! A window reports coordinates relative to the fitted image, in logical pixels.
//! The Runtime alone maps surface pixels to the device. In particular do not apply
//! the display transform a second time, or accept a point in the margins.

use std::time::Duration;

/// A click needs two mouse edges on the same target. Slint also synthesizes left
/// button edges for touch, including a new down when a second finger leaves.
/// An invalid edge consumes the old press; a bare up can never activate a target.
pub fn mouse_edge<K: Eq, P>(
    pending: &mut Option<(K, P)>,
    finger: i32,
    left: bool,
    down: bool,
    target: Option<K>,
    origin: P,
) -> Option<(K, P)> {
    let previous = pending.take();
    let key = target.filter(|_| finger == 0 && left)?;
    if down {
        if previous.is_none() {
            *pending = Some((key, origin));
        }
        return None;
    }
    previous.filter(|(old, _)| *old == key)
}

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

/// A little pointer jitter while the button stays down is still a press, at its origin. How far
/// it moves to be a swipe, and how long it is held to be a long press, are the settings file's
/// `device_window_swipe_min_px` and `device_window_long_tap_ms` (`crate::tuning`), 4 px and 500 ms
/// unless it says otherwise.
pub fn finish(start: Position, end: Position, image: (u32, u32), elapsed: Duration) -> Option<Gesture> {
    if (start.width, start.height) != (end.width, end.height) || elapsed > Duration::from_secs(60) {
        return None;
    }
    let from = start.pixel(image)?;
    let to = end.pixel(image)?;
    let ms = (elapsed.as_millis() as u64).max(1);
    let tuned = crate::tuning::get();
    if from != to && (start.x - end.x).hypot(start.y - end.y) >= tuned.device_window_swipe_min_px() {
        Some(Gesture::Swipe(from, to, ms))
    } else if ms >= tuned.device_window_long_tap_ms() {
        Some(Gesture::LongTap(from, ms))
    } else {
        Some(Gesture::Tap(from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releasing_either_finger_never_arms_a_mouse_action() {
        // The first contact becomes a left press, the second synthesizes a release,
        // and the remaining finger becomes another left press, even without a pinch.
        for last in [1, 2] {
            let mut pending = None;
            for (id, down) in [(1, true), (2, false), (last, true), (last, false), (0, false)] {
                assert_eq!(mouse_edge(&mut pending, id, true, down, Some(7), ()), None);
            }
        }
        let mut pending = None;
        for (finger, left, target) in [(1, true, Some(7)), (0, false, Some(7)), (0, true, None), (0, true, Some(8))] {
            assert_eq!(mouse_edge(&mut pending, 0, true, true, Some(7), 12), None);
            assert_eq!(mouse_edge(&mut pending, finger, left, false, target, 30), None);
            assert_eq!(mouse_edge(&mut pending, 0, true, false, Some(7), 30), None);
        }
        // A second button down interrupts the press, even if the mouse then comes up.
        assert!(mouse_edge(&mut pending, 0, true, true, Some(7), 12).is_none());
        assert!(mouse_edge(&mut pending, 0, false, true, Some(7), 14).is_none());
        assert!(mouse_edge(&mut pending, 0, true, false, Some(7), 30).is_none());
        assert_eq!(mouse_edge(&mut pending, 0, true, true, Some(7), 12), None);
        assert_eq!(mouse_edge(&mut pending, 0, true, false, Some(7), 30), Some((7, 12)));
        assert_eq!(mouse_edge(&mut pending, 0, true, false, Some(7), 30), None);
    }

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
        for (up, elapsed, expected) in [
            (down, short, Gesture::Tap(from)),
            (down, Duration::from_millis(675), Gesture::LongTap(from, 675)),
            (Position { y: 211.0, ..down }, short, Gesture::Swipe(from, Point { x: 8, y: 422 }, 80)),
        ] {
            let mut held = None;
            let frame = Some((8, 3));
            assert!(mouse_edge(&mut held, 0, true, true, frame, down).is_none());
            let (_, start) = mouse_edge(&mut held, 0, true, false, frame, up).expect("paired mouse edges");
            assert_eq!(finish(start, up, image, elapsed), Some(expected));
            assert!(mouse_edge(&mut held, 0, true, false, frame, up).is_none());
        }
    }
}
