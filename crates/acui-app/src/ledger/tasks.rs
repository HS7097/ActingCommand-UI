// SPDX-License-Identifier: GPL-3.0-only
//! The ledger window's task box (Workflow #512): online, with one instance picked in the port
//! box, the tasks of that instance, so that the view shows the runs of the one picked, every run
//! of it, one after another, as far as the view reads. The pick goes into the query as its policy
//! task prefix (`Filters::policy_task`), which the Runtime judges in the page selection every
//! reader of a view page shares (Runtime 0bd80623 `crates/ledger/src/global/history.rs:113-121`):
//! a record of a scheduled run whose task id starts with it is kept; a run started by hand, and a
//! record of no run, never.
//!
//! The list is the instance's task list as the workbench reads it (`ReadLane::read_tasks`, the
//! one instance's `ScheduleExplanation` with its candidate rows): the task selected for it, then
//! its candidate rows, in the Runtime's order, each once, named as the account's task list names
//! them. A task the instance no longer schedules is not on it, though its runs stay in the ledger.
//! It is read on a thread of its own, `acui-ledger-tasks`, on a connection made for it, once per
//! pick of the instance: a pick in the port box reads it again, after a failed read too.
//!
//! A Runtime that declares a `runtime-client` revision below 20 cannot decode a query that
//! carries the prefix: it ends the connection without a receipt (Runtime 0bd80623
//! `contracts/component-interfaces.md:181`). So before the list is read, the revision the
//! installed Runtime declares is read from its build manifest
//! (`acui_source::runtime_client_revision`); below 20 the box says so and offers nothing, and a
//! declaration that cannot be read is said too, its reason in the technical log.

use std::iter;
use std::path::Path;

use acui_source::workbench::{ReadLane, TasksRead};
use acui_source::{runtime_client_revision, ClientFailure, POLICY_TASK_PREFIX_REVISION};
use slint::SharedString;

use crate::ledger::paint::models;
use crate::ledger::state::{box_pick, LedgerState, PortChoice, PortMap};
use crate::ledger::{find, LedgerHandle};
use crate::strings::{fill, Labels};
use crate::ui::{self, Ui};
use crate::workbench::paint::row_task_name;
use crate::{launcher, report, LedgerWindow};

// The read's io timeout is that of the workbench's slow lane, which reads the same list:
// `io_slow_seconds` of the settings file (`acui_model::tuning`).

/// What the box holds for the instance picked online, and what its items pick as painted.
#[derive(Default)]
pub struct TaskBox {
    list: TaskList,
    /// The items as painted, and the task each item after the first one picks.
    options: Vec<SharedString>,
    choices: Vec<String>,
}

/// The list of the instance it is read for, by that instance's alias.
#[derive(Default)]
enum TaskList {
    /// No instance picked online: the box says to pick one (offline: that it takes no task).
    #[default]
    Unasked,
    /// Asked of `acui-ledger-tasks`, not answered yet.
    Reading { alias: String },
    /// Answered, or no thread to ask it on.
    Found { alias: String, found: Found },
}

/// What the read of a list found.
enum Found {
    /// The instance's tasks, each once; `cut_short`: the Runtime counted more candidate rows
    /// than it answered.
    Tasks { ids: Vec<String>, cut_short: bool },
    /// The Runtime declares this revision, below 20: it takes no task.
    TooOld(u64),
    /// Its declaration cannot be read: why.
    Undeclared(String),
    /// The read failed.
    Failed(ClientFailure),
    /// The system gave no thread for the read: its words.
    NoThread(String),
}

impl TaskList {
    fn alias(&self) -> Option<&str> {
        match self {
            Self::Unasked => None,
            Self::Reading { alias } | Self::Found { alias, .. } => Some(alias.as_str()),
        }
    }
}

/// The alias of the instance picked online, whose tasks the box lists; `None` while no instance
/// is picked, offline, and before the face opens.
pub fn wanted(state: &LedgerState) -> Option<String> {
    let model = state.model.as_ref()?;
    let Some(PortChoice::Instance(id)) = box_pick(&model.filters) else {
        return None;
    };
    state.port_map.alias_of(&id)
}

