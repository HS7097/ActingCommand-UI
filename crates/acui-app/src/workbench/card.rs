// SPDX-License-Identifier: GPL-3.0-only
//! What one account's card says, as a pure function of what the reads left: no
//! words and no Slint here, `paint` makes both of a view.
//!
//! The first case that applies is the card's main line. A fence is never lost: when
//! it is not the main line, it is in the small print. A card never says nothing:
//! the last cases cover every account the reads name.
//!
//! `fault` and `held` are not colours of a card yet: nothing the reads carry says a
//! self-check failed or an emulator closed unexpectedly, and a player's hold is
//! UI-3d's. So a card is green, amber or grey.
//!
//! Whether a card is the one picked, whose picture the right column shows, is no read's:
//! the caller says (`picture`); nor is the card's own button, of its account's pause, which the
//! presses leave as well (`actions::account_view`).

use std::collections::BTreeMap;

use acui_source::workbench::takeover::Takeover;
use acui_source::workbench::{
    ActivityFact, ActivityKind, FenceFact, InstanceExplain, InstanceLive, Obstacle,
    CONSOLE_PAUSE_ACCOUNT,
};
use acui_source::{PauseFact, PauseStage};

use super::actions::{AccountEntry, AccountSaid, AccountView, AccountWrite};
use super::model::Link;
use crate::ledger::resume::{lifter, Lifter, ResumeElsewhere};

pub struct CardView {
    pub alias: String,
    pub takeover: Option<Takeover>,
    /// Absent when the host runs without policy inputs, and for an account no
    /// Runtime answers about.
    pub game: Option<String>,
    /// #524 509k: the server the configuration binds it to, as its `InstanceFactSnapshot`
    /// names it; none while that is not read, and for one bound to none.
    pub server: Option<String>,
    pub band: Band,
    pub main: Line,
    pub notes: Vec<Line>,
    /// Its picture is the one the right column shows.
    pub selected: bool,
    /// Its own button, and what its last press came to.
    pub account: AccountView,
}

/// The colour of a card's band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Ok,
    Attention,
    Offline,
}

/// Why no `Status` answers now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Down {
    NotYet,
    NotRunning,
    NoAnswer,
    Trouble,
    /// Root mode: the Runtime up is not the installation folder's, and nothing of it is read.
    NotThisRoot,
    NoThread,
}

impl Down {
    /// `None` while the Runtime answers.
    pub fn of(link: &Link) -> Option<Self> {
        match link {
            Link::Online { .. } => None,
            Link::Unknown => Some(Self::NotYet),
            Link::Absent(_) => Some(Self::NotRunning),
            Link::NoAnswer(_) => Some(Self::NoAnswer),
            Link::Trouble(_) => Some(Self::Trouble),
            Link::NotThisRoot => Some(Self::NotThisRoot),
            Link::ThreadFailed => Some(Self::NoThread),
        }
    }
}

/// What the schedule explanation reads leave for the cards now.
#[derive(Clone, Copy)]
pub enum Schedule<'a> {
    /// The read failed, no thread reads it, or it was not read again for too long.
    Unreadable,
    /// None read of this Runtime yet, or it evaluated nothing since it started.
    NotEvaluated,
    /// The rows of its latest evaluation, by instance alias.
    Evaluated(&'a BTreeMap<String, InstanceExplain>),
}

impl<'a> Schedule<'a> {
    fn row(self, alias: &str) -> Option<&'a InstanceExplain> {
        match self {
            Self::Evaluated(rows) => rows.get(alias),
            Self::Unreadable | Self::NotEvaluated => None,
        }
    }
}

