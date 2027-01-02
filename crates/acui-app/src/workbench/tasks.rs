// SPDX-License-Identifier: GPL-3.0-only
//! What an account's daily task list says (UI-3f1), as a pure function of what the reads left: no
//! words and no Slint here, `paint` makes both of a view. Each package's row has a switch (UI-3f2,
//! `SwitchSlot`), as the account's `PackScheduleView` read beside the list leaves it: on while the
//! Runtime schedules the package, which layer decided and until when, and what the last press of
//! it came to (`switch`). A read of the list does not wait for one of its switches, nor the other
//! way round: neither is the same snapshot as the other in any case.
//!
//! The rows are the packages the list's read names and those the view names, each once: a package
//! the view names that no line of the evaluation is of says so (`TaskSaid::NotDecided`), and one
//! the view does not name has no switch, which a grey note says: the configuration on disk and the
//! one running differ, or the Runtime could not read that package, and a row written for it would
//! be a row of a package nothing schedules. A package the view decides by the account's own rows
//! without naming what is below them has none either (`pack::offered`).
//!
//! A row is a task package. Which packages an account has is read off its own evaluation: each
//! task of it decides for every instance it matches, so each package the Runtime can schedule on
//! the account has a row, and so has the one it runs now. Which package a task runs is the one
//! thing a candidate does not say until SS-7: `package_of` says it, from the `task_ids` of the
//! `packs` answer the names come from, and is the one place that does. A task it finds no package
//! for is listed under the account itself, by its task id; the Runtime's own reading task by
//! words of its own.
//!
//! What a row says is the first of these that holds: `Status` says the account runs the package,
//! for the scheduler or not; the task selected for the account is one of the package's, and then
//! where that dispatch stands, never why; else the package's first candidate row in the Runtime's
//! own order (`ReasonClass`), with the other sentences of its tasks after it, each once. That
//! order is the Runtime's (due rows first, then by wake), not a reason of the package's: nothing
//! says one task ranks after another. No count and no number of the scheduler's is in a view, a
//! code only for the log, and a task id only under the account itself.
//!
//! The rows keep one order, so that a read every 15 seconds moves none: by the groups and the
//! order of the display part of the game root's `pack-catalog.json` (`ui.json` before Runtime
//! 0.12.68), the one the Lab's `packs` answers under `ui`, the rest after them under "other";
//! without the file, by name.

use std::collections::BTreeMap;

use acui_source::workbench::lift::{self as pause_lift, HeldTasks};
use acui_source::workbench::pack::{self, PackState, PackStates};
use acui_source::workbench::takeover::Takeover;
use acui_source::workbench::{
    ActivityKind, DispatchStage, InstanceLive, RecordNotes, TaskRow, TasksEntry, TasksRead,
};
use acui_source::ClientFailure;

use super::card::{Down, Line, ReasonClass};
use super::lift::{runner_task_key, LiftSaid, LiftsNow};
use super::switch::SwitchSaid;
use super::tools::{NameTable, PackTable, PackUi};
use crate::strings::Language;

/// The Runtime's own task of reading an account's data (`_fact_refresh`, a reserved task id).
const FACT_REFRESH: &str = "_fact_refresh";
/// The reason of a task a failure holds paused, which a held task the Runtime's own list names
/// without a candidate row of it says (the card's and the list's `Suspended`).
const TASK_PAUSED: &str = pause_lift::TASK_PAUSED;
/// How a read of the list is refused when its answer is larger than one frame, and when the
/// Runtime has no such account.
const TOO_LARGE: &str = "runtime_schedule_explanation_too_large_for_frame";
const INSTANCE_UNKNOWN: &str = "instance_unknown";
// The most other sentences under a row's, `tasks_also_most` of the settings file (`acui_model::tuning`,
// two unless it says otherwise); more are said to be more, never how many.

/// What the list shows now: why no row does, or its rows.
pub enum TasksView {
    /// No Runtime answers now.
    Down(Down),
    NoAccount,
    /// The list shows anew, of another account or another owner epoch: no answer yet.
    Reading,
    Unreadable(Unreadable),
    /// The Runtime has not evaluated since it started.
    NotEvaluated,
    /// Its latest evaluation decided nothing for the account.
    NotInTable,
    Listed(TaskList),
}

