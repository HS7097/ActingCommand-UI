// SPDX-License-Identifier: GPL-3.0-only
//! The capture a device window acts on while it holds control (Runtime `contracts/live-view.md`,
//! "Window control", revision 48): when a press on it may be sent, when the window asks for the
//! next one by itself, and the arithmetic of the Runtime's deadlines. The owner's word of 01-02:
//! the window has no button to ask for a capture. It keeps one usable while the person is at it.
//!
//! - After `held` it asks once, and after each input's terminal once more, a settle later
//!   (`device_window_after_input_ms`, `crate::tuning`), so that the input's result shows; at once
//!   after an input the Runtime refused, since nothing was done. That capture is asked for whether
//!   or not the person is at the window, and nothing but the control's end cancels it.
//! - While the person is at the window (the pointer over it, the window in front) it renews the
//!   capture on screen as that nears the Runtime's `expires_at_unix_ms`
//!   (`device_window_renew_before_ms`), never sooner than `device_window_renew_gap_ms` after the
//!   last refresh ended, and with one refresh in flight at most. An Android capture takes the phone
//!   0.4 to 1.5 s, and it takes no input meanwhile; the Runtime cannot tell a console's timer from
//!   a person, so nobody at the window is no refresh.
//! - A press names the capture on screen and usable as its button goes down, and is sent only if
//!   that same capture is still on screen and usable as the button comes up: never on a newer one.
//!   A capture on screen for less than `device_window_fresh_guard_ms` at the down takes no press:
//!   the person aimed at the one before it. A press not sent asks for a capture only when none on
//!   screen is usable and none is coming; while the last input's result is not on screen yet it
//!   asks for nothing and says nothing new.
//! - The grant's deadline moves with what a person does, so the window asks the Runtime for it
//!   after each refresh or gesture, once more when the deadline it knows comes, and as soon as the
//!   window's surface shows that the Runtime took the control back, before it says that control
//!   ended.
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
    /// How long a capture is on screen before a press on it is sent.
    pub fresh_guard_ms: u64,
}

impl Pace {
    pub const fn of(tuning: &Tuning) -> Self {
        Self {
            after_input_ms: tuning.device_window_after_input_ms(),
            renew_before_ms: tuning.device_window_renew_before_ms(),
            renew_gap_ms: tuning.device_window_renew_gap_ms(),
            fresh_guard_ms: tuning.device_window_fresh_guard_ms(),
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

/// What a press's button went down on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownOn {
    /// The capture on screen and usable, and on screen long enough to have been seen.
    Capture(Capture),
    /// A usable capture, put on screen less than `fresh_guard_ms` before: the person aimed at
    /// the picture before it.
    TooSoon,
    /// No capture that takes a press.
    Nothing,
}

/// At a button's down at `now_ms`, with `shown` the usable capture on screen and the instant it
/// was put there (none when none is).
pub fn down_on(shown: Option<(Capture, u64)>, now_ms: u64, pace: Pace) -> DownOn {
    match shown {
        Some((capture, _)) if !capture.usable(now_ms, pace) => DownOn::Nothing,
        Some((_, shown_at)) if now_ms < shown_at.saturating_add(pace.fresh_guard_ms) => DownOn::TooSoon,
        Some((capture, _)) => DownOn::Capture(capture),
        None => DownOn::Nothing,
    }
}

/// What else stands as a press's button comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The usable capture on screen now; none when none is.
    pub shown: Option<Capture>,
    /// An input was sent, and no capture since it is on screen yet.
    pub awaiting_result: bool,
    /// A capture is coming without asking: a refresh or an input under way, a capture being
    /// drawn, or the capture after an input due.
    pub coming: bool,
}

/// What becomes of a press as its button comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Send it, naming this capture: the one on screen and usable at the press, still on screen
    /// and usable.
    Send(Capture),
    /// The last input's result is not on screen yet: send nothing, ask for nothing, and leave
    /// what the window says of that input.
    Wait,
    /// The capture had only just come on screen at the down: send nothing, ask for nothing, and
    /// say to look first.
    TooSoon,
    /// Send nothing, and ask for the press again; ask for a capture too when `fetch`: none on
    /// screen is usable and none is coming. A usable capture on screen is kept.
    Again { fetch: bool },
}