/// Which sentence a not-running row's reason code gets, the card's and the daily task list's
/// alike (UI-3f1): one class, one sentence. Several codes share one; the code itself is never
/// shown. Two values of a reason choose too: a `benefit_unknown`'s `benefit_gap`, and a
/// `pool_line_held`'s `pool_line_hold`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasonClass {
    /// A pause or a fence. `Status` says those: a card that gets as far as this
    /// row has neither, so the explanation is older than the `Status` read. The task
    /// list says the pause above its rows.
    ControlGate,
    Held,
    Unavailable,
    DeviceBusy,
    Quiet,
    QuietSoon,
    UpdateWait,
    PackProblem,
    Closed,
    Paced,
    Queue,
    /// Another task of the account is selected this round.
    OtherFirst,
    /// The step before it in its chain is still out.
    ChainWait,
    RemedyWait,
    NeedsChoice,
    Suspended,
    /// Its benefit is unknown, and the reason names no gap this console has words for.
    BenefitUnknown,
    /// The pack declares no effect of the task; one of its entries is pending; a pool it
    /// touches has no value; how much of a pool there is now is not known, or of a capped
    /// pool, its capacity or a line.
    NoEffects,
    EntryPending,
    Unvalued,
    ReadingUnknown,
    BenefitNonpositive,
    NoProgress,
    NoTask,
    NotMet,
    NotTime,
    Cooling,
    RetryLater,
    Missed,
    /// The time a fact holds was served already.
    Served,
    /// Its feedback stop holds.
    Enough,
    FactsMissing,
    Refreshing,
    RefreshUnclear,
    RefreshStuck,
    /// A fact is missing, and no task reads it.
    RefreshUnbound,
    Locked,
    OutOfHours,
    NotCapable,
    TurnedOff,
    NoProfile,
    HostShort,
    NextRound,
    GateUnmet,
    Reserve,
    /// The pools' lines: a run would cross a hard line; at a pool's cap, a better candidate
    /// goes first; the lines are wrong, or so high that nothing spends the pool.
    HardLine,
    BetterFirst,
    LinesInvalid,
    LinesUnspendable,
    DependencyWait,
    WithinTolerance,
    Budget,
    /// Runtime 0.12.77 on (#490 ENTRY-A, #486 ASLEEP-1; runtime-host `codes.rs` 291-299,
    /// 314-332 and policy `codes.rs` 369 at 3285143f): a run on the instance failed at its entry
    /// and the instance waits for its recovery; this task failed at its entry and waits before it
    /// is tried again; this task kept failing at its entry while others got in, and is set aside
    /// until its activity window ends, which a person is told of; the instance is asleep, put to
    /// sleep by its idle action (Runtime 8923a701 `contracts/scheduling/README.md` 3200-3209), and
    /// is being woken for this task, so the words name the instance, not its emulator.
    EntryBlocked,
    EntryRetryWait,
    EntrySetAside,
    Waking,
    /// Runtime 0.12.81 on (#500 SV-2; runtime-host `codes.rs` 3663 and 3671 at 8923a701): this
    /// task's rule carries another value of a variable than the one set on the goal page, so it is
    /// held back; the package no longer takes the value its rule carries, so it is held back too,
    /// which a person is to mend.
    OtherValueSet,
    RuleValueRefused,
    /// Runtime 0.12.89 on (#455 TK-1; runtime-host `codes.rs` 3700 at 1f86956d): the package
    /// declares a variable only a rule gives, and this task's rule carries no value for it, so it
    /// is held back until the resource side mends the rule or the package.
    RuleValueMissing,
    /// Runtime 0.12.13 on (IDLE-1P; runtime-host `codes.rs` 3445 at 1f86956d, the code's
    /// description in `contracts/outcome-codes/runtime-host.json`): the instance's idle action
    /// closed it, so its fact refresh reading waits for its next wake unless a task that needs
    /// the reading is due.
    IdleClosed,
    /// Runtime 0.12.100 on (#503 PACE; `contracts/scheduling-blackout.md`, "Order of the
    /// deferrals", position 4b at aa6765dd): this task failed several times in a row on the
    /// instance and waits before it is tried again. From 0.12.112 on (#503 LADDER-HOLD,
    /// `contracts/policy-suspension.md` 842-866 at ec9ccfc3) one failure that met the recovery
    /// ladder, the first in a row too, makes it wait the same way, under the same code, until the
    /// instance's cool-down window and its kept recovery are over; so its words say it failed, not
    /// how often. A plain wait, not one for a person. It kept failing through its longest waits
    /// while other runs succeeded and is set aside until its activity window ends, which a person
    /// is told of.
    FailureWaiting,
    FailureSetAside,
    /// Runtime 0.12.101 on (#503 WAKE): the instance is asleep and a pool this task uses reads
    /// below its trigger line, so it is not woken for the task until the pool reaches the line.
    AsleepBelowLine,
    /// Runtime 0.12.107 on (#503 PLACE-R; policy `codes.rs` 459 at 5afab469): a remedy value
    /// stored for this task's capability names an option its package no longer declares, so the
    /// task is not dispatched by its own rule until the value is chosen again, cleared or the option
    /// declared again; a person is to mend it, with the Lab.
    RemedyValueInvalid,
    /// Runtime 0.12.116 on (#479 PERSON; `contracts/scheduling-blackout.md` 282-298 at e73bb1ac,
    /// `person_required_pending` in `contracts/outcome-codes/runtime-host.json`): a run of the
    /// instance met a page only a person can handle, and every task of the instance waits, with no
    /// wake of its own, until a person deals with the page and resumes the instance saying so
    /// (`person_dealt_with`; the Lab's `resume <instance> --dealt-with`). Nothing ends it by time,
    /// and the instance need not be paused, so the words say what to do.
    PersonRequired,
    /// Runtime 0.12.56 on (#437 MAPP-1; `device_group_waiting` in
    /// `contracts/outcome-codes/policy.json` at e73bb1ac): another member of the instance's device
    /// group has the device (it won it this round, holds it, is held by a person or fenced, or, from
    /// 0.12.116 on, waits for a person), so this member waits for it; a plain wait.
    DeviceGroupWait,
    /// Runtime 0.12.153 on (MAINT-HOLD, `maintenance_pending`, #524 509n): runs on the instance
    /// met the game's maintenance page lately, and every task of it waits a time that grows with
    /// how many did in a row. That count is the Runtime's own backoff, never shown; the wait's
    /// end is the row's wake (`acui_source::workbench::maintenance_wait`). A plain wait.
    Maintenance,
    /// Runtime 0.12.194 on (External runners R3; `contracts/scheduling-blackout.md`, "Order of the
    /// deferrals", position 5b, at 36e96c4a; runtime-host `policy_host.rs:2199-2236`): the task's
    /// package has a step for an external runner of a kind none of the runners attached to this
    /// application is (`external_runner_not_attached`, info), so the task waits, with no wake of its
    /// own; nothing failed and the application's other tasks go on. A person attaches one (the
    /// entry's `home` and `instance`), and the next evaluation dispatches it, so it is amber.
    RunnerNotAttached,
    /// Runtime 0.12.198 on (75bcaa34 runtime-host `fact_refresh.rs:440-484`, `capacity_hold`;
    /// `capacity_admission_refused` with the operation `evaluate_policy_cycle`,
    /// `contracts/outcome-codes/contract.json`): the disk capacity gate is closed, a volume the
    /// Runtime writes to having less free space than its hard line, so no new work is let in on
    /// any application and every due task waits, with no wake of its own: the sample that opens it
    /// wakes the scheduler. A person frees space, so it is amber.
    DiskFull,
    /// The Runtime gave a decision no reason: its fault, which the log hears of.
    ReasonMissing,
    /// No sentence of its own: a general one says it is not scheduled now, and the log
    /// hears of the code once. So do `timeline_active`, `benefit_fixed_value` and a
    /// `pool_line_held` of a hold this console has no words for.
    Unlisted,
}

