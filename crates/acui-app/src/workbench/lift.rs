// SPDX-License-Identifier: GPL-3.0-only
//! A person's "Release (Checked)" of a package's held tasks (Runtime 0.12.183, `runtime-client`
//! 36; the owner's direction of 12-20 that a held task a person checked may be let go, "marked as
//! checked"): a long press on a package's row of the daily task list, shown while one or more of
//! its tasks are held paused by a failure (the candidate's reason `policy_task_paused`), lifts the
//! pause of each of them (`lift::lift`, one `LiftTaskPause` each, the word `checked`). It changes
//! nothing else: the task's settings, its package, the account's pause and the console's own
//! pauses stay as they are.
//!
//! A press goes out on a thread of its own (`THREAD`), over a fresh person's connection, once. One
//! press of an account is out at a time, of all its packages: every button of the account is off
//! while one is out. An answer that lifted, or found nothing held, or may have done either, counts
//! as a write for the reads (`super::wrote`): the list is read again at once. The Runtime admits a
//! lifted task again only at its next due evaluation, so until the list shows an evaluation after
//! the answer, the row still says it is held: its button stays hidden meanwhile
//! (`LiftSaid::stale_before`), and shows again should a later evaluation find it held once more.
//!
//! What a press came to is said under its row, with when it landed, until that row is pressed
//! again, the list shows another account than it last did, or the Runtime starts again, as a
//! switch's is (`super::switch`). A restart lets go of a press out: its answer, when it lands, is
//! the log's only. Every answer goes in the log, from the thread, with its codes.
//!
//! `Lifts` and what it says hold no words, as the `Model` they are part of; `paint` makes them.
//!
//! Runtime 0.12.198 (`runtime-client` 45): of a Runtime whose manifest declares 45 the list's read
//! asks for the Runtime's own list of held tasks too (`TasksRead::paused`), and a press lifts the
//! tasks of that list instead of those of the candidates' reasons: a held task shows and is lifted
//! even when another gate stands in front of it. One the catalog in use no longer has
//! (`in_catalog` false) gets no press, and its row says so; one whose package is not known is
//! pressed alone, under its key (`runner_task_key`). After a package changed, a held row stays until
//! its task runs to a result once more, which the list says above its rows.
//!
//! External runners L1 (E4): a task a finished change of an external runner names as still paused
//! by its own rule (`paused_tasks`) is lifted the same way, alone, from that change's panel
//! (`runner_task_pressed`), and what it came to is kept among its account's lifts under its own key
//! (`runner_task_key`), beside the packages', one press of the account out at a time.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use acui_source::workbench::lift::{lift, LiftAnswer, Lifted, REPEATED_FAILURE};
use acui_source::ClientFailure;

use super::failure_line;
use super::paint;
use super::read::panic_message;
use crate::identity;
use crate::launcher::spawn_worker;
use crate::report;
use crate::ui::{self, Ui};

/// The lift's thread, also what its lines in the technical log are under.
const THREAD: &str = "acui-act-lift";

/// Each account's lifts this run; on the event loop only.
#[derive(Default)]
pub struct Lifts {
    /// By alias.
    slots: BTreeMap<String, Slot>,
    /// The account whose list showed last: what its presses came to stays until the list shows
    /// another account (`follow`).
    listed: Option<String>,
    /// How many presses went out this run: each one's ticket.
    issued: u64,
}

/// One account's: its one press out, and what each of its packages' last press came to.
#[derive(Default)]
struct Slot {
    out: Option<Request>,
    /// By package id.
    said: BTreeMap<String, LiftSaid>,
}

/// One press: its ticket, the package, its held tasks, and the owner epoch online when it was
/// pressed.
#[derive(Debug, Clone)]
pub struct Request {
    ticket: u64,
    package: String,
    tasks: Vec<String>,
    epoch: String,
}