/// A press whose button went down on `down` and comes up at `now_ms`.
pub fn press_outcome(down: DownOn, now: Standing, now_ms: u64, pace: Pace) -> Outcome {
    let usable = now.shown.filter(|capture| capture.usable(now_ms, pace));
    match down {
        DownOn::Capture(pressed) if usable == Some(pressed) => Outcome::Send(pressed),
        _ if now.awaiting_result => Outcome::Wait,
        DownOn::TooSoon => Outcome::TooSoon,
        _ => Outcome::Again { fetch: usable.is_none() && !now.coming },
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

/// What the window knows as it decides whether to ask for a capture now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub now_ms: u64,
    /// The pointer is over the window, and the window is in front.
    pub attended: bool,
    /// A refresh or an input is under way, or a capture that arrived is being drawn.
    pub under_way: bool,
    /// When the capture after the last input is due; none when none is owed.
    pub follow_at_ms: Option<u64>,
    /// The Runtime could not prove that this device's captures and touches pair: no capture is
    /// asked for any more, and the person can only hand back.
    pub unpaired: bool,
    /// The capture on screen, drawn; none while none is.
    pub shown: Option<Capture>,
    pub last_end_ms: Option<u64>,
}

/// Whether to ask for a capture now: the one owed after an input once it is due, whoever is at
/// the window; otherwise a renewal, only for a person at the window and once due. Never with one
/// under way, nor for a pairing the Runtime could not prove.
pub fn renew_now(moment: Moment, pace: Pace) -> bool {
    if moment.under_way || moment.unpaired {
        return false;
    }
    match moment.follow_at_ms {
        Some(at) => moment.now_ms >= at,
        None => moment.attended && moment.now_ms >= renew_at(moment.shown, moment.last_end_ms, pace),
    }
}

/// Whether a refresh the Runtime refused as unsupported ends the window's input: the pairing of
/// capture and touch it could not prove is the device's configuration, which no retry changes.
pub fn refusal_unpairs(code: &str) -> bool {
    code == "live_view_control_unsupported"
}

/// What the picture says under control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// A capture that takes a press.
    Usable,
    /// None usable, one coming.
    Coming,
    /// None usable and none coming: the person at the window, or a click, asks for one.
    OutOfDate,
    /// No capture is asked for any more: hand back.
    Unpaired,
}

pub fn shows(usable: bool, coming: bool, unpaired: bool) -> Shows {
    if unpaired {
        Shows::Unpaired
    } else if usable {
        Shows::Usable
    } else if coming {
        Shows::Coming
    } else {
        Shows::OutOfDate
    }
}

/// Whether to ask the Runtime how long a held grant lasts: after a refresh or a gesture (`acted`),
/// which may have renewed it, and once the deadline last answered (`deadline_ms`) has come.
pub fn ask_grant(now_ms: u64, deadline_ms: u64, acted: bool) -> bool {
    acted || now_ms >= deadline_ms
}

/// Whether control ended, the Runtime just asked and its answer's deadline `deadline_ms`: that
/// deadline has come all the same.
pub fn grant_ended(now_ms: u64, deadline_ms: u64) -> bool {
    now_ms >= deadline_ms
}

/// Whether the window's surface, read while the window holds control, says that the Runtime took
/// the control back by itself (its sweep of a lease run out, a lease lost or preempted, a device
/// group no longer available): while held the surface follows work and carries no video, and the
/// Runtime resumes the window's video as it detaches the control.
pub fn taken_back(following_work: bool, video_frame: bool) -> bool {
    !following_work || video_frame
}