/// Puts the list in step with the instance picked (`wanted`): none picked, no list; one picked
/// that the list is not of, its read asked for.
pub fn sync(ledger: &LedgerHandle, wanted: Option<String>) {
    let mut tasks = ledger.tasks.borrow_mut();
    let Some(alias) = wanted else {
        tasks.list = TaskList::Unasked;
        return;
    };
    if tasks.list.alias() != Some(alias.as_str()) {
        tasks.list = read(ledger, alias);
    }
}

/// A pick in the port box: the list is read anew at the next paint.
pub fn forget(ledger: &LedgerHandle) {
    ledger.tasks.borrow_mut().list = TaskList::Unasked;
}

/// The task the item `name` picks, against the items as painted: `None` for the first, and for
/// any name not on the list.
pub fn choice(ledger: &LedgerHandle, name: &str) -> Option<String> {
    let tasks = ledger.tasks.borrow();
    let index = tasks.options.iter().position(|option| option.as_str() == name)?;
    tasks.choices.get(index.checked_sub(1)?).cloned()
}

/// The read of `alias`'s list on `acui-ledger-tasks`; with no thread for it, the list says so
/// and the log keeps the system's words.
fn read(ledger: &LedgerHandle, alias: String) -> TaskList {
    let (root, id, asked) = (ledger.open.state_root.clone(), ledger.id, alias.clone());
    let sent = launcher::spawn_worker("acui-ledger-tasks", move || {
        let found = found(&root, &asked);
        report::post("acui-ledger-tasks", move || settled(id, asked, found));
    });
    match sent {
        Ok(()) => TaskList::Reading { alias },
        Err(error) => {
            let text = format!("ledger window {}, instance {alias}: no thread: {error}", ledger.id);
            report::log("acui-ledger-tasks", &text);
            TaskList::Found { alias, found: Found::NoThread(error.to_string()) }
        }
    }
}

/// What the read of `alias`'s list finds, on the reading thread: the revision the Runtime
/// declares first, then, when it takes a task, the list, on a connection made for it.
fn found(root: &Path, alias: &str) -> Found {
    match runtime_client_revision() {
        Err(why) => Found::Undeclared(why),
        Ok(revision) if revision < POLICY_TASK_PREFIX_REVISION => Found::TooOld(revision),
        Ok(_) => match ReadLane::new(root, acui_model::tuning::get().io_slow()).read_tasks(alias) {
            Ok(read) => listed(&read),
            Err(failure) => Found::Failed(failure),
        },
    }
}

/// The tasks a read lists: the one selected for the instance, then its candidate rows, each once,
/// in the Runtime's order. An instance the latest evaluation decided nothing for has none.
fn listed(read: &TasksRead) -> Found {
    let Some(entry) = &read.entry else {
        return Found::Tasks { ids: Vec::new(), cut_short: false };
    };
    let selected = entry.selected.iter().map(|selected| &selected.task_id);
    let mut ids: Vec<String> = Vec::new();
    for task in selected.chain(entry.rows.iter().map(|row| &row.task_id)) {
        if !ids.contains(task) {
            ids.push(task.clone());
        }
    }
    Found::Tasks { ids, cut_short: entry.cut_short }
}

/// The answer, on the event loop: a failure to the technical log, whatever became of the window;
/// kept, and the window painted again, while the list still waits for that instance's. A window
/// closed meanwhile, or one whose pick moved on, keeps nothing.
fn settled(id: u64, alias: String, found: Found) {
    log_found(id, &alias, &found);
    let (Some(ledger), Some(ui)) = (find(id), ui::current()) else {
        return;
    };
    if ledger.is_closed() {
        return;
    }
    {
        let mut tasks = ledger.tasks.borrow_mut();
        if !matches!(&tasks.list, TaskList::Reading { alias: asked } if *asked == alias) {
            return;
        }
        tasks.list = TaskList::Found { alias, found };
    }
    ledger.refresh(&ui);
}