impl ReasonClass {
    /// The class of the reason code `why`, its `benefit_gap` `gap` and its `pool_line_hold`
    /// `hold`.
    pub(super) fn of(why: &str, gap: Option<&str>, hold: Option<&str>) -> Self {
        match why {
            "dispatch_paused_instance" | "dispatch_paused_global" | "dispatch_resource_fenced" => {
                Self::ControlGate
            }
            "dispatch_player_held" => Self::Held,
            "instance_unavailable" => Self::Unavailable,
            "dispatch_instance_held" | "dispatch_instance_cooldown" => Self::DeviceBusy,
            "blackout_active" => Self::Quiet,
            "blackout_approaching" | "policy_day_boundary_approaching" => Self::QuietSoon,
            "application_update_pending" => Self::UpdateWait,
            "pack_registry_not_loaded" => Self::PackProblem,
            "pack_schedule_closed" => Self::Closed,
            "policy_rerun_waiting"
            | "policy_cost_commit_waiting"
            | "dispatch_random_delay_waiting" => Self::Paced,
            "policy_concurrent_runs_deferred"
            | "heavy_scene_budget_deferred"
            | "heavy_scene_budget_exhausted" => Self::Queue,
            "instance_already_selected" => Self::OtherFirst,
            "policy_chain_handover_waiting" => Self::ChainWait,
            "policy_remedy_waiting" => Self::RemedyWait,
            "policy_remedy_unchosen" | "policy_remedy_unavailable" | "policy_remedy_exhausted" => {
                Self::NeedsChoice
            }
            "pack_admission_suspended" | "policy_task_paused" => Self::Suspended,
            "benefit_unknown" => match gap {
                Some("no_effects") => Self::NoEffects,
                Some("entry_pending") => Self::EntryPending,
                Some("valuation_pending" | "valuation_missing") => Self::Unvalued,
                Some("reading_unknown") => Self::ReadingUnknown,
                Some(_) | None => Self::BenefitUnknown,
            },
            "policy_benefit_nonpositive" => Self::BenefitNonpositive,
            "policy_no_progress" => Self::NoProgress,
            "due_task_missing" => Self::NoTask,
            "trigger_false" => Self::NotMet,
            "fact_time_pending" => Self::NotTime,
            "task_cooldown_active" => Self::Cooling,
            "policy_retry_backoff_active" => Self::RetryLater,
            "clock_occurrence_expired" => Self::Missed,
            "fact_time_served" => Self::Served,
            "feedback_stop_true" => Self::Enough,
            "trigger_unknown"
            | "feedback_stop_unknown"
            | "selection_input_unknown"
            | "fact_time_unavailable"
            | "fact_reference_unavailable"
            | "policy_instance_fact_missing" => Self::FactsMissing,
            "fact_refresh_requested" | "fact_refresh_pending" => Self::Refreshing,
            "fact_refresh_unresolved" => Self::RefreshUnclear,
            "fact_refresh_exhausted" => Self::RefreshStuck,
            "fact_refresh_unbound" => Self::RefreshUnbound,
            "feature_locked" => Self::Locked,
            // `timeline_active` is a window that is open: no reason not to run.
            "timeline_unavailable" | "policy_activity_window_closed" => Self::OutOfHours,
            "capability_missing" => Self::NotCapable,
            "instance_override_disabled" => Self::TurnedOff,
            "activity_profile_missing" => Self::NoProfile,
            "host_capacity_insufficient" => Self::HostShort,
            "score_deferred" => Self::NextRound,
            "score_unknown" | "gate_rejected" => Self::GateUnmet,
            "resource_reserve_insufficient" => Self::Reserve,
            "pool_line_held" => match hold {
                Some("would_cross_hard_line" | "capped_would_cross_hard_line") => Self::HardLine,
                Some("capped_cap_unknown") => Self::ReadingUnknown,
                Some("capped_not_head" | "capped_not_dispatchable" | "capped_limited_spent") => {
                    Self::BetterFirst
                }
                Some("lines_invalid") => Self::LinesInvalid,
                Some(_) | None => Self::Unlisted,
            },
            // Runtime 0.12.53 on; a string on the wire, so the pinned client reads it all the same.
            "pool_lines_unspendable" => Self::LinesUnspendable,
            "dependency_already_served" => Self::DependencyWait,
            "benefit_within_tolerance" => Self::WithinTolerance,
            "policy_budget_exhausted" => Self::Budget,
            // Runtime 0.12.77 on; strings on the wire, read as the pinned client reads any.
            "instance_entry_blocked" => Self::EntryBlocked,
            "instance_entry_task_waiting" => Self::EntryRetryWait,
            "instance_entry_task_set_aside" => Self::EntrySetAside,
            "instance_asleep_wake_due" => Self::Waking,
            "goal_value_excludes_rule" => Self::OtherValueSet,
            "goal_value_rule_refused" => Self::RuleValueRefused,
            "goal_value_rule_missing" => Self::RuleValueMissing,
            "instance_idle_action" => Self::IdleClosed,
            "instance_task_failure_waiting" => Self::FailureWaiting,
            "instance_task_failure_set_aside" => Self::FailureSetAside,
            "instance_asleep_below_trigger_line" => Self::AsleepBelowLine,
            "policy_remedy_parameter_invalid" => Self::RemedyValueInvalid,
            "person_required_pending" => Self::PersonRequired,
            "device_group_waiting" => Self::DeviceGroupWait,
            "maintenance_pending" => Self::Maintenance,
            // Runtime 0.12.194 on; a string on the wire, read as the pinned client reads any.
            "external_runner_not_attached" => Self::RunnerNotAttached,
            // Runtime 0.12.198 on: the hold of a closed disk capacity gate.
            "capacity_admission_refused" => Self::DiskFull,
            "decision_reason_missing" => Self::ReasonMissing,
            other if other.starts_with("perf_") => Self::Paced,
            _ => Self::Unlisted,
        }
    }