/// What the last press of a package's button came to, before its words; each that landed with
/// when, in unix ms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiftSaid {
    /// It is out.
    Sending,
    /// Sent: each task with what became of it, and how many of the package's held tasks were not
    /// sent, after one whose answer is not known.
    Landed { at_ms: u64, tasks: Vec<(String, TaskLifted)>, not_sent: usize },
    /// The Runtime declares no `runtime-client` 36: nothing sent.
    TooOld { at_ms: u64 },
    /// The Runtime's declared revision could not be read: nothing sent.
    RevisionUnread { at_ms: u64 },
    /// No connection: nothing sent. In root mode, because the Runtime up is not the installation
    /// folder's (`identity::not_this_root`).
    NotSent { at_ms: u64, not_this_root: bool },
    /// The thread panicked: what was sent is not known.
    Unconfirmed { at_ms: u64 },
    /// The system refused the thread: nothing was sent. The error is the system's.
    NoThread { error: String },
    /// It was out across a restart: what came of it is not known.
    Restarted,
}

/// What became of one task's lift, before its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskLifted {
    /// Lifted; `recorded` false: an earlier lift had. `repeated`: it was held for failing the same
    /// way too many times in a row, so the same failure once more holds it again at once.
    Done { recorded: bool, repeated: bool },
    /// Nothing held it any more: nothing changed.
    NotHeld,
    /// The Runtime cannot tell which run held it: nothing changed.
    Unidentified,
    /// Any other refusal: its codes, the host's before the Runtime's, for its words.
    Refused { codes: Vec<String> },
    /// Nothing says what became of it: it may have happened.
    Unconfirmed,
}

impl LiftSaid {
    /// Whether the list's evaluation at `evaluated_at` (unix ms) is from before this answer, which
    /// lifted a task or found one held no more: the list then says of the package what held before
    /// it, so its button stays hidden until an evaluation after it.
    pub fn stale_before(&self, evaluated_at: u64) -> bool {
        let Self::Landed { at_ms, tasks, .. } = self else {
            return false;
        };
        evaluated_at <= *at_ms
            && tasks
                .iter()
                .any(|(_, lifted)| matches!(lifted, TaskLifted::Done { .. } | TaskLifted::NotHeld))
    }
}

/// What the list's rows are told of the account's lifts: whether a press of it is out, and what
/// each of its packages' last press came to.
#[derive(Clone, Copy)]
pub struct LiftsNow<'a> {
    pub busy: bool,
    pub said: Option<&'a BTreeMap<String, LiftSaid>>,
}