/// Why the list cannot be read now: no row of an earlier answer stands in for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// The read failed, panicked or has no thread, or nothing new came for too long.
    Failed,
    /// The answer would not fit in one frame.
    TooLarge,
    /// The Runtime has no such account.
    UnknownInstance,
}

/// One answer's list.
pub struct TaskList {
    pub takeover: Option<Takeover>,
    /// The account's pause or fence, as its card says it: none of its tasks starts meanwhile.
    pub held: Option<Line>,
    /// When the evaluation the rows are of ran, in unix ms.
    pub evaluated_at: u64,
    /// The `packs` answer gave no names: every task is under the account itself.
    pub names_unreadable: bool,
    /// The Runtime counted more candidate rows than it answered.
    pub cut_short: bool,
    pub groups: Vec<PackGroup>,
    /// The tasks no package was found for, first the selected one's.
    pub unmatched: Vec<TaskLine>,
    /// Whether their line is open.
    pub fold_open: bool,
    /// What the list says of its switches above the rows.
    pub switches: SwitchesNote,
    /// The rows are those kept from before the list followed another account, and a read of
    /// them is out: the list says it is refreshing.
    pub refreshing: bool,
    /// Runtime 0.12.198: what the list says above its rows of the Runtime's own list of held tasks
    /// (`runtime-client` 45), while it read one that holds any.
    pub paused: Option<PausedNote>,
}

/// Runtime 0.12.198: the note above the rows while the Runtime's own list of held tasks holds any:
/// after a package changed, a held row stays until its task runs to a success or a failure once
/// more (75bcaa34 `contracts/policy-suspension.md:1826-1830`); and, where the Runtime held back rows
/// past its bound, how many it listed (`listed`) of how many (`total`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PausedNote {
    pub cut: Option<(usize, u32)>,
}

/// What the list says of its switches above its rows (UI-3f2), by what their read left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchesNote {
    /// No answer of this account and epoch yet: nothing.
    Reading,
    /// Read: what a switch turned off does, and what one never set does.
    Read,
    /// This Runtime has none: every task goes by its standard pack's rules.
    Unsupported,
    /// They cannot be read now, or nothing new of them came for too long: in amber, and no switch
    /// is drawn.
    Unreadable,
}

/// The packages of one group, in the list's order.
pub struct PackGroup {
    pub title: GroupTitle,
    pub rows: Vec<PackRow>,
}

/// A group's title: none when no package has an entry of the display part of its game root's
/// `pack-catalog.json` (`ui.json` before Runtime 0.12.68), the one the Lab's `packs` answers under
/// `ui`, which groups nothing; one of that part's groups, by its game and its id; or the packages
/// no group holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupTitle {
    None,
    Group { game: String, id: String },
    Other,
}

/// One package.
pub struct PackRow {
    pub package_id: String,
    pub said: TaskSaid,
    /// The other sentences of its tasks, each once and none its own, in the Runtime's order: at
    /// most `tasks_also_most`, and whether there were more.
    pub also: Vec<TaskSaid>,
    pub more: bool,
    /// What the instance's goal records did to its candidates (Runtime 0.12.95), from their
    /// reasons; none without candidate rows.
    pub records: RecordNotes,
    /// The Runtime derives it irreversible.
    pub irreversible: bool,
    /// Its entry of the display part of its game root's `pack-catalog.json` (`ui.json` before
    /// Runtime 0.12.68), the one the Lab's `packs` answers under `ui`, names a risk word.
    pub risky: bool,
    pub switch: SwitchSlot,
    /// "Release (Checked)" of its held tasks.
    pub lift: LiftSlot,
}

/// A row's "Release (Checked)" (Runtime 0.12.183): the package's tasks a failure holds paused, by
/// their candidate rows' reason (`policy_task_paused`), the Runtime's own reading task never; the
/// button shows while there is one, but not while the list's evaluation is from before an answer
/// that lifted one or found one held no more (`LiftSaid::stale_before`). It can be pressed but
/// while a press of the account is out. What its last press came to shows either way. `count`:
/// how many held tasks a press releases, which the button says when it is more than one.
///
/// Runtime 0.12.198, of a Runtime that declares `runtime-client` 45: the held tasks are those of
/// the Runtime's own list (`TasksRead::paused`), which holds a task whatever gate stands in front
/// of it, so a package whose candidates another gate holds shows its held tasks too; `gone`: how
/// many of them the catalog in use no longer has, which no press releases and the row says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftSlot {
    pub shown: bool,
    pub count: usize,
    pub gone: usize,
    pub enabled: bool,
    pub said: Option<LiftSaid>,
}

