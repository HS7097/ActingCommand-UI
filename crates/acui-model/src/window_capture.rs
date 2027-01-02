// SPDX-License-Identifier: GPL-3.0-only
//! The capture a device window acts on while it holds control (Runtime `contracts/live-view.md`,
//! "Window control", revision 48): when a press on it may be sent, when the window asks for the
//! next one by itself, and the arithmetic of the Runtime's deadlines. The owner's word of 01-02:
//! the window has no button to ask for a capture. It keeps one usable while the person is at it.
//!
//! - After `held` it asks once, and after each input's terminal once more, a settle later
//!   (`device_window_after_input_ms`, `crate::tuning`), so that the input's result shows.
//! - While the person is at the window (the pointer over it, the window in front) it renews the
//!   capture on screen as that nears the Runtime's `expires_at_unix_ms`
//!   (`device_window_renew_before_ms`), never sooner than `device_window_renew_gap_ms` after the
//!   last refresh ended, and with one refresh in flight at most. An Android capture takes the phone
//!   0.4 to 1.5 s, and it takes no input meanwhile; the Runtime cannot tell a console's timer from
//!   a person, so nobody at the window is no refresh.
//! - A press names the capture on screen and usable as its button goes down, and is sent only if
//!   that same capture is still on screen and usable as the button comes up: never on a newer one.
//!   Otherwise nothing is sent, and the window asks for a capture at once and for the press again.
//! - The grant's deadline moves with what a person does, so the window asks the Runtime for it
//!   after each refresh or gesture, and once more when the deadline it knows comes, before it says
//!   that control ended.
//!
//! No clock and no toolkit: every time is given, in unix milliseconds, as the Runtime's are.

use crate::tuning::Tuning;

/// One capture a refresh answered: its identity on the surface, and when the Runtime takes no
/// press on it any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    pub frame_seq: u64,
    pub geometry_seq: u64,
    /// Its own width and height, in surface pixels.
    pub size: (u32, u32),
    pub expires_at_unix_ms: u64,
}

/// The settings file's numbers the captures follow (`crate::tuning`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// After an input's terminal, how long until the capture that shows its result is asked for.
    pub after_input_ms: u64,
    /// How long before a capture runs out a press on it is no longer sent, and the window renews it
    /// while the person is at it.
    pub renew_before_ms: u64,
    /// The least time from the end of one refresh (its capture arrived, or it was refused) to a
    /// renewal.
    pub renew_gap_ms: u64,
}

impl Pace {
    pub const fn of(tuning: &Tuning) -> Self {
        Self {
            after_input_ms: tuning.device_window_after_input_ms(),
            renew_before_ms: tuning.device_window_renew_before_ms(),
            renew_gap_ms: tuning.device_window_renew_gap_ms(),
        }
    }
}

impl Capture {
    /// The instant from which a press on it is no longer sent: `renew_before_ms` before it runs
    /// out, so that a press sent reaches the Runtime while the capture is still good.
    pub const fn usable_until(self, pace: Pace) -> u64 {
        self.expires_at_unix_ms.saturating_sub(pace.renew_before_ms)
    }

    pub const fn usable(self, now_ms: u64, pace: Pace) -> bool {
        now_ms < self.usable_until(pace)
    }
}

/// What becomes of a press as its button comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Send it, naming this capture: the one on screen and usable at the press, still on screen
    /// and usable.
    Send(Capture),
    /// Send nothing: no capture was usable as the button went down, or that one is no longer
    /// usable, or another has replaced it on screen. Ask for a capture at once, when none is under
    /// way, and for the press again.
    Again,
}

/// A press whose button went down on `down` (the capture on screen and usable then, none when
/// none was) and comes up at `now_ms`, with `shown` the capture on screen now.
pub fn press_outcome(down: Option<Capture>, shown: Option<Capture>, now_ms: u64, pace: Pace) -> Outcome {
    match (down, shown) {
        (Some(pressed), Some(current)) if pressed == current && pressed.usable(now_ms, pace) => {
            Outcome::Send(pressed)
        }
        _ => Outcome::Again,
    }
}

/// When, the person at the window, it asks for the next capture: as the capture on screen stops
/// taking presses (at once with none on screen), and never sooner than `renew_gap_ms` after the
/// last refresh ended (`last_end_ms`; none before the first).
pub fn renew_at(shown: Option<Capture>, last_end_ms: Option<u64>, pace: Pace) -> u64 {
    let due = shown.map_or(0, |capture| capture.usable_until(pace));
    let rested = last_end_ms.map_or(0, |end| end.saturating_add(pace.renew_gap_ms));
    due.max(rested)
}

/// What the window knows as it decides whether to renew now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub now_ms: u64,
    /// The pointer is over the window, and the window is in front.
    pub attended: bool,
    /// An instruction is under way, a capture that arrived is being drawn, or a refresh is already
    /// set to follow an input.
    pub coming: bool,
    /// The capture on screen, drawn; none while none is.
    pub shown: Option<Capture>,
    pub last_end_ms: Option<u64>,
}

/// Whether to renew now: only for a person at the window, with nothing under way, once due.
pub fn renew_now(moment: Moment, pace: Pace) -> bool {
    moment.attended && !moment.coming && moment.now_ms >= renew_at(moment.shown, moment.last_end_ms, pace)
}

/// Whether to ask the Runtime how long a held grant lasts, its deadline as last answered being
/// `deadline_ms`: after a refresh or a gesture (`acted`), which may have renewed it, and once that
/// deadline has come.
pub fn ask_grant(now_ms: u64, deadline_ms: u64, acted: bool) -> bool {
    acted || now_ms >= deadline_ms
}