    /// Whether the reason is the row's task's own, so that a card names the task before it (the
    /// owner's ruling of 11-22: "this task is closed" alone reads as if the whole instance were):
    /// all but those of the instance or of the whole Runtime, which hold every task of it alike,
    /// and the two that name no task.
    pub(super) fn names_task(self) -> bool {
        !matches!(
            self,
            Self::ControlGate
                | Self::Held
                | Self::Unavailable
                | Self::DeviceBusy
                | Self::Quiet
                | Self::QuietSoon
                | Self::HostShort
                | Self::NoProfile
                | Self::NoTask
                | Self::EntryBlocked
                | Self::PersonRequired
                | Self::DeviceGroupWait
                | Self::Maintenance
                | Self::DiskFull
                | Self::ReasonMissing
        )
    }

    /// Whether a not-running row of this class says only that nothing is due now: no task is due
    /// at all, or its task ran enough or recently, its time or trigger has not come, its window is
    /// shut, it is not worth a run, or it is not there for this instance (#524, Workflow #509
    /// section 3.3). Then,
    /// with nothing running, no other task is due either, and the card says so with the row's
    /// wake instead of one task's reason; the daily task list keeps each row's. A task lined up
    /// to run, a reason that needs a person, one of the instance's own, a read that is missing
    /// or a code the console has no words for keeps its reason on the card.
    pub(super) fn nothing_due(self) -> bool {
        matches!(
            self,
            // No due row at all (`due_task_missing`), its wake the instance's earliest.
            Self::NoTask
                | Self::Closed
                | Self::BenefitNonpositive
                | Self::NoProgress
                | Self::NotMet
                | Self::NotTime
                | Self::Cooling
                | Self::Missed
                | Self::Served
                | Self::Enough
                | Self::Locked
                | Self::OutOfHours
                | Self::NotCapable
                | Self::TurnedOff
                | Self::GateUnmet
                | Self::Reserve
                | Self::HardLine
                | Self::BetterFirst
                | Self::DependencyWait
                | Self::WithinTolerance
                | Self::Budget
                | Self::OtherValueSet
                | Self::IdleClosed
                | Self::AsleepBelowLine
        )
    }