/// A read that failed, or a declaration that could not be read, for the technical log.
fn log_found(id: u64, alias: &str, found: &Found) {
    let said = match found {
        Found::Undeclared(why) => format!("the Runtime's runtime-client revision is not read: {why}"),
        Found::Failed(failure) => {
            let mut text = format!("the task list is not read: {} {}", failure.code, failure.operation);
            if let Some(runtime_code) = &failure.runtime_code {
                text.push_str(&format!(", Runtime {runtime_code}"));
            }
            if let Some((host_code, operation)) = &failure.host {
                text.push_str(&format!(", host {host_code} {operation}"));
            }
            text
        }
        Found::Tasks { .. } | Found::TooOld(_) | Found::NoThread(_) => return,
    };
    report::log("acui-ledger-tasks", &format!("ledger window {id}, instance {alias}: {said}"));
}

/// The box as the list stands, in the language shown. It is always there beside the instance box
/// (Workflow #509): while no instance is picked online, one greyed item says to pick one, or,
/// offline, that the offline face takes no task; with nothing to pick, one item that says why, and
/// disabled; else every task first, then each
/// task by its name in the account's task list, with its id beside it where two share a name. A
/// task picked that the list does not hold stays on it, so the box never shows another task than
/// the one the view is narrowed to.
pub fn paint(
    window: &LedgerWindow,
    ledger: &LedgerHandle,
    ui: &Ui,
    labels: &Labels,
    state: &LedgerState,
) {
    let picked = state.model.as_ref().and_then(|model| model.filters.policy_task.clone());
    let mut held = ledger.tasks.borrow_mut();
    let tasks = &mut *held;
    let (mut ids, cut_short, why) = match &tasks.list {
        TaskList::Unasked => {
            let why = match state.port_map {
                PortMap::Read(_) => labels.tasks_offline,
                _ => labels.tasks_pick_instance,
            };
            let options = vec![SharedString::from(why)];
            window.set_task_enabled(false);
            window.set_task_options(models(options.clone()));
            window.set_task_index(0);
            tasks.options = options;
            tasks.choices.clear();
            return;
        }
        // The Daily Tasks tab's words for the same read.
        TaskList::Reading { .. } => (Vec::new(), false, labels.tasks_reading.to_owned()),
        TaskList::Found { found, .. } => match found {
            Found::Tasks { ids, cut_short } => (ids.clone(), *cut_short, labels.tasks_none.to_owned()),
            Found::TooOld(revision) => {
                (Vec::new(), false, fill(labels.tasks_runtime_too_old, &[&revision.to_string()]))
            }
            Found::Undeclared(_) => (Vec::new(), false, labels.tasks_undeclared.to_owned()),
            Found::Failed(failure) => {
                let code = failure.runtime_code.as_deref().unwrap_or(failure.code);
                (Vec::new(), false, fill(labels.tasks_unread, &[code]))
            }
            Found::NoThread(error) => {
                (Vec::new(), false, fill(labels.tasks_no_thread, &[error.as_str()]))
            }
        },
    };
    if let Some(task) = &picked {
        if !ids.contains(task) {
            ids.push(task.clone());
        }
    }
    let options: Vec<SharedString> = if ids.is_empty() {
        vec![why.into()]
    } else {
        let first = if cut_short { labels.all_tasks_cut } else { labels.all_tasks };
        let names = names(ui, labels, &ids).into_iter().map(SharedString::from);
        iter::once(SharedString::from(first)).chain(names).collect()
    };
    let index = picked
        .and_then(|task| ids.iter().position(|id| *id == task))
        .map(|index| index as i32 + 1)
        .unwrap_or(0);
    window.set_task_enabled(!ids.is_empty());
    window.set_task_options(models(options.clone()));
    window.set_task_index(index);
    tasks.options = options;
    tasks.choices = ids;
}

/// Each task's item: its name as the account's task list gives it, and where two tasks share a
/// name, its id beside it.
fn names(ui: &Ui, labels: &Labels, ids: &[String]) -> Vec<String> {
    let named: Vec<String> = ids.iter().map(|id| row_task_name(ui, labels, id)).collect();
    named
        .iter()
        .zip(ids)
        .map(|(name, id)| {
            let shared = named.iter().filter(|other| *other == name).count() > 1;
            if shared && name != id {
                fill(labels.task_option, &[name.as_str(), id.as_str()])
            } else {
                name.clone()
            }
        })
        .collect()
}