/// A row's switch (UI-3f2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchSlot {
    /// No view of this account and epoch now: the list's note says why.
    Hidden,
    /// No switch, and a grey note that this package is not switched on its own here: the view
    /// does not name it (`listed` false), or decides it by the account's own rows without naming
    /// what is below them. The log hears of each once (`paint`).
    NotHere { listed: bool },
    Offered(PackSwitch),
}

/// A switch drawn: the package as the view said it; whether it can be pressed, which none of the
/// account's can while a press of one is out or its answer waits for a read of them; and what its
/// last press came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSwitch {
    pub state: PackState,
    pub enabled: bool,
    pub said: Option<SwitchSaid>,
}

/// A task under the account itself: by its id, or the Runtime's reading task by words. Runtime
/// 0.12.198: a held task of the Runtime's own list whose package is not known (one renamed since,
/// held under its old id, or one gone from the catalog) has its own "Release (Checked)" here, a
/// press of it named by its key (`runner_task_key`).
pub struct TaskLine {
    pub task: TaskName,
    pub said: TaskSaid,
    pub lift: Option<(String, LiftSlot)>,
}

pub enum TaskName {
    Id(String),
    FactRefresh,
}

/// What a row says of why its package runs or does not run now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskSaid {
    /// The account runs it for the scheduler, or not.
    Running,
    RunningDirect,
    /// Selected, and its dispatch is under way; while a pause holds, it does not start.
    Scheduled { paused: bool },
    /// Selected, and its dispatch is over: it ran, a person stopped it (UI-3e3), or it did not
    /// start. The dispatch's stage does not tell them apart.
    Completed,
    Rejected,
    /// A candidate row's reason: `why` its code with the value that chose its words, for the
    /// log of an `Unlisted` one, and `wake` the row's own; none on an other sentence.
    Reason { class: ReasonClass, why: String, wake: Option<u64> },
    /// The switches' view names the package, and no line of this round's evaluation is of it: so
    /// mostly when the names cannot be read, and its tasks are all under the account itself.
    NotDecided,
}

/// What the list's read left for the account shown: no answer of this account and epoch yet,
/// a failure (none when the read cannot even be had), or the answer.
#[derive(Clone, Copy)]
pub enum TasksNow<'a> {
    Reading,
    Failed(Option<&'a ClientFailure>),
    Read(&'a TasksRead),
}

/// What the switches' read left for the account shown (UI-3f2): no answer of this account and
/// epoch yet; a Runtime that has none; one that cannot be read now; or the packages' states, as of
/// a view that named the version of the account's own scope, whether the switches can be pressed
/// now, and what each package's last press came to, by package id.
#[derive(Clone, Copy)]
pub enum SwitchesNow<'a> {
    Reading,
    Unsupported,
    Unreadable,
    Read {
        states: &'a PackStates,
        enabled: bool,
        said: Option<&'a BTreeMap<String, SwitchSaid>>,
    },
}

/// What the list is made of: the account as the newest `Status` lists it, whether a pause holds
/// it, its state above the rows (`held`), its read, the names and the packages' table of the
/// newest `packs` answer while it gave them, whether its line of tasks without a package is open,
/// the language whose names order the rows that no display part orders (of a game root's
/// `pack-catalog.json`, `ui.json` before Runtime 0.12.68: the one the Lab's `packs` answers under
/// `ui`), and its switches.
pub struct Listing<'a> {
    pub instance: &'a InstanceLive,
    pub paused: bool,
    pub held: Option<Line>,
    pub read: TasksNow<'a>,
    pub names: Option<&'a NameTable>,
    pub packs: Option<&'a PackTable>,
    pub names_unreadable: bool,
    pub fold_open: bool,
    pub language: Language,
    pub switches: SwitchesNow<'a>,
    /// Its read is one kept from before (`TaskList::refreshing`).
    pub refreshing: bool,
    /// The account's lifts of held tasks.
    pub lifts: LiftsNow<'a>,
}