    /// The class's key in the table of short phrases the daily task list shows (#524, Workflow
    /// #509 section 3.4, `Labels::reason_short`); never shown.
    pub(super) fn token(self) -> &'static str {
        match self {
            Self::ControlGate => "control_gate",
            Self::Held => "held",
            Self::Unavailable => "unavailable",
            Self::DeviceBusy => "device_busy",
            Self::Quiet => "quiet",
            Self::QuietSoon => "quiet_soon",
            Self::UpdateWait => "update_wait",
            Self::PackProblem => "pack_problem",
            Self::Closed => "closed",
            Self::Paced => "paced",
            Self::Queue => "queue",
            Self::OtherFirst => "other_first",
            Self::ChainWait => "chain_wait",
            Self::RemedyWait => "remedy_wait",
            Self::NeedsChoice => "needs_choice",
            Self::Suspended => "suspended",
            Self::BenefitUnknown => "benefit_unknown",
            Self::NoEffects => "no_effects",
            Self::EntryPending => "entry_pending",
            Self::Unvalued => "unvalued",
            Self::ReadingUnknown => "reading_unknown",
            Self::BenefitNonpositive => "benefit_nonpositive",
            Self::NoProgress => "no_progress",
            Self::NoTask => "no_task",
            Self::NotMet => "not_met",
            Self::NotTime => "not_time",
            Self::Cooling => "cooling",
            Self::RetryLater => "retry_later",
            Self::Missed => "missed",
            Self::Served => "served",
            Self::Enough => "enough",
            Self::FactsMissing => "facts_missing",
            Self::Refreshing => "refreshing",
            Self::RefreshUnclear => "refresh_unclear",
            Self::RefreshStuck => "refresh_stuck",
            Self::RefreshUnbound => "refresh_unbound",
            Self::Locked => "locked",
            Self::OutOfHours => "out_of_hours",
            Self::NotCapable => "not_capable",
            Self::TurnedOff => "turned_off",
            Self::NoProfile => "no_profile",
            Self::HostShort => "host_short",
            Self::NextRound => "next_round",
            Self::GateUnmet => "gate_unmet",
            Self::Reserve => "reserve",
            Self::HardLine => "hard_line",
            Self::BetterFirst => "better_first",
            Self::LinesInvalid => "lines_invalid",
            Self::LinesUnspendable => "lines_unspendable",
            Self::DependencyWait => "dependency_wait",
            Self::WithinTolerance => "within_tolerance",
            Self::Budget => "budget",
            Self::EntryBlocked => "entry_blocked",
            Self::EntryRetryWait => "entry_retry_wait",
            Self::EntrySetAside => "entry_set_aside",
            Self::Waking => "waking",
            Self::OtherValueSet => "other_value_set",
            Self::RuleValueRefused => "rule_value_refused",
            Self::RuleValueMissing => "rule_value_missing",
            Self::IdleClosed => "idle_closed",
            Self::FailureWaiting => "failure_waiting",
            Self::FailureSetAside => "failure_set_aside",
            Self::AsleepBelowLine => "asleep_below_line",
            Self::RemedyValueInvalid => "remedy_value_invalid",
            Self::PersonRequired => "person_required",
            Self::DeviceGroupWait => "device_group_wait",
            Self::Maintenance => "maintenance",
            Self::RunnerNotAttached => "runner_not_attached",
            Self::DiskFull => "disk_full",
            Self::ReasonMissing => "reason_missing",
            Self::Unlisted => "unlisted",
        }
    }

    /// A person is the one to act, or is the reason: amber, on a card and on the task list.
    pub(super) fn band(self) -> Band {
        match self {
            Self::Held
            | Self::NeedsChoice
            | Self::Suspended
            | Self::RefreshUnbound
            | Self::LinesInvalid
            | Self::LinesUnspendable
            | Self::EntrySetAside
            | Self::RuleValueRefused
            | Self::RuleValueMissing
            | Self::FailureSetAside
            | Self::RemedyValueInvalid
            | Self::PersonRequired
            | Self::RunnerNotAttached
            | Self::DiskFull
            | Self::ReasonMissing => Band::Attention,
            _ => Band::Ok,
        }
    }
}

/// A reason code as the log hears of it: with the value that chose its words, when one did.
pub(super) fn reason_logged(why: &str, gap: Option<&str>, hold: Option<&str>) -> String {
    match (why, gap, hold) {
        ("benefit_unknown", Some(gap), _) => format!("{why} (benefit_gap {gap})"),
        ("pool_line_held", _, Some(hold)) => format!("{why} (pool_line_hold {hold})"),
        _ => why.to_owned(),
    }
}

/// The class of an account's not-running row.
fn row_class(row: &InstanceExplain) -> ReasonClass {
    ReasonClass::of(&row.why, row.gap.as_deref(), row.hold.as_deref())
}

/// One line of a card, before its words. `package` is an activity's package id; a
/// missing one has words of its own.
pub enum Line {
    Down(Down),
    /// An instance pause, its runs still draining, and what else its latest check read in its way
    /// (`shown_in_the_way`); `own`: it is this console's own pause of the account, whose card
    /// offers its resume.
    Draining { package: Option<String>, in_the_way: Vec<Obstacle>, own: bool },
    /// An instance pause, its device being handed back, and what its latest check read in its way;
    /// `own` as `Draining`'s.
    HandingBack { in_the_way: Vec<Obstacle>, own: bool },
    /// A pause in full effect: an instance's handed back, or the global one
    /// (`everyone`).
    Paused { everyone: bool, by: Lifter, reason: String },
    /// A run of the package, and who asked for it (#524): the scheduler, or a client directly.
    Running { package: Option<String>, by: Runner },
    /// A dispatched run that goes on under a global pause, which only lets it end.
    Finishing { package: Option<String> },
    HostRun,
    Reconnecting,
    SelfChecking,
    ControllingEmulator,
    Climbing,
    /// A fence that waits for a person; `cause` is the failure's code.
    AwaitingPerson { cause: String },
    /// A fence the recovery ladder still works on.
    Recovering,
    /// The recovery ladder holds instead of climbing.
    LadderHold,
    /// Why it does not run cannot be told now: the one line said as a failure.
    ScheduleUnreadable,
    /// A task is selected and its dispatch has not ended.
    Preparing,
    /// A not-running row: `why` is its code, with the value that chose its words
    /// (`reason_logged`), for the log of an `Unlisted` one, and `wake` that row's own time;
    /// `task` the row's task when its reason is the task's own ([`ReasonClass::names_task`]),
    /// which the card names before the reason. `held`: of a task a failure holds paused, why it
    /// holds it, its `pause_cause` (#524 509y), which the card says.
    Reason {
        class: ReasonClass,
        why: String,
        wake: Option<u64>,
        task: Option<String>,
        held: Option<String>,
    },
    /// Nothing runs, and the first row says only that its task has nothing to do now
    /// ([`ReasonClass::nothing_due`]): no task is due, until that row's `wake`.
    Idle { wake: Option<u64> },
    NotEvaluated,
    /// The latest evaluation decided nothing for this account.
    NotPlanned,
}