/// Whole seconds from `now_ms` to `until_ms`, rounded up, as the window counts a deadline down.
pub fn seconds_left(until_ms: u64, now_ms: u64) -> u64 {
    until_ms.saturating_sub(now_ms).div_ceil(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: Pace = Pace { after_input_ms: 500, renew_before_ms: 500, renew_gap_ms: 1000, fresh_guard_ms: 150 };

    fn capture(frame_seq: u64, expires_at_unix_ms: u64) -> Capture {
        Capture { frame_seq, geometry_seq: 3, size: (1280, 720), expires_at_unix_ms }
    }

    fn moment(now_ms: u64, shown: Option<Capture>, last_end_ms: Option<u64>) -> Moment {
        Moment {
            now_ms, attended: true, under_way: false, follow_at_ms: None, unpaired: false, shown, last_end_ms,
        }
    }

    fn standing(shown: Option<Capture>) -> Standing {
        Standing { shown, awaiting_result: false, coming: false }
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
        let down = DownOn::Capture(shot);
        assert_eq!(press_outcome(down, standing(Some(shot)), 9_000, PACE), Outcome::Send(shot));
        // Never moved to a newer capture, even one that is usable; that one is kept.
        let newer = capture(9, 20_000);
        assert_eq!(press_outcome(down, standing(Some(newer)), 9_000, PACE), Outcome::Again { fetch: false });
        // Another geometry of the same frame number is another capture.
        let turned = Capture { geometry_seq: 4, ..shot };
        assert_eq!(press_outcome(down, standing(Some(turned)), 9_000, PACE), Outcome::Again { fetch: false });
        // The button came up after the margin: nothing sent, and a capture is asked for.
        assert_eq!(press_outcome(down, standing(Some(shot)), 9_500, PACE), Outcome::Again { fetch: true });
        assert_eq!(press_outcome(down, standing(None), 9_000, PACE), Outcome::Again { fetch: true });
        assert_eq!(press_outcome(DownOn::Nothing, standing(None), 0, PACE), Outcome::Again { fetch: true });
    }

    #[test]
    fn a_press_down_in_a_capture_fetch_and_up_on_the_new_one_keeps_it() {
        // Down while the next capture was coming; up once it is drawn and usable: nothing sent,
        // and that capture is not thrown away for another.
        let arrived = capture(9, 20_000);
        assert_eq!(press_outcome(DownOn::Nothing, standing(Some(arrived)), 17_000, PACE), Outcome::Again { fetch: false });
        // Still coming at the up: nothing more is asked either.
        let coming = Standing { shown: None, awaiting_result: false, coming: true };
        assert_eq!(press_outcome(DownOn::Nothing, coming, 17_000, PACE), Outcome::Again { fetch: false });
    }

    #[test]
    fn a_press_before_the_last_inputs_result_shows_is_dropped_without_a_word() {
        // A double click: the first was sent; the second comes up while its result is awaited.
        let waiting = Standing { shown: None, awaiting_result: true, coming: true };
        assert_eq!(press_outcome(DownOn::Nothing, waiting, 9_000, PACE), Outcome::Wait);
        let due = Standing { coming: false, ..waiting };
        assert_eq!(press_outcome(DownOn::Nothing, due, 9_000, PACE), Outcome::Wait);
        assert_eq!(press_outcome(DownOn::TooSoon, waiting, 9_000, PACE), Outcome::Wait);
    }

    #[test]
    fn a_press_on_a_capture_just_put_on_screen_is_not_sent_and_asks_for_nothing() {
        let shot = capture(8, 10_000);
        assert_eq!(down_on(Some((shot, 7_000)), 7_149, PACE), DownOn::TooSoon);
        assert_eq!(down_on(Some((shot, 7_000)), 7_150, PACE), DownOn::Capture(shot));
        assert_eq!(down_on(Some((shot, 7_000)), 9_500, PACE), DownOn::Nothing);
        assert_eq!(down_on(None, 7_500, PACE), DownOn::Nothing);
        assert_eq!(press_outcome(DownOn::TooSoon, standing(Some(shot)), 7_200, PACE), Outcome::TooSoon);
        let off = Pace { fresh_guard_ms: 0, ..PACE };
        assert_eq!(down_on(Some((shot, 7_000)), 7_000, off), DownOn::Capture(shot));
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
        assert!(!renew_now(Moment { under_way: true, ..due }, PACE));
        assert!(!renew_now(Moment { shown: None, under_way: true, ..due }, PACE));
    }

    #[test]
    fn the_capture_after_an_input_comes_when_due_whoever_is_at_the_window() {
        let after = Moment { attended: false, follow_at_ms: Some(12_500), ..moment(12_499, None, Some(5_000)) };
        assert!(!renew_now(after, PACE));
        assert!(renew_now(Moment { now_ms: 12_500, ..after }, PACE));
        // Owed and not yet due, no renewal comes before it, even with the person there.
        assert!(!renew_now(Moment { attended: true, ..after }, PACE));
        // One under way first.
        assert!(!renew_now(Moment { now_ms: 12_500, under_way: true, ..after }, PACE));
    }

    #[test]
    fn a_pairing_the_runtime_could_not_prove_asks_for_no_capture_and_says_so() {
        assert!(refusal_unpairs("live_view_control_unsupported"));
        for code in ["live_view_control_frame_stale", "live_view_control_busy", "live_view_control_point_outside"] {
            assert!(!refusal_unpairs(code), "{code}");
        }
        let unpaired = Moment { unpaired: true, ..moment(20_000, None, None) };
        assert!(!renew_now(unpaired, PACE));
        assert!(!renew_now(Moment { follow_at_ms: Some(0), ..unpaired }, PACE));
        assert_eq!(shows(false, false, true), Shows::Unpaired);
        assert_eq!(shows(true, true, true), Shows::Unpaired);
    }

    #[test]
    fn the_picture_says_coming_only_while_one_is() {
        assert_eq!(shows(true, false, false), Shows::Usable);
        assert_eq!(shows(true, true, false), Shows::Usable);
        assert_eq!(shows(false, true, false), Shows::Coming);
        assert_eq!(shows(false, false, false), Shows::OutOfDate);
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
    fn video_or_any_state_but_following_work_under_control_is_the_runtime_taking_it_back() {
        assert!(!taken_back(true, false));
        assert!(taken_back(false, false));
        assert!(taken_back(true, true));
        assert!(taken_back(false, true));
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