/// The package `task` runs, by the installation rows of the newest `packs` answer: the one place
/// a task is put to a package. SS-7 gives every candidate its own, and then only this changes.
pub fn package_of<'a>(packs: Option<&'a PackTable>, task: &str) -> Option<&'a str> {
    packs?.package_of(task)
}

/// What of a card's lines goes above the rows: its main line when that is the account's pause
/// or fence, else a pause it says in its small print (the global one, over a task finishing).
pub fn held(main: Line, notes: Vec<Line>) -> Option<Line> {
    match main {
        Line::Draining { .. }
        | Line::HandingBack { .. }
        | Line::Paused { .. }
        | Line::AwaitingPerson { .. }
        | Line::Recovering => Some(main),
        _ => notes.into_iter().find(|line| matches!(line, Line::Paused { .. })),
    }
}

/// The list as its read leaves it.
pub fn view(listing: Listing<'_>) -> TasksView {
    let read = match listing.read {
        TasksNow::Reading => return TasksView::Reading,
        TasksNow::Failed(failure) => return TasksView::Unreadable(unreadable(failure)),
        TasksNow::Read(read) => read,
    };
    let Some(evaluated_at) = read.evaluated_at else {
        return TasksView::NotEvaluated;
    };
    let Some(entry) = &read.entry else {
        return TasksView::NotInTable;
    };
    // Runtime 0.12.198: the Runtime's own list of held tasks, by package, where it was read.
    let held = read.paused.as_ref().map(|paused| {
        pause_lift::held_tasks(paused, |task| package_of(listing.packs, task).map(str::to_owned))
    });
    let paused = read.paused.as_ref().filter(|paused| paused.total > 0).map(|paused| PausedNote {
        cut: paused.cut().then_some((paused.rows.len(), paused.total)),
    });
    let (rows, unmatched) = pack_rows(&listing, entry, evaluated_at, held.as_ref());
    let switches = match listing.switches {
        SwitchesNow::Reading => SwitchesNote::Reading,
        SwitchesNow::Unsupported => SwitchesNote::Unsupported,
        SwitchesNow::Unreadable => SwitchesNote::Unreadable,
        SwitchesNow::Read { .. } => SwitchesNote::Read,
    };
    TasksView::Listed(TaskList {
        takeover: listing.instance.takeover,
        held: listing.held,
        evaluated_at,
        names_unreadable: listing.names_unreadable,
        cut_short: entry.cut_short,
        groups: grouped(rows, listing.packs, listing.names, listing.language),
        unmatched,
        fold_open: listing.fold_open,
        switches,
        refreshing: listing.refreshing,
        paused,
    })
}

/// A failure's own words where it has them.
fn unreadable(failure: Option<&ClientFailure>) -> Unreadable {
    let Some(failure) = failure else {
        return Unreadable::Failed;
    };
    if failure.host.as_ref().is_some_and(|(code, _)| code == TOO_LARGE) {
        Unreadable::TooLarge
    } else if failure.runtime_code.as_deref() == Some(INSTANCE_UNKNOWN) {
        Unreadable::UnknownInstance
    } else {
        Unreadable::Failed
    }
}