/// Who asked for a run the status names (`InstanceActivityKind`): the scheduler, or a client
/// directly (a task run of the Lab's or another tool's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runner {
    Scheduler,
    Direct,
}

/// One place on the left rail (#524 509d): an account's card on its own or under its device, or
/// the row of a device that serves several applications, above its members' cards.
pub enum RailItem {
    Card { view: CardView, member: bool },
    Device(DeviceView),
}

/// A device that serves several applications, each an account of its device group (#524 509d):
/// its name as the configuration gives it, how many, which one uses it now, how far its
/// members' pauses stand, and its own button. Nothing here is the Runtime's word for the device:
/// the Runtime pauses accounts and all, never a device (`contracts/device-group.md` 1334-1337 at
/// 9a35798f), so "pause the whole device" is this console's own pause of each member that is
/// still scheduled, and "resume the whole device" lifts this console's own of each, no other.
pub struct DeviceView {
    pub name: String,
    pub count: usize,
    /// The member the newest `Status` names an activity of, the first if several: the one using
    /// the device now. None when it names none: nothing is guessed.
    pub in_use: Option<String>,
    pub pause: DevicePause,
    pub entry: DeviceEntry,
    /// Members still scheduled whose own last pause did not take (refused, failed, never sent,
    /// never held): their cards say why.
    pub not_paused: Vec<String>,
    /// #524 509x: members still under this console's own pause whose last press was a resume that
    /// did not take (refused, unsupported, never sent, unconfirmed), with what it came to: the row
    /// names each and says why, in red, as their cards do.
    pub not_resumed: Vec<(String, AccountSaid)>,
    /// Members under a pause that is not this console's, with that pause as its card says it:
    /// "resume the whole device" leaves each.
    pub others: Vec<(String, Line)>,
    pub band: Band,
}

/// How far a device's members' pauses stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicePause {
    /// No member is paused.
    Scheduled,
    /// A member's pause still drains its run or hands the device back: the run in flight, a
    /// startup package's too (Runtime 0.12.146), ends first.
    Stopping,
    /// Some are paused, by whomever, and the rest still scheduled.
    Part { paused: Vec<String>, scheduled: Vec<String> },
    /// Every member is paused, in full effect.
    All,
}

/// A device row's own button: "pause the whole device" while any member is still scheduled, else
/// "resume the whole device" while any member is under this console's own pause; whether it can
/// be pressed is whether every member it would send for can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEntry {
    Off,
    Pause { offered: bool },
    Resume { offered: bool },
}

/// The row of the device `name` over `members`, each account of the newest `Status` with its
/// card. `elsewhere` says who lifts a pause, as on the cards.
pub fn device_view(
    name: &str,
    members: &[(&InstanceLive, &CardView)],
    elsewhere: &ResumeElsewhere,
) -> DeviceView {
    let in_use = members
        .iter()
        .find(|(instance, _)| instance.activity.is_some())
        .map(|(instance, _)| instance.alias.clone());
    let stopping = members.iter().any(|(instance, _)| {
        instance
            .pause
            .as_ref()
            .is_some_and(|pause| matches!(pause.stage, Some(PauseStage::Draining | PauseStage::Paused)))
    });
    let (paused, scheduled): (Vec<_>, Vec<_>) =
        members.iter().partition(|(instance, _)| instance.pause.is_some());
    let names = |list: &[&(&InstanceLive, &CardView)]| {
        list.iter().map(|(instance, _)| instance.alias.clone()).collect::<Vec<_>>()
    };
    let pause = if stopping {
        DevicePause::Stopping
    } else if paused.is_empty() {
        DevicePause::Scheduled
    } else if scheduled.is_empty() {
        DevicePause::All
    } else {
        DevicePause::Part { paused: names(&paused), scheduled: names(&scheduled) }
    };
    let entries: Vec<AccountEntry> =
        members.iter().map(|(_, card)| card.account.entry.clone()).collect();
    let pausable: Vec<bool> = entries
        .iter()
        .filter_map(|entry| match entry {
            AccountEntry::Pause { offered } => Some(*offered),
            _ => None,
        })
        .collect();
    let resumable: Vec<bool> = entries
        .iter()
        .filter_map(|entry| match entry {
            AccountEntry::Resume { offered, .. } => Some(*offered),
            _ => None,
        })
        .collect();
    let entry = if !pausable.is_empty() {
        DeviceEntry::Pause { offered: pausable.iter().all(|offered| *offered) }
    } else if !resumable.is_empty() {
        DeviceEntry::Resume { offered: resumable.iter().all(|offered| *offered) }
    } else {
        DeviceEntry::Off
    };
    let not_paused = members
        .iter()
        .filter(|(instance, card)| {
            instance.pause.is_none() && card.account.said.as_ref().is_some_and(pause_did_not_take)
        })
        .map(|(instance, _)| instance.alias.clone())
        .collect();
    let not_resumed = members
        .iter()
        .filter(|(instance, card)| {
            instance.pause.is_some() && matches!(card.account.entry, AccountEntry::Resume { .. })
        })
        .filter_map(|(instance, card)| {
            let said = card.account.said.as_ref().filter(|said| resume_did_not_take(said))?;
            Some((instance.alias.clone(), said.clone()))
        })
        .collect();
    let others = members
        .iter()
        .filter(|(_, card)| card.account.entry == AccountEntry::Off)
        .filter_map(|(instance, _)| {
            let pause = instance.pause.as_ref()?;
            Some((instance.alias.clone(), paused_line(pause, false, elsewhere)))
        })
        .collect();
    let band = if members.iter().any(|(_, card)| card.band == Band::Attention) {
        Band::Attention
    } else {
        Band::Ok
    };
    DeviceView {
        name: name.to_owned(),
        count: members.len(),
        in_use,
        pause,
        entry,
        not_paused,
        not_resumed,
        others,
        band,
    }
}

