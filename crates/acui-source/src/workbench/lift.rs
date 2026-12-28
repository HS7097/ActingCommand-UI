// SPDX-License-Identifier: GPL-3.0-only
//! A person's lift of a task's pause (Runtime 0.12.183, `runtime-client` 36; the owner's direction
//! of 12-20 that a held task a person checked may be let go, "marked as checked"; contract
//! `policy-suspension.md`, "A lift by hand", at b621056f): one `LiftTaskPause` for each task of a
//! package that a failure holds paused on the account, on a fresh person's connection, which is
//! let go after them ([`lift`]). The word of why is always `checked`: the other three words of the
//! closed list (`screen_passed`, `person_dealt_with`, `repaired_elsewhere`) are not offered here.
//! No `decision_id` is named: the schedule's reason of a held task (`policy_task_paused`) carries
//! only its `pause_cause` and `failure_code` (runtime-host `policy_control.rs:504-513`), so the
//! request lifts the pause that holds the task when it lands.
//!
//! The Runtime records the lift once per paused dispatch (`policy_task_pause_released`, on a
//! `policy.planning_signal_observed` record) and admits the task again at its next due evaluation:
//! the list shows it held until then. A second lift of the same pause records nothing and answers
//! `recorded` false. A task held for a `repeated_failure` keeps its streak, so the same failure
//! once more holds it again at once.
//!
//! A Runtime that does not declare `runtime-client` 36 is sent nothing: one that does not know the
//! request drops the connection (client `lift_task_pause`). Nothing out of here names a wire type:
//! what came back is a [`Lifted`] for each task sent.

use std::collections::BTreeMap;
use std::path::Path;

use actingcommand_contract::{TaskPauseLift, TaskPauseLiftReason};
use actingcommand_runtime_client::{RuntimeClient, RuntimeClientError, RuntimeClientErrorClass};

use super::configure_config;
use crate::{runtime_client_revision, runtime_connection, ClientFailure, NoConnection};

/// The first `runtime-client` revision whose Runtime takes a lift (Runtime 0.12.183, b621056f).
pub const LIFT_REVISION: u64 = 36;

/// The reason code of a candidate the scheduler holds back because a failure holds its task
/// paused: the rows a lift is offered on.
pub const TASK_PAUSED: &str = "policy_task_paused";

/// The Runtime's own reading task, which no pause holds (`policy_task_pause_fact_refresh`): never
/// offered.
const FACT_REFRESH: &str = "_fact_refresh";

/// The host's refusals of a lift (runtime-host `codes.rs:2193-2204` at b621056f): no pause holds
/// the task now; the pause's own execution record is not in the dispatch journal, so its cause is
/// not known. The other two (`policy_task_pause_decision_mismatch`,
/// `policy_task_pause_fact_refresh`) cannot come from here, which names no dispatch and never
/// the reading task; they are said as any other refusal.
const NOT_HELD: &str = "policy_task_pause_not_held";
const UNIDENTIFIED: &str = "policy_task_pause_unidentified";

/// The `pause_cause` of a task held for failing the same way too many times in a row, whose
/// streak a lift leaves as it is.
pub const REPEATED_FAILURE: &str = "repeated_failure";

/// Whether a lift may be offered for the task `task_id` whose candidate row's reason is `why`.
pub fn offered(task_id: &str, why: &str) -> bool {
    why == TASK_PAUSED && task_id != FACT_REFRESH
}

/// Runtime 0.12.198 (`runtime-client` 45): the held tasks of one application as the Runtime's own
/// list of paused tasks gives them ([`super::PausedTasks`]), which holds a task whatever gate stands
/// in front of it, by the package each runs: for each package, the tasks a lift is offered on, in
/// the list's order, and how many it holds that the catalog in use no longer has, which no lift is
/// offered on; and the held tasks whose package is not known (one renamed since, held under its old
/// id, or one gone from the catalog), each on its own. The reading task is never offered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldTasks {
    /// By package id.
    pub packages: BTreeMap<String, PackageHeld>,
    /// In the list's order.
    pub unplaced: Vec<UnplacedHeld>,
}

/// One package's held tasks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackageHeld {
    /// The tasks a lift is offered on.
    pub offered: Vec<String>,
    /// How many the catalog in use no longer has.
    pub gone: usize,
}

/// A held task whose package is not known: its id, and whether the catalog in use still has it (a
/// lift is offered on it alone then).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnplacedHeld {
    pub task_id: String,
    pub in_catalog: bool,
}