/// The packages' rows, in the order each first comes (the package run now, the selected task's,
/// the candidates', then those only the switches' view names, then those only a held task names),
/// and the tasks no package was found for; each row's lift as of the evaluation at
/// `evaluated_at`, by the Runtime's own list of held tasks where it was read (`held`), else by
/// the candidates' reasons.
fn pack_rows(
    listing: &Listing<'_>,
    entry: &TasksEntry,
    evaluated_at: u64,
    held: Option<&HeldTasks>,
) -> (Vec<PackRow>, Vec<TaskLine>) {
    let packs = listing.packs;
    // By package, its candidate rows in the Runtime's order.
    let mut found: Vec<(String, Vec<&TaskRow>)> = Vec::new();
    let mut unmatched = Vec::new();
    let running: Option<(&str, TaskSaid)> =
        listing.instance.activity.as_ref().and_then(|activity| {
            let said = match activity.kind {
                ActivityKind::PolicyRun => TaskSaid::Running,
                ActivityKind::DirectRun => TaskSaid::RunningDirect,
                _ => return None,
            };
            Some((activity.package_id.as_deref()?, said))
        });
    if let Some(package) = running.as_ref().map(|(package, _)| *package) {
        place(&mut found, package);
    }
    let selected: Option<(Option<&str>, TaskSaid)> = entry.selected.as_ref().map(|selected| {
        let said = stage_said(selected.stage, listing.paused);
        match package_of(packs, &selected.task_id) {
            Some(package) => (Some(package), said),
            None => {
                let task = task_name(&selected.task_id);
                unmatched.push(TaskLine { task, said: said.clone(), lift: None });
                (None, said)
            }
        }
    });
    if let Some(package) = selected.as_ref().and_then(|(package, _)| *package) {
        place(&mut found, package);
    }
    for row in &entry.rows {
        match package_of(packs, &row.task_id) {
            Some(package) => {
                let at = place(&mut found, package);
                found[at].1.push(row);
            }
            None => {
                let task = task_name(&row.task_id);
                unmatched.push(TaskLine { task, said: reason_said(row), lift: None });
            }
        }
    }
    if let SwitchesNow::Read { states, .. } = listing.switches {
        for state in &states.packages {
            place(&mut found, &state.package_id);
        }
    }
    // Runtime 0.12.198: a package whose held tasks another gate keeps from the candidates has a
    // row all the same; a held task whose package is not known stands under the account itself.
    if let Some(held) = held {
        for package in held.packages.keys() {
            place(&mut found, package);
        }
        for task in &held.unplaced {
            let lift = held_alone(listing.lifts, task, evaluated_at, listing.refreshing);
            let line = unmatched
                .iter_mut()
                .find(|line| matches!(&line.task, TaskName::Id(id) if *id == task.task_id));
            match line {
                Some(line) => line.lift = Some(lift),
                None => unmatched.push(TaskLine {
                    task: task_name(&task.task_id),
                    said: held_said(),
                    lift: Some(lift),
                }),
            }
        }
    }
    let rows = found
        .into_iter()
        .map(|(package, tasks)| {
            let running = running
                .as_ref()
                .filter(|(of, _)| *of == package.as_str())
                .map(|(_, said)| said);
            let chosen = selected
                .as_ref()
                .filter(|(of, _)| *of == Some(package.as_str()))
                .map(|(_, said)| said);
            let records = RecordNotes::of(&tasks);
            let held_here = held.and_then(|held| held.packages.get(&package));
            let (said, also, more) = match running.or(chosen) {
                Some(said) => (said.clone(), Vec::new(), false),
                // Only the Runtime's own list of held tasks names it: another gate holds its
                // candidates, and a task of it is held besides.
                None if tasks.is_empty() && held_here.is_some_and(|of| !of.offered.is_empty()) => {
                    (held_said(), Vec::new(), false)
                }
                // Only the switches' view names it.
                None if tasks.is_empty() => (TaskSaid::NotDecided, Vec::new(), false),
                None => reasons(&tasks),
            };
            let facts = packs.and_then(|packs| packs.pack(&package));
            let switch = switch_slot(listing.switches, &package);
            let lift = match held {
                Some(_) => held_slot(listing.lifts, &package, held_here, evaluated_at, listing.refreshing),
                None => lift_slot(listing.lifts, &package, &tasks, evaluated_at, listing.refreshing),
            };
            PackRow {
                irreversible: facts.is_some_and(|facts| facts.irreversible),
                risky: facts.and_then(|facts| facts.ui.as_ref()).is_some_and(|ui| ui.risky),
                package_id: package,
                said,
                also,
                more,
                records,
                switch,
                lift,
            }
        })
        .collect();
    (rows, unmatched)
}