/// #524 509x: whether a card's last press was a resume that did not take: refused, by a Runtime
/// that does not know it, never sent, or sent and answered by nothing (a pause whose answer said
/// nothing is watched instead, `AccountSaid::PauseWatching`, so this one was a resume).
fn resume_did_not_take(said: &AccountSaid) -> bool {
    matches!(
        said,
        AccountSaid::Refused { write: AccountWrite::Resume, .. }
            | AccountSaid::Unsupported
            | AccountSaid::Unconfirmed
            | AccountSaid::NotSent { .. }
            | AccountSaid::NoThread { .. }
    )
}

/// Whether a card's last press was a pause that did not take: refused, failed, never sent, or
/// never held.
fn pause_did_not_take(said: &AccountSaid) -> bool {
    matches!(
        said,
        AccountSaid::PauseFailed { .. }
            | AccountSaid::Refused { write: AccountWrite::Pause, .. }
            | AccountSaid::PauseNotHeld
            | AccountSaid::NotSent { .. }
            | AccountSaid::NoThread { .. }
    )
}

/// An account no Runtime answers about now: grey, with nothing an earlier answer
/// said, but what its own button's last press came to (`account`).
pub fn down_view(alias: &str, down: Down, selected: bool, account: AccountView) -> CardView {
    CardView {
        alias: alias.to_owned(),
        takeover: None,
        game: None,
        server: None,
        band: Band::Offline,
        main: Line::Down(down),
        notes: Vec::new(),
        selected,
        account,
    }
}

/// An account of the newest `Status`, the server it is bound to, that read's global pause, and
/// what the schedule explanation reads leave; who lifts a pause by `elsewhere`; its own button
/// as the reads and the presses leave it (`account`).
pub fn card_view(
    instance: &InstanceLive,
    server: Option<&str>,
    global: Option<&PauseFact>,
    schedule: Schedule<'_>,
    selected: bool,
    elsewhere: &ResumeElsewhere,
    account: AccountView,
) -> CardView {
    let (band, main, notes) = said(instance, global, schedule, elsewhere);
    CardView {
        alias: instance.alias.clone(),
        takeover: instance.takeover,
        game: instance.game_id.clone(),
        server: server.map(str::to_owned),
        band,
        main,
        notes,
        selected,
        account,
    }
}