impl Lifts {
    /// What the rows of `alias` are told.
    pub fn now(&self, alias: &str) -> LiftsNow<'_> {
        let slot = self.slots.get(alias);
        LiftsNow {
            busy: slot.is_some_and(|slot| slot.out.is_some()),
            said: slot.map(|slot| &slot.said),
        }
    }

    /// The list shows `wanted`'s from now on, or nothing: as it shows another account than it last
    /// did, what the presses of the account it showed came to goes, but for one out.
    pub fn follow(&mut self, wanted: Option<&str>) {
        let Some(wanted) = wanted else {
            return;
        };
        let left = self.listed.replace(wanted.to_owned());
        if let Some(left) = left.filter(|left| left.as_str() != wanted) {
            if let Some(slot) = self.slots.get_mut(&left) {
                slot.said.retain(|_, said| *said == LiftSaid::Sending);
            }
        }
    }

    /// A press of `package` of `alias` that lifts `tasks`, in owner epoch `epoch`: the request to
    /// send, none while one of the account is out or there is nothing to lift. What it came to is,
    /// for now, that it is out.
    pub fn press(
        &mut self,
        alias: &str,
        package: &str,
        tasks: Vec<String>,
        epoch: String,
    ) -> Option<Request> {
        if tasks.is_empty() {
            return None;
        }
        let slot = self.slots.entry(alias.to_owned()).or_default();
        if slot.out.is_some() {
            return None;
        }
        self.issued += 1;
        let request = Request { ticket: self.issued, package: package.to_owned(), tasks, epoch };
        slot.said.insert(request.package.clone(), LiftSaid::Sending);
        slot.out = Some(request.clone());
        Some(request)
    }

    /// What the press of `alias` under `ticket` came to, landing at `at_ms`: whether the list is to
    /// be read again; none when that ticket is not the one out, which a restart let go.
    fn settle(&mut self, alias: &str, ticket: u64, landing: Landing, at_ms: u64) -> Option<bool> {
        let slot = self.slots.get_mut(alias)?;
        if slot.out.as_ref().is_none_or(|out| out.ticket != ticket) {
            return None;
        }
        let request = slot.out.take()?;
        let (said, reread) = landing.said(&request, at_ms);
        slot.said.insert(request.package, said);
        Some(reread)
    }

    /// The Runtime online is of the owner epoch `epoch`, another than before: a press out of
    /// another epoch is let go, said to be out across a restart; every other line goes. The lines
    /// for the log.
    fn restarted(&mut self, epoch: &str) -> Vec<String> {
        let mut lines = Vec::new();
        for (alias, slot) in &mut self.slots {
            slot.said.clear();
            match slot.out.take() {
                Some(request) if request.epoch != epoch => {
                    lines.push(format!(
                        "{}: let go, the Runtime started again; what came of it is not known",
                        prefix(alias, &request)
                    ));
                    slot.said.insert(request.package, LiftSaid::Restarted);
                }
                // Not reached: no press is of an epoch no `Status` has shown yet.
                Some(request) => {
                    slot.said.insert(request.package.clone(), LiftSaid::Sending);
                    slot.out = Some(request);
                }
                None => {}
            }
        }
        lines
    }
}

/// What one press came to, as its thread hands it back.
enum Landing {
    Answer(LiftAnswer),
    /// The thread panicked: what was sent is not known.
    Panicked(String),
    /// The system refused the thread: nothing was sent. The error is the system's.
    NoThread(String),
}

impl Landing {
    /// What it came to as it lands at `at_ms`, and whether the list is to be read again: after
    /// anything sent but a refusal of each task.
    fn said(self, request: &Request, at_ms: u64) -> (LiftSaid, bool) {
        match self {
            Self::Answer(LiftAnswer::Sent(sent)) => {
                let not_sent = request.tasks.len().saturating_sub(sent.len());
                let tasks: Vec<(String, TaskLifted)> =
                    sent.into_iter().map(|(task, lifted)| (task, task_lifted(lifted))).collect();
                let reread = tasks.iter().any(|(_, lifted)| {
                    matches!(
                        lifted,
                        TaskLifted::Done { .. } | TaskLifted::NotHeld | TaskLifted::Unconfirmed
                    )
                });
                (LiftSaid::Landed { at_ms, tasks, not_sent }, reread)
            }
            Self::Answer(LiftAnswer::TooOld(_)) => (LiftSaid::TooOld { at_ms }, false),
            Self::Answer(LiftAnswer::RevisionUnread(_)) => {
                (LiftSaid::RevisionUnread { at_ms }, false)
            }
            Self::Answer(LiftAnswer::NotSent(failure)) => {
                let not_this_root = identity::not_this_root(&failure);
                (LiftSaid::NotSent { at_ms, not_this_root }, false)
            }
            Self::Panicked(_) => (LiftSaid::Unconfirmed { at_ms }, true),
            Self::NoThread(error) => (LiftSaid::NoThread { error }, false),
        }
    }