/// The switch of `package`'s row, by what the switches' read left: none drawn while there is no
/// view, none either, with a note, while the view does not name the package or names no layer
/// below the account's own rows that decide it (`pack::offered`); else as the view says it.
fn switch_slot(switches: SwitchesNow<'_>, package: &str) -> SwitchSlot {
    let SwitchesNow::Read { states, enabled, said } = switches else {
        return SwitchSlot::Hidden;
    };
    match states.packages.iter().find(|state| state.package_id == package) {
        None => SwitchSlot::NotHere { listed: false },
        Some(state) if !pack::offered(state) => SwitchSlot::NotHere { listed: true },
        Some(state) => SwitchSlot::Offered(PackSwitch {
            state: state.clone(),
            enabled,
            said: said.and_then(|said| said.get(package)).cloned(),
        }),
    }
}

/// The lift of `package`'s row, whose candidate rows are `tasks`, as of the evaluation at
/// `evaluated_at` ([`LiftSlot`]).
/// While the list is one kept from before (`refreshing`), it cannot be pressed.
fn lift_slot(
    lifts: LiftsNow<'_>,
    package: &str,
    tasks: &[&TaskRow],
    evaluated_at: u64,
    refreshing: bool,
) -> LiftSlot {
    let said = lifts.said.and_then(|said| said.get(package)).cloned();
    let count = tasks.iter().filter(|row| pause_lift::offered(&row.task_id, &row.why)).count();
    let stale = said.as_ref().is_some_and(|said| said.stale_before(evaluated_at));
    LiftSlot { shown: count > 0 && !stale, count, gone: 0, enabled: !lifts.busy && !refreshing, said }
}

/// Runtime 0.12.198: the lift of `package`'s row by the Runtime's own list of held tasks, its tasks
/// there `held` ([`LiftSlot`]): the button for those the catalog in use still has, and how many it
/// no longer has.
fn held_slot(
    lifts: LiftsNow<'_>,
    package: &str,
    held: Option<&pause_lift::PackageHeld>,
    evaluated_at: u64,
    refreshing: bool,
) -> LiftSlot {
    let said = lifts.said.and_then(|said| said.get(package)).cloned();
    let (count, gone) = held.map_or((0, 0), |held| (held.offered.len(), held.gone));
    let stale = said.as_ref().is_some_and(|said| said.stale_before(evaluated_at));
    LiftSlot { shown: count > 0 && !stale, count, gone, enabled: !lifts.busy && !refreshing, said }
}

/// Runtime 0.12.198: the lift of a held task whose package is not known, alone, named by its key
/// (`runner_task_key`): offered while the catalog in use has it, said to be gone from it otherwise.
fn held_alone(
    lifts: LiftsNow<'_>,
    task: &pause_lift::UnplacedHeld,
    evaluated_at: u64,
    refreshing: bool,
) -> (String, LiftSlot) {
    let key = runner_task_key(&task.task_id);
    let said = lifts.said.and_then(|said| said.get(&key)).cloned();
    let stale = said.as_ref().is_some_and(|said| said.stale_before(evaluated_at));
    let (count, gone) = if task.in_catalog { (1, 0) } else { (0, 1) };
    let slot = LiftSlot {
        shown: count > 0 && !stale,
        count,
        gone,
        enabled: !lifts.busy && !refreshing,
        said,
    };
    (key, slot)
}

/// What a held task with no candidate row of it says: held paused, as a candidate of it would.
fn held_said() -> TaskSaid {
    TaskSaid::Reason {
        class: ReasonClass::of(TASK_PAUSED, None, None),
        why: TASK_PAUSED.to_owned(),
        wake: None,
    }
}

/// Where `package` is in `found`, put at its end the first time.
fn place(found: &mut Vec<(String, Vec<&TaskRow>)>, package: &str) -> usize {
    if let Some(at) = found.iter().position(|(seen, _)| seen == package) {
        return at;
    }
    found.push((package.to_owned(), Vec::new()));
    found.len() - 1
}

/// A selected task's dispatch, as it stands: under way, or over.
fn stage_said(stage: DispatchStage, paused: bool) -> TaskSaid {
    match stage {
        DispatchStage::Pending | DispatchStage::Intent | DispatchStage::Admitted => {
            TaskSaid::Scheduled { paused }
        }
        DispatchStage::Completed => TaskSaid::Completed,
        DispatchStage::Rejected => TaskSaid::Rejected,
    }
}

fn task_name(task: &str) -> TaskName {
    if task == FACT_REFRESH {
        TaskName::FactRefresh
    } else {
        TaskName::Id(task.to_owned())
    }
}