/// The band, the main line and the small print: the first case that applies. The daily task
/// list says the account's pause or fence above its rows as this says it (`tasks::held`).
pub(super) fn said(
    instance: &InstanceLive,
    global: Option<&PauseFact>,
    schedule: Schedule<'_>,
    elsewhere: &ResumeElsewhere,
) -> (Band, Line, Vec<Line>) {
    let row = schedule.row(&instance.alias);
    let fence = instance.fence.as_ref().map(fence_line);
    let doing = instance.activity.as_ref().map(|activity| doing_line(activity, global.is_some()));
    // Any instance pause still on its way, whoever set it, says its stage and what the status
    // says is in its way (Runtime 0.12.75 on). Its own, as the card's button has it
    // (`actions::account_view`): only then does the card offer the resume.
    if let Some(pause) = &instance.pause {
        let own =
            pause.reason == CONSOLE_PAUSE_ACCOUNT && lifter(pause, elsewhere) == Lifter::Window;
        match pause.stage {
            Some(PauseStage::Draining) => {
                let package =
                    instance.activity.as_ref().and_then(|activity| activity.package_id.clone());
                let in_the_way = shown_in_the_way(pause);
                let main = Line::Draining { package, in_the_way, own };
                return (Band::Attention, main, fence.into_iter().collect());
            }
            Some(PauseStage::Paused) => {
                let main = Line::HandingBack { in_the_way: shown_in_the_way(pause), own };
                return (Band::Attention, main, fence.into_iter().collect());
            }
            Some(PauseStage::Released) | None => {}
        }
    }
    // The candidate stopped at placement for the fence: lifting a pause would not
    // run it either, so the fence is what the person has to know first.
    let fence_blocks = row.is_some_and(|row| {
        matches!(row.why.as_str(), "instance_unavailable" | "dispatch_resource_fenced")
    });
    if fence_blocks && doing.is_none() {
        if let Some(fence) = fence {
            let paused = instance
                .pause
                .as_ref()
                .map(|pause| paused_line(pause, false, elsewhere))
                .or_else(|| global.map(|pause| paused_line(pause, true, elsewhere)));
            return (Band::Attention, fence, paused.into_iter().collect());
        }
    }
    if let Some(pause) = &instance.pause {
        let notes = doing.into_iter().chain(fence).collect();
        return (Band::Attention, paused_line(pause, false, elsewhere), notes);
    }
    if let Some(doing) = doing {
        let band = if global.is_some() || fence.is_some() { Band::Attention } else { Band::Ok };
        let global = global.map(|pause| paused_line(pause, true, elsewhere));
        return (band, doing, global.into_iter().chain(fence).collect());
    }
    if let Some(pause) = global {
        let main = paused_line(pause, true, elsewhere);
        return (Band::Attention, main, fence.into_iter().collect());
    }
    // With no pause a fence always shows, whatever the explanation says or fails to.
    if let Some(fence) = fence {
        let why = row.filter(|row| row_class(row) != ReasonClass::ControlGate);
        return (Band::Attention, fence, why.map(reason_line).into_iter().collect());
    }
    if instance.ladder_busy {
        return (Band::Ok, Line::LadderHold, Vec::new());
    }
    let (band, main) = match schedule {
        Schedule::Unreadable => (Band::Ok, Line::ScheduleUnreadable),
        Schedule::NotEvaluated => (Band::Ok, Line::NotEvaluated),
        Schedule::Evaluated(_) => match row {
            Some(row) if row.preparing => (Band::Ok, Line::Preparing),
            // #524: one task's reason for not running is the daily task list's to say.
            Some(row) if row_class(row).nothing_due() => {
                (Band::Ok, Line::Idle { wake: row.next_wake })
            }
            Some(row) => (row_class(row).band(), reason_line(row)),
            None => (Band::Ok, Line::NotPlanned),
        },
    };
    (band, main, Vec::new())
}

/// A row's reason. A control gate this far down is an old row (`ControlGate`), and
/// its wake with it.
fn reason_line(row: &InstanceExplain) -> Line {
    let class = row_class(row);
    let wake = if class == ReasonClass::ControlGate { None } else { row.next_wake };
    let why = reason_logged(&row.why, row.gap.as_deref(), row.hold.as_deref());
    let task = row.task_id.clone().filter(|_| class.names_task());
    Line::Reason { class, why, wake, task, held: row.pause.clone() }
}

fn fence_line(fence: &FenceFact) -> Line {
    if fence.awaiting_person {
        Line::AwaitingPerson { cause: fence.cause.clone() }
    } else {
        Line::Recovering
    }
}

fn paused_line(pause: &PauseFact, everyone: bool, elsewhere: &ResumeElsewhere) -> Line {
    Line::Paused { everyone, by: lifter(pause, elsewhere), reason: pause.reason.clone() }
}

/// What of the status's `in_the_way` an instance pause still on its way says, on its card and on
/// the ledger window's pause line alike (`ledger::resume`): what its latest check read, of anyone's
/// pause, the drain's at every poll and then the hand-back's (`contracts/scheduling-pause.md`
/// 824-833 at 945727d4). All of it while the device is handed back. While its runs drain, all but
/// a run in flight (`contained_run`), the one word the drain reads: "finishing up" with its task
/// says that already, and that the run was asked to stop at its next checkpoint holds only past
/// the pause's drain timeout (contract `runtime.rs` 2330-2332), which another party's pause may
/// set to a minute or five (Runtime `crates/lab-ops/src/scheduling.rs` 44 and 52, `actingctl`'s
/// and the Lab's `pause` row's). Nothing left says the stage alone: an absent `in_the_way` does
/// not say nothing is in the way (842-849).
pub(crate) fn shown_in_the_way(pause: &PauseFact) -> Vec<Obstacle> {
    let draining = pause.stage == Some(PauseStage::Draining);
    pause
        .in_the_way
        .iter()
        .copied()
        .filter(|word| !(draining && *word == Obstacle::ContainedRun))
        .collect()
}

/// The one activity the Runtime names; which of several an instance shows is the
/// Runtime's to choose.
fn doing_line(activity: &ActivityFact, global_pause: bool) -> Line {
    let package = activity.package_id.clone();
    match activity.kind {
        ActivityKind::PolicyRun if global_pause => Line::Finishing { package },
        ActivityKind::PolicyRun => Line::Running { package, by: Runner::Scheduler },
        ActivityKind::DirectRun => Line::Running { package, by: Runner::Direct },
        ActivityKind::HostRun => Line::HostRun,
        ActivityKind::Reconnect => Line::Reconnecting,
        ActivityKind::Selfcheck => Line::SelfChecking,
        ActivityKind::EmulatorControl => Line::ControllingEmulator,
        ActivityKind::Ladder => Line::Climbing,
    }
}