    /// Into the technical log, with its codes: quietly what lifted or found nothing held; the rest
    /// as the problems they are.
    fn log(&self, alias: &str, request: &Request) {
        let prefix = prefix(alias, request);
        let answer = match self {
            Self::Answer(answer) => answer,
            Self::Panicked(message) => {
                let line = format!("{prefix}: panicked, unconfirmed, read again: {message}");
                report::log(THREAD, &line);
                return;
            }
            Self::NoThread(error) => {
                report::log(THREAD, &format!("{prefix}: no thread, not sent: {error}"));
                return;
            }
        };
        match answer {
            LiftAnswer::Sent(sent) => {
                for (task, lifted) in sent {
                    let head = format!("{prefix}, task {task}");
                    match lifted {
                        Lifted::Done { recorded, cause, reason } => {
                            let line = format!(
                                "{head}: lifted ({reason}), held for {cause}, recorded {recorded}"
                            );
                            report::log_quiet(THREAD, &line);
                        }
                        Lifted::NotHeld => {
                            let line = format!(
                                "{head}: no pause holds it (policy_task_pause_not_held), nothing changed"
                            );
                            report::log_quiet(THREAD, &line);
                        }
                        Lifted::Unidentified => {
                            let line = format!(
                                "{head}: refused, the run that held it is not known \
                                 (policy_task_pause_unidentified)"
                            );
                            report::log(THREAD, &line);
                        }
                        Lifted::Refused { failure } => {
                            let line = format!("{head}: refused: {}", failure_line(failure));
                            report::log(THREAD, &line);
                        }
                        Lifted::Unconfirmed { failure } => {
                            let line = format!(
                                "{head}: unconfirmed, read again, not sent again, nor the rest: {}",
                                failure_line(failure)
                            );
                            report::log(THREAD, &line);
                        }
                    }
                }
            }
            LiftAnswer::TooOld(revision) => {
                let line = format!(
                    "{prefix}: the Runtime declares runtime-client {revision}, a lift needs 36: \
                     not sent"
                );
                report::log(THREAD, &line);
            }
            LiftAnswer::RevisionUnread(why) => {
                let line = format!(
                    "{prefix}: the Runtime's runtime-client revision could not be read, not sent: \
                     {why}"
                );
                report::log(THREAD, &line);
            }
            LiftAnswer::NotSent(failure) => {
                report::log(THREAD, &format!("{prefix}: not sent: {}", failure_line(failure)));
            }
        }
    }
}

/// One task's lift, before its words.
fn task_lifted(lifted: Lifted) -> TaskLifted {
    match lifted {
        Lifted::Done { recorded, cause, .. } => {
            TaskLifted::Done { recorded, repeated: cause == REPEATED_FAILURE }
        }
        Lifted::NotHeld => TaskLifted::NotHeld,
        Lifted::Unidentified => TaskLifted::Unidentified,
        Lifted::Refused { failure } => TaskLifted::Refused { codes: refusal_codes(&failure) },
        Lifted::Unconfirmed { .. } => TaskLifted::Unconfirmed,
    }
}

/// A refusal's codes, the host's before the Runtime's.
fn refusal_codes(failure: &ClientFailure) -> Vec<String> {
    let host = failure.host.as_ref().map(|(code, _)| code.clone());
    host.into_iter().chain(failure.runtime_code.clone()).collect()
}

/// The log's words for one press: its ticket, the account, the package and its held tasks.
fn prefix(alias: &str, request: &Request) -> String {
    format!(
        "lift ticket {} of {alias}, package {}, tasks {:?}",
        request.ticket, request.package, request.tasks
    )
}

/// "Release (Checked)" of `package` on the daily task list of the account shown, held: nothing
/// when it cannot be pressed now (`Model::lift_pressed`); else its held tasks are lifted, each
/// once, at once.
pub fn pressed(ui: &Ui, package: &str) {
    let Ok(launcher) = &ui.launcher else {
        return;
    };
    let pressed = ui.model.borrow_mut().lift_pressed(package);
    match pressed {
        Some((alias, request)) => send(ui, launcher.state_root.clone(), &alias, request),
        None => paint::tasks(ui),
    }
}

/// External runners L1 (E4): the key under which a task a finished change of an external runner
/// names as still paused by its own rule (`paused_tasks`) is pressed and said among its account's
/// lifts, beside the daily task list's packages, whose ids have no `/`.
pub fn runner_task_key(task: &str) -> String {
    format!("{PAUSED_TASK_KEY}{task}")
}