fn reason_said(row: &TaskRow) -> TaskSaid {
    let (gap, hold) = (row.gap.as_deref(), row.hold.as_deref());
    TaskSaid::Reason {
        class: ReasonClass::of(&row.why, gap, hold),
        why: super::card::reason_logged(&row.why, gap, hold),
        wake: row.wake,
    }
}

/// A package's sentence from its candidate rows: its first one's, with its wake; then each other
/// sentence of them once, without a wake, at most `tasks_also_most`, and whether there were more.
fn reasons(tasks: &[&TaskRow]) -> (TaskSaid, Vec<TaskSaid>, bool) {
    let Some((first, rest)) = tasks.split_first() else {
        // Not reached: a package has a row only for a task of its own.
        let said =
            TaskSaid::Reason { class: ReasonClass::Unlisted, why: String::new(), wake: None };
        return (said, Vec::new(), false);
    };
    let said = reason_said(first);
    let class_of = |said: &TaskSaid| match said {
        TaskSaid::Reason { class, .. } => Some(*class),
        _ => None,
    };
    let mut also: Vec<TaskSaid> = Vec::new();
    let mut more = false;
    for row in rest {
        let TaskSaid::Reason { class, why, .. } = reason_said(row) else {
            continue;
        };
        let seen = Some(class) == class_of(&said)
            || also.iter().any(|other| class_of(other) == Some(class));
        if seen {
            continue;
        }
        if also.len() == acui_model::tuning::get().tasks_also_most() {
            more = true;
            break;
        }
        also.push(TaskSaid::Reason { class, why, wake: None });
    }
    (said, also, more)
}

/// The rows in their groups. With no package of an entry of the display part of a game root's
/// `pack-catalog.json` (`ui.json` before Runtime 0.12.68), the one the Lab's `packs` answers under
/// `ui`, one group without a title, by name; else by that part's groups and order, and after them
/// under "other" the packages no group holds, those of no entry last, by name.
fn grouped(
    rows: Vec<PackRow>,
    packs: Option<&PackTable>,
    names: Option<&NameTable>,
    language: Language,
) -> Vec<PackGroup> {
    let mut rows = rows;
    let listed = |row: &PackRow| entry_of(packs, &row.package_id).is_some();
    let name = |row: &PackRow| {
        let title = names.and_then(|names| names.title(&row.package_id, language.outcome_tongue()));
        title.unwrap_or(row.package_id.as_str()).to_owned()
    };
    if !rows.iter().any(listed) {
        rows.sort_by_cached_key(name);
        return vec![PackGroup { title: GroupTitle::None, rows }];
    }
    rows.sort_by_cached_key(|row| {
        let (group, order) = rank(packs, &row.package_id);
        (group.is_none(), group, order, name(row))
    });
    let mut groups: Vec<PackGroup> = Vec::new();
    for row in rows {
        let ranked = rank(packs, &row.package_id).0.is_some();
        let title = match entry_of(packs, &row.package_id) {
            Some(ui) if ranked => GroupTitle::Group {
                game: ui.game.clone(),
                id: ui.group.clone().unwrap_or_default(),
            },
            Some(_) | None => GroupTitle::Other,
        };
        match groups.last_mut() {
            Some(group) if group.title == title => group.rows.push(row),
            _ => groups.push(PackGroup { title, rows: vec![row] }),
        }
    }
    groups
}

/// `package`'s entry of the display part of its game root's `pack-catalog.json` (`ui.json` before
/// Runtime 0.12.68), the one the Lab's `packs` answers under `ui`, when the table has one.
fn entry_of<'a>(packs: Option<&'a PackTable>, package: &str) -> Option<&'a PackUi> {
    packs?.pack(package)?.ui.as_ref()
}

/// Where `package`'s group stands among its game's, `None` for none of the file's; and its own
/// place in the file, after every entry when it has none.
fn rank(packs: Option<&PackTable>, package: &str) -> (Option<usize>, usize) {
    let Some(ui) = entry_of(packs, package) else {
        return (None, usize::MAX);
    };
    let group = ui.group.as_deref().and_then(|group| packs?.group_rank(&ui.game, group));
    (group, ui.order)
}