/// [`HeldTasks`] of `paused`, each task's package by `package_of`.
pub fn held_tasks(
    paused: &super::PausedTasks,
    package_of: impl Fn(&str) -> Option<String>,
) -> HeldTasks {
    let mut held = HeldTasks::default();
    for row in paused.rows.iter().filter(|row| row.task_id != FACT_REFRESH) {
        match package_of(&row.task_id) {
            Some(package) => {
                let of = held.packages.entry(package).or_default();
                if row.in_catalog {
                    of.offered.push(row.task_id.clone());
                } else {
                    of.gone += 1;
                }
            }
            None => held.unplaced.push(UnplacedHeld {
                task_id: row.task_id.clone(),
                in_catalog: row.in_catalog,
            }),
        }
    }
    held
}

/// What became of the lift of one task.
#[derive(Debug, Clone)]
pub enum Lifted {
    /// The Runtime lifted its pause (`TaskPauseLifted`). `recorded` false: an earlier lift had
    /// lifted the same pause, and `reason` is that one's word. `cause`: why it was held, its
    /// `pause_cause`.
    Done { recorded: bool, cause: String, reason: &'static str },
    /// No pause holds it now (`policy_task_pause_not_held`): a lift or a changed package let it go
    /// already, or a restart lifted the first interruption. Nothing was written.
    NotHeld,
    /// The Runtime cannot tell which run held it (`policy_task_pause_unidentified`): nothing was
    /// written.
    Unidentified,
    /// Any other refusal the Runtime answered: nothing was written. Its codes are in the failure.
    Refused { failure: ClientFailure },
    /// Sent, or perhaps sent, and nothing says what became of it. Nothing is sent after it.
    Unconfirmed { failure: ClientFailure },
}

/// What one press came to.
#[derive(Debug, Clone)]
pub enum LiftAnswer {
    /// Each task sent, in order, with what became of it. A task after an unconfirmed one is not
    /// sent, and is not here.
    Sent(Vec<(String, Lifted)>),
    /// The Runtime declares a `runtime-client` revision below [`LIFT_REVISION`]: nothing sent.
    TooOld(u64),
    /// The Runtime's declared revision could not be read: nothing sent.
    RevisionUnread(String),
    /// No connection: nothing sent.
    NotSent(ClientFailure),
}

/// A person's lift of the tasks `tasks` of the instance `alias` names, each `checked`: the
/// Runtime's declared revision first, then a fresh person's connection and one `LiftTaskPause` for
/// each task in turn, and the connection let go. Each is sent once, whatever comes back; after one
/// whose answer is not known, none of the rest is sent.
pub fn lift(root: &Path, alias: &str, tasks: &[String]) -> LiftAnswer {
    match runtime_client_revision() {
        Ok(revision) if revision >= LIFT_REVISION => {}
        Ok(revision) => return LiftAnswer::TooOld(revision),
        Err(why) => return LiftAnswer::RevisionUnread(why),
    }
    let client = match runtime_connection(configure_config(root)) {
        Ok(client) => client,
        Err(NoConnection::Failed(error)) => return LiftAnswer::NotSent(ClientFailure::from(error)),
        Err(refused) => return LiftAnswer::NotSent(ClientFailure::from(refused)),
    };
    LiftAnswer::Sent(lift_on(&client, alias, tasks))
}

fn lift_on(client: &RuntimeClient, alias: &str, tasks: &[String]) -> Vec<(String, Lifted)> {
    let mut sent = Vec::new();
    for task in tasks {
        let lifted =
            match client.lift_task_pause(alias, task, None, TaskPauseLiftReason::DEFAULT) {
                Ok(lift) => done(lift),
                Err(error) => failed(error),
            };
        let stop = matches!(lifted, Lifted::Unconfirmed { .. });
        sent.push((task.clone(), lifted));
        if stop {
            break;
        }
    }
    sent
}

fn done(lift: TaskPauseLift) -> Lifted {
    Lifted::Done { recorded: lift.recorded, cause: lift.pause_cause, reason: lift.lift_reason.as_str() }
}

/// A failed lift, told apart as a stop is (`super::stop`): a refusal the Runtime answered and went
/// on after is refused, by its code, the receipt's own or the host's; anything else, a refusal
/// that halted the host included, is unconfirmed, since a failed write may have got it out.
fn failed(error: RuntimeClientError) -> Lifted {
    let answered = error.projection().is_some_and(|refusal| !refusal.fatal)
        && !matches!(error.disposition(), RuntimeClientErrorClass::Uncertain);
    if !answered {
        return Lifted::Unconfirmed { failure: ClientFailure::from(error) };
    }
    let receipt = error.receipt_outcome().map(|outcome| outcome.code().as_str().to_owned());
    let failure = ClientFailure::from(error);
    refusal(receipt.as_deref(), failure)
}

/// A refusal by its code: the receipt's own, else the host's, else the Runtime's.
fn refusal(receipt: Option<&str>, failure: ClientFailure) -> Lifted {
    let host = failure.host.as_ref().map(|(code, _)| code.as_str());
    let codes = [receipt, host, failure.runtime_code.as_deref()];
    if codes.contains(&Some(NOT_HELD)) {
        Lifted::NotHeld
    } else if codes.contains(&Some(UNIDENTIFIED)) {
        Lifted::Unidentified
    } else {
        Lifted::Refused { failure }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(host: Option<&str>, runtime: Option<&str>) -> ClientFailure {
        ClientFailure {
            code: "runtime_request_rejected",
            operation: "task_pause_lift",
            runtime_code: runtime.map(str::to_owned),
            host: host.map(|code| (code.to_owned(), "lift_task_pause".to_owned())),
        }
    }

    #[test]
    fn a_lift_is_offered_on_a_held_task_only_and_never_on_the_reading_task() {
        assert!(offered("arknights.daily", TASK_PAUSED));
        assert!(!offered("arknights.daily", "policy_retry_backoff_active"));
        assert!(!offered("arknights.daily", "pack_admission_suspended"));
        assert!(!offered(FACT_REFRESH, TASK_PAUSED));
    }

    #[test]
    fn the_runtimes_two_refusals_are_told_apart_by_their_code_wherever_it_is() {
        assert!(matches!(refusal(Some(NOT_HELD), failure(None, None)), Lifted::NotHeld));
        assert!(matches!(refusal(None, failure(Some(NOT_HELD), None)), Lifted::NotHeld));
        assert!(matches!(refusal(None, failure(None, Some(UNIDENTIFIED))), Lifted::Unidentified));
        let other = refusal(Some("policy_task_pause_decision_mismatch"), failure(None, None));
        assert!(matches!(other, Lifted::Refused { .. }));
    }

    fn paused(task_id: &str, in_catalog: bool) -> crate::workbench::PausedTask {
        crate::workbench::PausedTask {
            task_id: task_id.to_owned(),
            in_catalog,
            cause: Some("repeated_failure".to_owned()),
            failure: None,
            since_unix_ms: Some(1_766_000_000_000),
        }
    }

    /// Runtime 0.12.198: the Runtime's list of held tasks, by package. A task the catalog still has
    /// is offered under its package; one it no longer has is counted there and never offered; one
    /// whose package is not known stands alone, offered while the catalog has it (a task renamed
    /// since, held under its old id); the reading task never.
    #[test]
    fn held_tasks_go_by_package_and_only_those_in_the_catalog_are_offered() {
        let list = crate::workbench::PausedTasks {
            rows: vec![
                paused("daily.a", true),
                paused("daily.b", false),
                paused("daily.c", true),
                paused("event.old", true),
                paused("event.gone", false),
                paused(FACT_REFRESH, true),
            ],
            total: 6,
        };
        assert!(!list.cut());
        let package_of = |task: &str| task.strip_prefix("daily.").map(|_| "daily".to_owned());
        let held = held_tasks(&list, package_of);
        assert_eq!(held.packages.len(), 1);
        assert_eq!(
            held.packages["daily"],
            PackageHeld { offered: vec!["daily.a".to_owned(), "daily.c".to_owned()], gone: 1 }
        );
        assert_eq!(
            held.unplaced,
            [
                UnplacedHeld { task_id: "event.old".to_owned(), in_catalog: true },
                UnplacedHeld { task_id: "event.gone".to_owned(), in_catalog: false },
            ]
        );
        let empty = crate::workbench::PausedTasks { rows: Vec::new(), total: 0 };
        assert_eq!(held_tasks(&empty, package_of), HeldTasks::default());
        // More held than the Runtime answers: the list was cut.
        let cut = crate::workbench::PausedTasks { rows: vec![paused("daily.a", true)], total: 300 };
        assert!(cut.cut());
    }

    #[test]
    fn the_word_sent_is_checked_and_the_revision_is_the_contracts() {
        assert_eq!(TaskPauseLiftReason::DEFAULT.as_str(), "checked");
        assert_eq!(LIFT_REVISION, 36);
    }
}