/// Whether control ended, the Runtime just asked and its answer's deadline `deadline_ms`: that
/// deadline has come all the same.
pub fn grant_ended(now_ms: u64, deadline_ms: u64) -> bool {
    now_ms >= deadline_ms
}

/// Whole seconds from `now_ms` to `until_ms`, rounded up, as the window counts a deadline down.
pub fn seconds_left(until_ms: u64, now_ms: u64) -> u64 {
    until_ms.saturating_sub(now_ms).div_ceil(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: Pace = Pace { after_input_ms: 500, renew_before_ms: 500, renew_gap_ms: 1000 };

    fn capture(frame_seq: u64, expires_at_unix_ms: u64) -> Capture {
        Capture { frame_seq, geometry_seq: 3, size: (1280, 720), expires_at_unix_ms }
    }

    fn moment(now_ms: u64, shown: Option<Capture>, last_end_ms: Option<u64>) -> Moment {
        Moment { now_ms, attended: true, coming: false, shown, last_end_ms }
    }

    #[test]
    fn the_pace_is_the_settings_files_and_its_defaults_are_the_documented_ones() {
        assert_eq!(Pace::of(&crate::tuning::DEFAULT), PACE);
    }

    #[test]
    fn a_capture_takes_presses_until_the_margin_before_it_runs_out() {
        let shot = capture(8, 10_000);
        assert_eq!(shot.usable_until(PACE), 9_500);
        assert!(shot.usable(9_499, PACE));
        assert!(!shot.usable(9_500, PACE));
        assert!(!shot.usable(10_000, PACE));
        // A margin longer than the capture's whole deadline leaves it usable never.
        let early = capture(8, 300);
        assert_eq!(early.usable_until(PACE), 0);
        assert!(!early.usable(0, PACE));
        let none = Pace { renew_before_ms: 0, ..PACE };
        assert!(shot.usable(9_999, none) && !shot.usable(10_000, none));
    }

    #[test]
    fn a_press_is_sent_only_on_the_capture_it_was_pressed_on_while_that_is_usable() {
        let shot = capture(8, 10_000);
        assert_eq!(press_outcome(Some(shot), Some(shot), 9_000, PACE), Outcome::Send(shot));
        // Never moved to a newer capture, even one that is usable.
        let newer = capture(9, 20_000);
        assert_eq!(press_outcome(Some(shot), Some(newer), 9_000, PACE), Outcome::Again);
        // Another geometry of the same frame number is another capture.
        let turned = Capture { geometry_seq: 4, ..shot };
        assert_eq!(press_outcome(Some(shot), Some(turned), 9_000, PACE), Outcome::Again);
        // The button came up after the margin: nothing sent, though the same capture shows.
        assert_eq!(press_outcome(Some(shot), Some(shot), 9_500, PACE), Outcome::Again);
        // Down on a picture that took no press; nothing on screen at the up.
        assert_eq!(press_outcome(None, Some(newer), 9_000, PACE), Outcome::Again);
        assert_eq!(press_outcome(Some(shot), None, 9_000, PACE), Outcome::Again);
        assert_eq!(press_outcome(None, None, 0, PACE), Outcome::Again);
    }

    #[test]
    fn a_renewal_comes_as_the_capture_stops_taking_presses_and_never_within_the_gap() {
        let shot = capture(8, 10_000);
        // Arrived at 7 000: due at 9 500, the gap long past by then.
        assert_eq!(renew_at(Some(shot), Some(7_000), PACE), 9_500);
        // Arrived late, at 9 000: the phone rests the gap first.
        assert_eq!(renew_at(Some(shot), Some(9_000), PACE), 10_000);
        // Nothing on screen: at once, after the gap; before any refresh, at once.
        assert_eq!(renew_at(None, Some(4_000), PACE), 5_000);
        assert_eq!(renew_at(None, None, PACE), 0);
        assert_eq!(renew_at(None, Some(u64::MAX), PACE), u64::MAX);
        assert!(!renew_now(moment(9_499, Some(shot), Some(7_000)), PACE));
        assert!(renew_now(moment(9_500, Some(shot), Some(7_000)), PACE));
        assert!(!renew_now(moment(9_999, Some(shot), Some(9_000)), PACE));
        assert!(renew_now(moment(10_000, Some(shot), Some(9_000)), PACE));
    }

    #[test]
    fn nobody_at_the_window_or_a_refresh_under_way_is_no_renewal() {
        let shot = capture(8, 10_000);
        let due = moment(20_000, Some(shot), Some(7_000));
        assert!(renew_now(due, PACE));
        assert!(!renew_now(Moment { attended: false, ..due }, PACE));
        assert!(!renew_now(Moment { coming: true, ..due }, PACE));
        assert!(!renew_now(Moment { shown: None, coming: true, ..due }, PACE));
    }

    #[test]
    fn the_grant_is_asked_after_an_act_and_at_its_deadline_and_ends_only_when_asked() {
        assert!(!ask_grant(119_999, 120_000, false));
        assert!(ask_grant(119_999, 120_000, true));
        assert!(ask_grant(120_000, 120_000, false));
        assert!(!grant_ended(119_999, 120_000));
        assert!(grant_ended(120_000, 120_000));
    }

    #[test]
    fn the_seconds_left_round_up_and_never_go_below_nought() {
        assert_eq!(seconds_left(120_000, 0), 120);
        assert_eq!(seconds_left(120_000, 1), 120);
        assert_eq!(seconds_left(120_000, 119_001), 1);
        assert_eq!(seconds_left(120_000, 120_000), 0);
        assert_eq!(seconds_left(120_000, 130_000), 0);
    }
}