/// The start of a key of one held task (`runner_task_key`).
const PAUSED_TASK_KEY: &str = "paused_tasks/";

/// Runtime 0.12.198: the task a key of one held task names (`runner_task_key`), as the daily task
/// list presses one whose package is not known, alone; none for a package's id, which has no `/`.
pub fn paused_task_of_key(key: &str) -> Option<&str> {
    key.strip_prefix(PAUSED_TASK_KEY)
}

/// "Release (Checked)" of one task a finished change of an external runner names as still paused
/// by its own rule (`super::runners`), held: the same lift as a package's, of that task alone, once;
/// nothing while a lift of its account is out or no Runtime is online, which the panel says.
pub fn runner_task_pressed(ui: &Ui, alias: &str, task: &str) {
    let Ok(launcher) = &ui.launcher else {
        return;
    };
    let request = {
        let mut model = ui.model.borrow_mut();
        match model.online_epoch().map(str::to_owned) {
            Some(epoch) => model.lifts_mut().press(alias, &runner_task_key(task), vec![task.to_owned()], epoch),
            None => None,
        }
    };
    match request {
        Some(request) => send(ui, launcher.state_root.clone(), alias, request),
        None => report::log_quiet(THREAD, &format!("a paused task {task} of {alias} pressed while it cannot be: nothing sent")),
    }
    super::runners::paint(ui);
}

/// `request` of `alias`, once, on a thread of its own. A thread the system refuses is its answer
/// at once, in red; a panic on it is an answer as well: with none at all the account's buttons
/// would stay off for good.
fn send(ui: &Ui, root: PathBuf, alias: &str, request: Request) {
    let (worker_alias, worker_request) = (alias.to_owned(), request.clone());
    let spawned = spawn_worker(THREAD, move || {
        let (alias, request) = (worker_alias, worker_request);
        let write = || lift(&root, &alias, &request.tasks);
        let landing = match catch_unwind(AssertUnwindSafe(write)) {
            Ok(answer) => Landing::Answer(answer),
            Err(panic) => Landing::Panicked(panic_message(&*panic)),
        };
        landing.log(&alias, &request);
        report::post(THREAD, move || {
            if let Some(ui) = ui::current() {
                landed(&ui, &alias, request.ticket, landing);
            }
        });
    });
    match spawned {
        Ok(()) => paint::tasks(ui),
        Err(error) => {
            let landing = Landing::NoThread(error.to_string());
            landing.log(alias, &request);
            landed(ui, alias, request.ticket, landing);
        }
    }
}

/// An answer, on the event loop. One whose ticket is no longer the one out, which a restart let go,
/// changes nothing shown: only the log had it. One that may have changed what holds the tasks is a
/// write: the reads begun before it are let go, and read again at once.
fn landed(ui: &Ui, alias: &str, ticket: u64, landing: Landing) {
    let at_ms = paint::now_ms();
    let reread = ui.model.borrow_mut().lifts_mut().settle(alias, ticket, landing, at_ms);
    let Some(reread) = reread else {
        let line = format!(
            "lift ticket {ticket} of {alias}: its answer came after a restart let it go, and \
             counts for nothing"
        );
        report::log_quiet(THREAD, &line);
        ui.paint_log_notes();
        return;
    };
    if reread {
        super::wrote(ui);
    }
    paint::tasks(ui);
    // External runners L1: a task a runner's change named says it under that change too.
    super::runners::paint(ui);
    ui.paint_log_notes();
}

/// A `Status` read online found another owner epoch (`super::live_landed`): every press out of
/// before is let go (`Lifts::restarted`). Painting is the caller's.
pub fn restarted(ui: &Ui) {
    let lines = {
        let mut model = ui.model.borrow_mut();
        let Some(epoch) = model.online_epoch().map(str::to_owned) else {
            return;
        };
        model.lifts_mut().restarted(&epoch)
    };
    for line in &lines {
        report::log_quiet(THREAD, line);
    }
}
