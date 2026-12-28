// SPDX-License-Identifier: GPL-3.0-only
//! The Settings page's section of this machine's external runners (External runners E2): the
//! programs the configuration's `external_runners` registers for an external step of a task
//! package, and the state of their files, as the root's own Lab reads them
//! (`acui_source::external_runners::read_runners`: `external-runner` and `external-runner check`,
//! each as `Lab-救急`, which only read). It is read on a thread of its own (`THREAD`) as the Settings
//! page is gone to and as its "Read Again" is pressed, one read at a time and never on a clock; the
//! window's thread never waits for it, and the page shows the newest read that came.
//!
//! Each runner's row: its identifier, with its label and the program's own name and version when the
//! entry writes them (E3); whether the file read is the one the running Runtime uses; its program and
//! whether the configuration writes its digest; how its program reaches the device (lent to it, or
//! the Runtime takes frames and inputs for it); the longest one run may take; how many files it has
//! and how many of them write a digest; its newest run, when it began, its state and failure code,
//! its run id, or why none is named (none in the window read, none among the runs looked at, the
//! Runtime stopped, the runs not read); and its health by the check, fine or the first file that
//! does not pass (the one the Runtime names) with its place and path, every file's line shown on
//! demand. Whatever is not read is said with its codes, never as an empty list; a Lab without the
//! two rows, of a Runtime before them, is said without an error. Every step, command line and whole
//! answer is in the technical log.
//!
//! **Changing one runner** (External runners E3; `acui_source::runner_change`), offered only when the
//! read found the Lab's `external-runner add` and the list answered: "Add…" opens a panel in the
//! section, and each row's "Update…" and "Remove…" the same for that runner. An add asks for the
//! runner's declaration (the system's file dialog, which keeps the folder last used for it), then
//! for one folder for each the declaration names (a folder dialog, or a path typed or pasted), and
//! takes an identifier to register it by in place of the declaration's own when one is typed
//! (`--id`; its form is the Lab's to judge), the one it will be registered by said below. An
//! update hashes the registered files again, or, after "New Folders", takes the declaration and its
//! folders again; a removal asks for nothing. Each is two presses, each one run of the Lab on a
//! thread of its own: "See What It Would Write" runs it with `--plan`, which writes nothing, and the
//! panel shows what the entry would be; what a link led out of its folder, and the other runners
//! whose change would take effect with it, are listed in amber, and a box must say they were read
//! before the confirm can be held. The confirm, a hold, runs the same with the plan's digest
//! (`--expect`), and nothing else: it is never offered for a change that would change nothing, and
//! any input changed since the plan asks for another plan. One write at a time, and none while the
//! list is read; the list is read again after each. A change that only a restart would take is not
//! made: the panel shows the Lab's command, which the console never runs, and that a restart stops
//! every application for about ten minutes. Every refusal is said in words with its code. There is
//! no undo here.
//!
//! **External runners L1** (Runtime 0.12.194, `actingd-config` 71; the owner's direction of
//! 2026-12-27 that one copy of a program, one folder, serves one application): while the Runtime
//! declares that revision (`acui_source::runner_change::attach_offered`; the read's `attach`), each
//! row says the application it is attached to, its kind and its folder, or in amber that it is
//! attached to none, which no application may use; an add asks, beside its declaration, which
//! application it is attached to (one of those the list names, required) and the program's own
//! folder (`--instance`, `--home`). Below that revision, all of it stays as before. An
//! application's Auto Rules have the section 「外部程序」 (`follow`, from the rescue bar's paint,
//! while the panel's Runtime declares the revision): the runners attached to it, each with
//! "another folder…" (`update <runner> --home`) and "take off (remove the entry)" (`remove
//! <runner>`), and "attach a registered one…", which picks a copy attached to none and gives it this
//! application (`update <runner> --instance <alias>`, its folder too when it has none or another is
//! typed, `Change::attach`). The section is fed by the same read as the Settings page's, which it
//! asks as it first shows for an application and on its "read again"; its changes are this panel's,
//! two presses each as the Settings page's, the panel showing under the section it was begun from.
//! Every refusal of where a runner belongs is said by its members, `json_pointer` deciding the
//! sentence (`Refusal::place`). A finished change that names tasks their own rule keeps paused
//! (`paused_tasks`) lists them in amber, each with the daily task list's "release (checked)", one
//! lift of that task (`super::lift::runner_task_pressed`).

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use acui_source::external_runners::{
    max_time, read_runners, Checked, Described, DeviceAccess, FileChecked, FileState, InEffect, Lang,
    LastRun, Listed, MaxTime, NotAnswered, RunState, RunnerListed, RunnersRead, Said,
};
use acui_source::install_guard::InstallState;
use acui_source::runner_change::{
    read_declaration, run_change, Also, Attach, Change, ChangeAnswer, ChangeRun, ChangeShown, Changed,
    Declaration, EntryPart, PausedTask, PlaceRefusal, Planned, Refusal, Step,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use super::lift::{runner_task_key, LiftSaid};
use super::paint::{lift_said_text, now_ms, row_task_name, sync, SaidTone};
use super::read::panic_message;
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, Labels, Language, EN, ZH};
use crate::ui::Ui;
use crate::{AddChoice, RunnerEditData, RunnerFolderView, RunnerPausedView, RunnerView, RunnersData, RunnersHereData};

/// The thread a read runs on, and what the technical log's lines of the section are under.
pub const THREAD: &str = "acui-runners";

/// The identifier under which the declaration's file dialog keeps its folder last used, its own
/// (`acui_glass::pick_file`).
const DECLARATION_DIALOG: u128 = 0x5f1c_2b7e_8a43_4d0e_9b61_3c7a_e2d4_f805;

/// The section: the read out and the newest that came, the runners whose every file shows, and the
/// change of one runner being prepared or out. In the workbench's `Model`.
#[derive(Default)]
pub struct RunnersPanel {
    /// How many reads were asked this run: each is told by its number.
    asked: u64,
    /// The read out, by its number: at most one.
    out: Option<u64>,
    /// The newest read that came, or why none could be.
    came: Option<Came>,
    /// The runners whose every file's line shows, by identifier.
    open: BTreeSet<String>,
    /// The change of one runner the panel prepares, or that is out: at most one.
    edit: Option<Edit>,
    /// How many plans and changes were asked this run, and how many dialogs: each is told by its
    /// number.
    edits_asked: u64,
    dialogs: u64,
    /// L1: the application whose Auto Rules show the section of the runners attached to it, by its
    /// alias; `None` while none does.
    here: Option<String>,
}

/// Why there is no installation folder to read with.
enum NoRoot {
    /// The console's settings cannot be read (the red bar above says why).
    Settings,
    /// The console's paths lead to no installation folder: the check that failed, in its words.
    Tools(String),
}

/// What the newest read came to.
enum Came {
    NoRoot(NoRoot),
    Read(RunnersRead),
    /// The thread to read on did not start, or the read panicked.
    Failed(String),
}

/// Which change the panel prepares.
enum EditWhat {
    Add,
    /// A row's update: its files hashed again, or (`again`) from its declaration and folders again.
    Update { runner: String, again: bool },
    Remove { runner: String },
    /// L1: a registered copy attached to none, given to the application `alias`.
    Attach { alias: String },
    /// L1: the program of `runner` followed to another folder.
    Home { runner: String },
}

/// Which folder a folder dialog is for: one the declaration names, or the program's own (L1).
enum Folder {
    Named(String),
    Home,
}

/// A plan or a change out: its number, which, and since when.
struct EditOut {
    seq: u64,
    confirm: bool,
    since_ms: u64,
}

/// A change of one runner as a person prepares it, and what the Lab last answered.
struct Edit {
    what: EditWhat,
    /// The declaration picked, and which folders it names (or why it does not read).
    declaration: Option<(PathBuf, Result<Declaration, Said>)>,
    /// The folders it names, each as picked or typed.
    folders: Vec<(String, String)>,
    /// The dialog open, by its number.
    dialog: Option<u64>,
    /// Why the last dialog did not open, or failed.
    dialog_failed: Option<String>,
    out: Option<EditOut>,
    /// The newest answer: a plan's (`false`) while nothing was changed since, or the change's
    /// (`true`); its run, or why none came (no thread, a panic).
    came: Option<(bool, Result<ChangeRun, String>)>,
    /// A person said they read the amber lines of that plan.
    ack: bool,
    /// An add's identifier as typed: empty, the declaration's own.
    id: String,
    /// L1: the application whose Auto Rules it was begun from; `None` for the Settings page's.
    of: Option<String>,
    /// L1: an add attaches its runner to an application (`--instance`, `--home`): the read found the
    /// Runtime declares the revision.
    attach: bool,
    /// L1: an add's application picked, by its alias.
    instance: Option<String>,
    /// L1: an attach's copy picked, and its folder as the list has it.
    picked: Option<(String, Option<String>)>,
    /// L1: the program's own folder, as picked or typed.
    home: String,
}

/// Why a plan or the confirm cannot be sent.
enum Off {
    Busy,
    Declaration,
    Folders,
    /// L1: no application picked, no copy picked, no folder for the program.
    Instance,
    Pick,
    Home,
    Plan,
    Unchanged,
    Ack,
}

impl Edit {
    fn new(what: EditWhat) -> Self {
        Self {
            what,
            declaration: None,
            folders: Vec::new(),
            dialog: None,
            dialog_failed: None,
            out: None,
            came: None,
            ack: false,
            id: String::new(),
            of: None,
            attach: false,
            instance: None,
            picked: None,
            home: String::new(),
        }
    }

    /// The identifier typed, its spaces before and after taken off; `None` when nothing is.
    fn id_given(&self) -> Option<String> {
        let id = self.id.trim();
        (!id.is_empty()).then(|| id.to_owned())
    }

    /// L1: the program's folder typed or picked, its spaces before and after taken off; `None` when
    /// none is.
    fn home_given(&self) -> Option<String> {
        let home = self.home.trim();
        (!home.is_empty()).then(|| home.to_owned())
    }

    /// L1: whether the program's own folder is asked.
    fn home_asked(&self) -> bool {
        matches!(self.what, EditWhat::Attach { .. } | EditWhat::Home { .. }) || (self.attach && matches!(self.what, EditWhat::Add))
    }

    /// Whether this change is made from a declaration.
    fn declared(&self) -> bool {
        matches!(self.what, EditWhat::Add | EditWhat::Update { again: true, .. })
    }

    /// What was looked at is no more what would be asked: the plan goes.
    fn forget(&mut self) {
        self.came = None;
        self.ack = false;
    }

    /// The change as the panel stands; why it cannot be asked otherwise.
    fn change(&self) -> Result<Change, Off> {
        let declared = || -> Result<(PathBuf, Vec<(String, PathBuf)>), Off> {
            let (path, _) = self.declaration.as_ref().ok_or(Off::Declaration)?;
            if self.folders.iter().any(|(_, folder)| folder.trim().is_empty()) {
                return Err(Off::Folders);
            }
            let folders = self.folders.iter().map(|(name, folder)| (name.clone(), PathBuf::from(folder.trim()))).collect();
            Ok((path.clone(), folders))
        };
        Ok(match &self.what {
            EditWhat::Add => {
                let (declaration, folders) = declared()?;
                let attach = if self.attach {
                    let instance = self.instance.clone().ok_or(Off::Instance)?;
                    let home = self.home_given().ok_or(Off::Home)?;
                    Some(Attach { instance, home: PathBuf::from(home) })
                } else {
                    None
                };
                Change::Add { declaration, folders, id: self.id_given(), attach }
            }
            // Never sent: the Lab of 0.12.194 refuses an update without a declaration (Runtime
            // PR 2406), and the panel opens an update with its declaration asked
            // ([`update_pressed`]).
            EditWhat::Update { again: false, .. } => return Err(Off::Declaration),
            EditWhat::Update { runner, again: true } => {
                Change::Update { runner: runner.clone(), declaration: Some(declared()?), instance: None, home: None }
            }
            EditWhat::Remove { runner } => Change::Remove { runner: runner.clone() },
            EditWhat::Attach { alias } => {
                let (runner, registered) = self.picked.as_ref().ok_or(Off::Pick)?;
                Change::attach(runner, alias, registered.as_deref(), &self.home).ok_or(Off::Home)?
            }
            EditWhat::Home { runner } => Change::moved(runner, &self.home).ok_or(Off::Home)?,
        })
    }

    /// The plan that came, when it is one (whatever it says).
    fn planned(&self) -> Option<&ChangeAnswer> {
        match &self.came {
            Some((false, Ok(ChangeRun::Ran { answer, .. }))) => Some(answer),
            _ => None,
        }
    }

    /// Whether `plan_or_confirm` can be sent now, with the list's read out or not: its change and
    /// step; why not otherwise.
    fn ready(&self, list_out: bool, confirm: bool) -> Result<(Change, Step), Off> {
        if list_out || self.out.is_some() || self.dialog.is_some() {
            return Err(Off::Busy);
        }
        let change = self.change()?;
        if !confirm {
            return Ok((change, Step::Plan));
        }
        let planned = match self.planned() {
            Some(ChangeAnswer::Planned(planned)) if planned.unchanged => return Err(Off::Unchanged),
            Some(ChangeAnswer::Planned(planned)) => planned,
            _ => return Err(Off::Plan),
        };
        if ack_needed(&planned.shown) && !self.ack {
            return Err(Off::Ack);
        }
        Ok((change, Step::Confirm { expect: planned.shown.entry_sha256.clone() }))
    }
}

/// Whether a plan lists what a person must say they read before the confirm: what a link led out of
/// its folder, and the other runners that take effect with it.
pub(super) fn ack_needed(shown: &ChangeShown) -> bool {
    !shown.outside.is_empty() || matches!(&shown.also_takes_effect, Also::Rows(rows) if !rows.is_empty())
}

/// Where the Lab is run: the installation folder the console's paths lead to, as the workbench's
/// tools find it, and the state root of its Runtime.
fn place(ui: &Ui) -> Result<(PathBuf, PathBuf), NoRoot> {
    let launcher = ui.launcher.as_ref().map_err(|_| NoRoot::Settings)?;
    let paths = launcher.tool_paths().map_err(|issue| NoRoot::Tools(issue.to_string()))?;
    Ok((paths.root, launcher.state_root.clone()))
}

/// Whether a change of a runner is out.
fn edit_out(panel: &RunnersPanel) -> bool {
    panel.edit.as_ref().is_some_and(|edit| edit.out.is_some())
}

/// Whether the read found the Lab's change rows and the list answered: a change may be offered.
fn edits_offered(panel: &RunnersPanel) -> bool {
    matches!(&panel.came, Some(Came::Read(RunnersRead::Ran { list, edits: Ok(true), .. })) if list.answer.is_ok())
}

/// The list the newest read answered, when it did.
fn listed(panel: &RunnersPanel) -> Option<&Listed> {
    match &panel.came {
        Some(Came::Read(RunnersRead::Ran { list, .. })) => list.answer.as_ref().ok(),
        _ => None,
    }
}

/// L1: whether the newest read found the Runtime declares the revision whose Lab attaches each
/// runner to one application.
fn attach_on(panel: &RunnersPanel) -> bool {
    matches!(&panel.came, Some(Came::Read(RunnersRead::Ran { attach: Ok(true), .. })))
}

/// L1: the section of the runners attached to the application `here`, or none, as the rules panel
/// shows it now (from the rescue bar's paint): the read of this machine's runners is asked as it
/// first shows for an application, or while none came; a change prepared in the section of another
/// application, and not out, goes. Then the section is painted.
pub fn follow(ui: &Ui, here: Option<String>) {
    let read = {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        let moved = panel.here != here;
        if moved {
            let stale = panel.edit.as_ref().is_some_and(|edit| edit.of.is_some() && edit.of != here && edit.out.is_none());
            if stale {
                panel.edit = None;
            }
            panel.here = here.clone();
        }
        let none_came = panel.came.is_none() && panel.out.is_none();
        here.is_some() && (moved || none_came)
    };
    if read {
        // Nothing while a read or a change is out, which reads again once it is over.
        ask(ui);
    }
    paint(ui);
}

/// The Settings page gone to, or its section's "Read Again": a read, unless one is out, or a change
/// of a runner, which reads again once it is over.
pub fn ask(ui: &Ui) {
    let seq = {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        if panel.out.is_some() || edit_out(panel) {
            return;
        }
        panel.asked += 1;
        panel.out = Some(panel.asked);
        panel.asked
    };
    let (root, state_root) = match place(ui) {
        Ok(place) => place,
        Err(why) => {
            let line = match &why {
                NoRoot::Settings => "the console's settings cannot be read".to_owned(),
                NoRoot::Tools(issue) => issue.clone(),
            };
            report::log(THREAD, &format!("read {seq} not run: no installation folder: {line}"));
            settle(ui, seq, Came::NoRoot(why));
            return;
        }
    };
    report::log_quiet(THREAD, &format!("read {seq} asked of {}", root.display()));
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let read = catch_unwind(AssertUnwindSafe(|| {
            read_runners(&root, &state_root, &mut |said: Said| report::log_quiet(THREAD, &said.to_string()))
        }))
        .map_err(|panic| panic_message(&*panic));
        let took = started.elapsed();
        report::post(THREAD, move || landed(seq, read, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        report::log(THREAD, &format!("read {seq}: no thread to read on: {why}"));
        settle(ui, seq, Came::Failed(why));
        return;
    }
    paint(ui);
}

/// A runner's "List Every File" or "Hide the Files", by its identifier.
pub fn files_toggled(ui: &Ui, runner: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let open = &mut model.runners_panel_mut().open;
        if !open.remove(runner) {
            open.insert(runner.to_owned());
        }
    }
    paint(ui);
}

/// Whether a read came to something to look at in the log: anything but both rows answered.
fn worth_a_note(read: &Result<RunnersRead, String>) -> bool {
    !matches!(read, Ok(RunnersRead::Ran { list, check, .. }) if list.answer.is_ok() && check.answer.is_ok())
}

/// A read is over, on the event loop: what it came to in the log, then on the page.
fn landed(seq: u64, read: Result<RunnersRead, String>, took: Duration) {
    let ms = took.as_millis();
    let line = match &read {
        Ok(RunnersRead::Ran { list, check, edits, attach }) => format!(
            "read {seq} came ({ms} ms): {} {}; {} {}; changes offered: {edits:?}; attached to applications: {attach:?}",
            list.command,
            match &list.answer {
                Ok(listed) => format!("{} runner(s)", listed.runners.len()),
                Err(why) => format!("{why:?}"),
            },
            check.command,
            match &check.answer {
                Ok(checked) => format!("ok {}", checked.ok),
                Err(why) => format!("{why:?}"),
            },
        ),
        Ok(other) => format!("read {seq} came ({ms} ms): {other:?}"),
        Err(why) => format!("read {seq} panicked ({ms} ms): {why}"),
    };
    if worth_a_note(&read) {
        report::log(THREAD, &line);
    } else {
        report::log_quiet(THREAD, &line);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    let came = match read {
        Ok(read) => Came::Read(read),
        Err(why) => Came::Failed(why),
    };
    settle(&ui, seq, came);
}

/// The read `seq` came to `came`: the page shows it, unless another read was asked since.
fn settle(ui: &Ui, seq: u64, came: Came) {
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        if panel.out != Some(seq) {
            report::log_quiet(THREAD, &format!("read {seq} came when it was not out: let go"));
            return;
        }
        panel.out = None;
        panel.came = Some(came);
    }
    paint(ui);
    ui.paint_log_notes();
}

// ---------------------------------------------------------------------------------------------
// Changing one runner (External runners E3).

/// "Add…", a row's "Update…" or "Remove…", or one of the section's changes (L1, of the application
/// `of`): the panel opens for it, in place of one prepared and not out; nothing while a change is
/// out or none is offered, nor a change of the section without the revision. An add attaches its
/// runner while the Runtime declares the revision; an attach of a single copy picks it at once.
fn open_edit(ui: &Ui, what: EditWhat, of: Option<String>) {
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        let l1 = attach_on(panel);
        if !edits_offered(panel) || edit_out(panel) || (of.is_some() && !l1) {
            report::log_quiet(THREAD, "a change pressed while none can be prepared: nothing opened");
            return;
        }
        let mut edit = Edit::new(what);
        edit.of = of;
        edit.attach = l1;
        if matches!(edit.what, EditWhat::Attach { .. }) {
            let only = match listed(panel).map(Listed::unattached).unwrap_or_default().as_slice() {
                [only] => Some((only.runner.clone(), only.home.clone())),
                _ => None,
            };
            if let Some((runner, home)) = only {
                edit.home = home.clone().unwrap_or_default();
                edit.picked = Some((runner, home));
            }
        }
        panel.edit = Some(edit);
    }
    paint_with(ui, true);
}

pub fn add_pressed(ui: &Ui) {
    open_edit(ui, EditWhat::Add, None);
}

/// L1: the section's "Attach a Registered One…": the panel opens under it, for its application.
pub fn attach_pressed(ui: &Ui) {
    let Some(alias) = ui.model.borrow().runners_panel().here.clone() else {
        return;
    };
    open_edit(ui, EditWhat::Attach { alias: alias.clone() }, Some(alias));
}

/// L1: a row's "Another Folder…" in the section: the program of `runner` followed to another
/// folder.
pub fn home_pressed(ui: &Ui, runner: &str) {
    let Some(alias) = ui.model.borrow().runners_panel().here.clone() else {
        return;
    };
    open_edit(ui, EditWhat::Home { runner: runner.to_owned() }, Some(alias));
}

/// L1: a row's "Take Off (Remove the Entry)" in the section: the entry and its application go
/// together, as a removal on the Settings page.
pub fn detach_pressed(ui: &Ui, runner: &str) {
    let Some(alias) = ui.model.borrow().runners_panel().here.clone() else {
        return;
    };
    open_edit(ui, EditWhat::Remove { runner: runner.to_owned() }, Some(alias));
}

/// A row's "Update…": made from its declaration and folders again, as the Lab of 0.12.194 asks
/// of every update (Runtime PR 2406: an update without a declaration no longer hashes the files
/// and is refused). Checking a program again after it was upgraded is this same update.
pub fn update_pressed(ui: &Ui, runner: &str) {
    open_edit(ui, EditWhat::Update { runner: runner.to_owned(), again: true }, None);
}

pub fn remove_pressed(ui: &Ui, runner: &str) {
    open_edit(ui, EditWhat::Remove { runner: runner.to_owned() }, None);
}

/// L1: a choice of the panel picked, by its key: an add's application, one the list names; an
/// attach's copy, one attached to none, whose folder as the list has it fills the folder's field.
/// What was looked at goes.
pub fn choice_picked(ui: &Ui, key: &str) {
    let refill = {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        let applications: Vec<String> = listed(panel).map(|listed| listed.applications().into_iter().map(str::to_owned).collect()).unwrap_or_default();
        let free: Vec<(String, Option<String>)> = listed(panel)
            .map(|listed| listed.unattached().into_iter().map(|runner| (runner.runner.clone(), runner.home.clone())).collect())
            .unwrap_or_default();
        let Some(edit) = panel.edit.as_mut().filter(|edit| edit.out.is_none() && edit.dialog.is_none()) else {
            return;
        };
        let adding = edit.attach && matches!(edit.what, EditWhat::Add);
        let attaching = matches!(edit.what, EditWhat::Attach { .. });
        if adding && applications.iter().any(|alias| alias == key) {
            edit.instance = Some(key.to_owned());
            edit.forget();
            false
        } else if attaching {
            let Some(copy) = free.into_iter().find(|(runner, _)| runner == key) else {
                report::log_quiet(THREAD, &format!("{key} picked while it is not a copy attached to none: nothing picked"));
                return;
            };
            edit.home = copy.1.clone().unwrap_or_default();
            edit.picked = Some(copy);
            edit.forget();
            true
        } else {
            report::log_quiet(THREAD, &format!("{key} picked while the panel offers no such choice: nothing picked"));
            return;
        }
    };
    paint_with(ui, refill);
}

/// L1: the program's folder as typed or pasted: what was looked at goes when it changes.
pub fn home_edited(ui: &Ui, text: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model.runners_panel_mut().edit.as_mut().filter(|edit| edit.out.is_none()) else {
            return;
        };
        if edit.home_asked() && edit.home != text {
            edit.home = text.to_owned();
            edit.forget();
        }
    }
    paint(ui);
}

/// The panel's "Close": it goes, unless its change is out.
pub fn edit_closed(ui: &Ui) {
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        if edit_out(panel) {
            return;
        }
        panel.edit = None;
    }
    paint(ui);
}

/// An update's "New Folders": it is made from its declaration again, which is asked for at once.
pub fn redeclare(ui: &Ui) {
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model.runners_panel_mut().edit.as_mut().filter(|edit| edit.out.is_none()) else {
            return;
        };
        if let EditWhat::Update { again, .. } = &mut edit.what {
            *again = true;
            edit.forget();
        }
    }
    declaration_pick(ui);
}

/// The number of a new dialog of the panel, which it then waits for; `None` when the panel has
/// none, or something is out or open.
fn dialog_asked(ui: &Ui) -> Option<u64> {
    let mut model = ui.model.borrow_mut();
    let panel = model.runners_panel_mut();
    panel.dialogs += 1;
    let seq = panel.dialogs;
    let edit = panel.edit.as_mut().filter(|edit| edit.out.is_none() && edit.dialog.is_none())?;
    edit.dialog = Some(seq);
    edit.dialog_failed = None;
    Some(seq)
}

/// A dialog that did not open: why, on the panel and in the log.
fn dialog_not_shown(ui: &Ui, seq: u64, why: String) {
    report::log(THREAD, &format!("dialog {seq} not shown: {why}"));
    if let Some(edit) = ui.model.borrow_mut().runners_panel_mut().edit.as_mut().filter(|edit| edit.dialog == Some(seq)) {
        edit.dialog = None;
        edit.dialog_failed = Some(why);
    }
}

/// "Choose the Declaration…": the system's file dialog, the folder last used for it kept by the
/// dialog itself. The file is read on the dialog's thread, for the folders it names.
pub fn declaration_pick(ui: &Ui) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let Some(seq) = dialog_asked(ui) else {
        paint(ui);
        return;
    };
    let labels = ui.labels();
    let handle = window.window().window_handle();
    let asked = acui_glass::pick_file(
        &handle,
        labels.runners_declaration_dialog,
        labels.runners_declaration_kinds,
        "*.json",
        DECLARATION_DIALOG,
        move |picked| {
            let picked = picked.map(|picked| {
                picked.map(|path| {
                    let read = read_declaration(&path);
                    (path, read)
                })
            });
            report::post(THREAD, move || declaration_picked(seq, picked));
        },
    );
    if let Err(why) = asked {
        dialog_not_shown(ui, seq, why);
    }
    paint(ui);
}

/// The declaration's dialog closed, on the event loop: a file picked takes the place of the one
/// before, and asks for the folders it names, those of the same name kept as they were.
fn declaration_picked(seq: u64, picked: Result<Option<(PathBuf, Result<Declaration, Said>)>, String>) {
    let Some(ui) = crate::ui::current() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model.runners_panel_mut().edit.as_mut().filter(|edit| edit.dialog == Some(seq)) else {
            report::log_quiet(THREAD, &format!("dialog {seq} closed when it was not waited for: let go"));
            return;
        };
        edit.dialog = None;
        match picked {
            Ok(None) => {}
            Err(why) => {
                report::log(THREAD, &format!("dialog {seq} failed: {why}"));
                edit.dialog_failed = Some(why);
            }
            Ok(Some((path, read))) => {
                match &read {
                    Ok(declaration) => report::log_quiet(
                        THREAD,
                        &format!("declaration {} names the folders {:?}", path.display(), declaration.folders),
                    ),
                    Err(why) => report::log(THREAD, &why.to_string()),
                }
                let names = read.as_ref().map(|declaration| declaration.folders.clone()).unwrap_or_default();
                let before = std::mem::take(&mut edit.folders);
                edit.folders = names
                    .into_iter()
                    .map(|name| {
                        let kept = before.iter().find(|(known, _)| *known == name).map(|(_, folder)| folder.clone());
                        (name, kept.unwrap_or_default())
                    })
                    .collect();
                edit.declaration = Some((path, read));
                edit.forget();
            }
        }
    }
    paint_with(&ui, true);
}

/// A folder's "Choose…": the system's folder dialog.
pub fn folder_pick(ui: &Ui, name: &str) {
    pick_folder(ui, Folder::Named(name.to_owned()));
}

/// L1: the program's folder's "Choose…".
pub fn home_pick(ui: &Ui) {
    pick_folder(ui, Folder::Home);
}

/// The system's folder dialog for `folder`.
fn pick_folder(ui: &Ui, folder: Folder) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let Some(seq) = dialog_asked(ui) else {
        paint(ui);
        return;
    };
    let labels = ui.labels();
    let title = match &folder {
        Folder::Named(name) => fill(labels.runners_folder_dialog, &[name]),
        Folder::Home => labels.runners_home_dialog.to_owned(),
    };
    let handle = window.window().window_handle();
    let asked = acui_glass::pick_folder(&handle, &title, move |picked| {
        report::post(THREAD, move || folder_picked(seq, folder, picked));
    });
    if let Err(why) = asked {
        dialog_not_shown(ui, seq, why);
    }
    paint(ui);
}

/// A folder's dialog closed, on the event loop: a folder picked is that folder's path.
fn folder_picked(seq: u64, folder: Folder, picked: Result<Option<PathBuf>, String>) {
    let Some(ui) = crate::ui::current() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model.runners_panel_mut().edit.as_mut().filter(|edit| edit.dialog == Some(seq)) else {
            report::log_quiet(THREAD, &format!("dialog {seq} closed when it was not waited for: let go"));
            return;
        };
        edit.dialog = None;
        match picked {
            Ok(None) => {}
            Err(why) => {
                report::log(THREAD, &format!("dialog {seq} failed: {why}"));
                edit.dialog_failed = Some(why);
            }
            Ok(Some(path)) => match &folder {
                Folder::Named(name) => {
                    if let Some((_, chosen)) = edit.folders.iter_mut().find(|(known, _)| known == name) {
                        *chosen = path.display().to_string();
                        edit.forget();
                    }
                }
                Folder::Home => {
                    if edit.home_asked() {
                        edit.home = path.display().to_string();
                        edit.forget();
                    }
                }
            },
        }
    }
    paint_with(&ui, true);
}

/// A folder's path as typed or pasted.
pub fn folder_edited(ui: &Ui, name: &str, text: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model.runners_panel_mut().edit.as_mut().filter(|edit| edit.out.is_none()) else {
            return;
        };
        let Some((_, folder)) = edit.folders.iter_mut().find(|(known, _)| known == name) else {
            return;
        };
        if folder.as_str() != text {
            *folder = text.to_owned();
            edit.forget();
        }
    }
    paint(ui);
}

/// An add's identifier as typed: what was looked at goes when it changes.
pub fn id_edited(ui: &Ui, text: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model.runners_panel_mut().edit.as_mut().filter(|edit| edit.out.is_none()) else {
            return;
        };
        if matches!(edit.what, EditWhat::Add) && edit.id != text {
            edit.id = text.to_owned();
            edit.forget();
        }
    }
    paint(ui);
}

/// The box that says the amber lines were read.
pub fn ack_toggled(ui: &Ui, read: bool) {
    if let Some(edit) = ui.model.borrow_mut().runners_panel_mut().edit.as_mut() {
        edit.ack = read;
    }
    paint(ui);
}

/// "See What It Would Write".
pub fn plan_pressed(ui: &Ui) {
    run_edit(ui, false);
}

/// The confirm, held.
pub fn confirm_held(ui: &Ui) {
    run_edit(ui, true);
}

/// The plan, or the change, sent when the panel lets it (`Edit::ready`), on a thread of its own; a
/// new plan lets the one before go.
fn run_edit(ui: &Ui, confirm: bool) {
    let (root, state_root) = match place(ui) {
        Ok(place) => place,
        Err(why) => {
            // Since the read found it: said on the panel, as a change not run.
            let said = match why {
                NoRoot::Settings => Said::new(ZH.runners_no_settings, EN.runners_no_settings),
                NoRoot::Tools(issue) => Said::new(fill(ZH.runners_no_root, &[&issue]), fill(EN.runners_no_root, &[&issue])),
            };
            report::log(THREAD, &format!("a change not sent: no installation folder: {said}"));
            if let Some(edit) = ui.model.borrow_mut().runners_panel_mut().edit.as_mut().filter(|edit| edit.out.is_none()) {
                edit.came = Some((confirm, Ok(ChangeRun::Refused(said))));
                edit.ack = false;
            }
            paint(ui);
            return;
        }
    };
    let (seq, change, step) = {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        let list_out = panel.out.is_some();
        panel.edits_asked += 1;
        let seq = panel.edits_asked;
        let Some(edit) = panel.edit.as_mut() else {
            return;
        };
        let Ok((change, step)) = edit.ready(list_out, confirm) else {
            report::log_quiet(THREAD, "a change pressed while it cannot be sent: nothing sent");
            return;
        };
        edit.out = Some(EditOut { seq, confirm, since_ms: now_ms() });
        if !confirm {
            edit.forget();
        }
        (seq, change, step)
    };
    let which = if confirm { "change" } else { "plan" };
    report::log(THREAD, &format!("{which} {seq} sent: {change:?}, {step:?}"));
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let run = catch_unwind(AssertUnwindSafe(|| {
            run_change(&root, &state_root, &change, &step, &mut |said: Said| report::log_quiet(THREAD, &said.to_string()))
        }))
        .map_err(|panic| panic_message(&*panic));
        let took = started.elapsed();
        report::post(THREAD, move || edit_landed(seq, confirm, run, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        report::log(THREAD, &format!("{which} {seq}: no thread to run it on: {why}"));
        if let Some(edit) = ui.model.borrow_mut().runners_panel_mut().edit.as_mut() {
            edit.out = None;
            edit.came = Some((confirm, Err(why)));
        }
    }
    paint(ui);
    ui.paint_log_notes();
}

/// Whether what a plan or a change came to is nothing to look at in the log: a plan that
/// answered, a change done.
fn plain(run: &Result<ChangeRun, String>) -> bool {
    matches!(
        run,
        Ok(ChangeRun::Ran { answer: ChangeAnswer::Planned(_) | ChangeAnswer::Unchanged(_) | ChangeAnswer::Changed(_), .. })
    )
}

/// A plan or a change is over, on the event loop: what it came to, in the log first, then on the
/// panel; after a change the list is read again.
fn edit_landed(seq: u64, confirm: bool, run: Result<ChangeRun, String>, took: Duration) {
    let which = if confirm { "change" } else { "plan" };
    let line = format!("{which} {seq} came ({} ms): {run:?}", took.as_millis());
    if plain(&run) {
        report::log_quiet(THREAD, &line);
    } else {
        report::log(THREAD, &line);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let Some(edit) = model
            .runners_panel_mut()
            .edit
            .as_mut()
            .filter(|edit| edit.out.as_ref().is_some_and(|out| out.seq == seq))
        else {
            report::log(THREAD, &format!("{which} {seq} came when it was not out: let go"));
            return;
        };
        edit.out = None;
        edit.came = Some((confirm, run));
        edit.ack = false;
    }
    if confirm {
        ask(&ui);
    }
    paint(&ui);
    ui.paint_log_notes();
}

// ---------------------------------------------------------------------------------------------
// The section on the page.

/// The section as it stands, into the window, in the language shown.
pub fn paint(ui: &Ui) {
    paint_with(ui, false);
}

/// The same; with `refill` the folders' rows and the identifier's and the program's folder's fields
/// are made anew, so that each field shows its text again (a path picked by a dialog, another
/// declaration's, a copy picked, a panel opened anew), whatever was typed into it.
fn paint_with(ui: &Ui, refill: bool) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let labels = ui.labels();
    let (data, rows, here, here_rows, mut edit, paused, online) = {
        let model = ui.model.borrow();
        let panel = model.runners_panel();
        let (data, rows) = shown(panel, labels);
        let (here, here_rows) = here_view(panel, labels);
        let edit = edit_view(panel, labels, ui.lab_entries_shown());
        let paused = paused_of(panel, model.lifts());
        (data, rows, here, here_rows, edit, paused, model.online_epoch().is_some())
    };
    // Outside the model's borrow: a lift's words may borrow it mutably (`lift_said_text`).
    let (head, note, paused) = paused_views(ui, labels, paused, online);
    edit.data.paused = head.into();
    edit.data.paused_note = note.into();
    // Painted with every paint of the rescue bar too (`follow`): each set only when it changed.
    if window.get_runners() != data {
        window.set_runners(data);
    }
    sync(window.get_runner_rows(), rows, |rows| window.set_runner_rows(rows));
    if window.get_runners_here() != here {
        window.set_runners_here(here);
    }
    sync(window.get_runners_here_rows(), here_rows, |rows| window.set_runners_here_rows(rows));
    if window.get_runner_edit() != edit.data {
        window.set_runner_edit(edit.data);
    }
    sync(window.get_runner_choices(), edit.choices, |rows| window.set_runner_choices(rows));
    sync(window.get_runner_paused(), paused, |rows| window.set_runner_paused(rows));
    if refill {
        window.set_runner_folders(ModelRc::new(VecModel::from(edit.folders)));
        window.set_runner_id_field(ModelRc::new(VecModel::from(edit.id_field)));
        window.set_runner_home_field(ModelRc::new(VecModel::from(edit.home_field)));
    } else {
        sync(window.get_runner_folders(), edit.folders, |rows| window.set_runner_folders(rows));
        sync(window.get_runner_id_field(), edit.id_field, |rows| window.set_runner_id_field(rows));
        sync(window.get_runner_home_field(), edit.home_field, |rows| window.set_runner_home_field(rows));
    }
}

/// A task a finished change named as still paused, and what its lift is now: the lift's last word,
/// and whether a lift of its application is out.
struct PausedNow {
    task: PausedTask,
    said: Option<LiftSaid>,
    busy: bool,
}

/// The tasks the panel's finished change names as still paused (`paused_tasks`), each with its lift
/// now (`super::lift`, under `runner_task_key`).
fn paused_of(panel: &RunnersPanel, lifts: &super::lift::Lifts) -> Vec<PausedNow> {
    let Some(Edit { came: Some((true, Ok(ChangeRun::Ran { answer: ChangeAnswer::Changed(changed), .. }))), .. }) = &panel.edit else {
        return Vec::new();
    };
    changed
        .paused_tasks
        .iter()
        .flatten()
        .map(|task| {
            let now = lifts.now(&task.instance_alias);
            let said = now.said.and_then(|said| said.get(&runner_task_key(&task.task_id))).cloned();
            PausedNow { task: task.clone(), said, busy: now.busy }
        })
        .collect()
}

/// The tasks still paused in words: the amber line that names them all, why none can be released
/// now (no Runtime connected), and each task's hold with what its last lift came to. A task by its
/// name in the language shown where the names' table has it (`row_task_name`), else its id.
fn paused_views(ui: &Ui, labels: &Labels, paused: Vec<PausedNow>, online: bool) -> (String, String, Vec<RunnerPausedView>) {
    if paused.is_empty() {
        return (String::new(), String::new(), Vec::new());
    }
    let lines: Vec<String> = paused
        .iter()
        .map(|now| {
            let task = row_task_name(ui, labels, &now.task.task_id);
            fill(labels.runners_paused_row, &[&now.task.instance_alias, &task, &now.task.external_runner])
        })
        .collect();
    let head = fill(labels.runners_paused_head, &[&lines.join(labels.runners_paused_join)]);
    let note = if online { String::new() } else { labels.runners_paused_offline.to_owned() };
    let rows = paused
        .into_iter()
        .zip(lines)
        .map(|(now, line)| {
            let (said, tone) = match &now.said {
                Some(said) => lift_said_text(ui, labels, said),
                None => (String::new(), SaidTone::Plain),
            };
            RunnerPausedView {
                alias: now.task.instance_alias.as_str().into(),
                task: now.task.task_id.as_str().into(),
                line: line.into(),
                enabled: online && !now.busy,
                said: said.into(),
                said_failed: matches!(tone, SaidTone::Failed),
                said_warning: matches!(tone, SaidTone::Warning),
            }
        })
        .collect();
    (head, note, rows)
}

/// The page's line on the read, and how it shows: plain, amber, red.
struct Status {
    text: String,
    failed: bool,
    warning: bool,
}

impl Status {
    fn plain(text: String) -> Self {
        Self { text, failed: false, warning: false }
    }
    fn warning(text: String) -> Self {
        Self { text, failed: false, warning: true }
    }
    fn failed(text: String) -> Self {
        Self { text, failed: true, warning: false }
    }
}

fn lang_of(labels: &Labels) -> Lang {
    match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    }
}

/// The line the newest read says on the Settings page, and, when the list answered, the section's
/// lines and rows into `data` and `rows`.
fn came_status(
    panel: &RunnersPanel,
    labels: &Labels,
    lang: Lang,
    data: &mut RunnersData,
    rows: &mut Vec<RunnerView>,
) -> Option<Status> {
    let status = match &panel.came {
        None => None,
        Some(Came::NoRoot(NoRoot::Settings)) => Some(Status::failed(labels.runners_no_settings.to_owned())),
        Some(Came::NoRoot(NoRoot::Tools(issue))) => Some(Status::failed(fill(labels.runners_no_root, &[issue]))),
        Some(Came::Failed(why)) => Some(Status::failed(fill(labels.runners_failed, &[why]))),
        Some(Came::Read(read)) => read_status(read, labels, lang, data, rows, &panel.open),
    };
    if panel.out.is_some() {
        return Some(Status::plain(labels.runners_reading.to_owned()));
    }
    status
}

/// What the window shows of the section.
fn shown(panel: &RunnersPanel, labels: &Labels) -> (RunnersData, Vec<RunnerView>) {
    let lang = lang_of(labels);
    let busy = panel.out.is_some() || edit_out(panel);
    let mut data = RunnersData { reading: panel.out.is_some(), busy, ..RunnersData::default() };
    let mut rows = Vec::new();
    let status = came_status(panel, labels, lang, &mut data, &mut rows);
    if let Some(status) = status {
        data.status = status.text.into();
        data.status_failed = status.failed;
        data.status_warning = status.warning;
    }
    data.edits_offered = edits_offered(panel);
    data.edit_enabled = data.edits_offered && !busy;
    (data, rows)
}

/// The line a read says, and, when the list answered, the file read, the Runtime's warnings, the
/// runners' rows and whether they may be changed here.
fn read_status(
    read: &RunnersRead,
    labels: &Labels,
    lang: Lang,
    data: &mut RunnersData,
    rows: &mut Vec<RunnerView>,
    open: &BTreeSet<String>,
) -> Option<Status> {
    let (list, check, edits, l1) = match read {
        RunnersRead::NotThisRoot => return Some(Status::warning(labels.runners_not_this_root.to_owned())),
        RunnersRead::NotRun(InstallState::Unreadable(why)) => {
            return Some(Status::failed(fill(labels.runners_install_unreadable, &[why])))
        }
        RunnersRead::NotRun(InstallState::Unfinished { .. }) => {
            return Some(Status::warning(labels.runners_install_unfinished.to_owned()))
        }
        RunnersRead::NotRun(InstallState::Working | InstallState::Idle) => {
            return Some(Status::warning(labels.runners_install_working.to_owned()))
        }
        RunnersRead::NoLab(None) => return Some(Status::failed(labels.runners_no_lab.to_owned())),
        RunnersRead::NoLab(Some(why)) => {
            return Some(Status::failed(fill(labels.runners_lab_unknown, &[why.in_lang(lang)])))
        }
        RunnersRead::HelpUnknown(why) => {
            return Some(Status::failed(fill(labels.runners_help_unknown, &[why.in_lang(lang)])))
        }
        // A Runtime before the rows: said, no error.
        RunnersRead::Lacking(lacking) => return Some(Status::plain(fill(labels.runners_lacking, &[&lacking.join(", ")]))),
        RunnersRead::Ran { list, check, edits, attach } => (list, check, edits, matches!(attach, Ok(true))),
    };
    let listed = match &list.answer {
        Ok(listed) => listed,
        Err(NotAnswered::Refused { code, outcome, .. }) => {
            return Some(Status::failed(fill(labels.runners_list_refused, &[code, outcome])))
        }
        Err(NotAnswered::Unknown(why)) => return Some(Status::failed(fill(labels.runners_list_unknown, &[why]))),
    };
    data.edits_note = match edits {
        Ok(true) => SharedString::new(),
        Ok(false) => labels.runners_edits_lacking.into(),
        Err(why) => fill(labels.runners_edits_unknown, &[why.in_lang(lang)]).into(),
    };
    data.config = fill(
        labels.runners_config,
        &[&listed.config.path, &in_effect_said(&listed.config.in_effect, labels)],
    )
    .into();
    let mut notes = warning_notes(listed, &check.answer, labels);
    // L1: a Lab of the revision whose list does not say where each runner belongs.
    if l1 && listed.instances.is_none() {
        notes.push(labels.runners_instances_unsaid.to_owned());
    }
    data.notes = notes.join("\n").into();
    let l1 = l1 && listed.instances.is_some();
    rows.extend(
        listed
            .runners
            .iter()
            .map(|runner| row_view(runner, listed, &check.answer, open.contains(&runner.runner), l1, labels)),
    );
    listed.runners.is_empty().then(|| Status::plain(labels.runners_none.to_owned()))
}

/// What of the Runtime the list and the check could not read, each once.
fn warning_notes(listed: &Listed, check: &Result<Checked, NotAnswered>, labels: &Labels) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    let checked_warnings = check.as_ref().map(|checked| checked.warnings.as_slice()).unwrap_or_default();
    for warning in listed.warnings.iter().chain(checked_warnings) {
        let note = fill(labels.runners_warning, &[warning]);
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    notes
}

/// L1: the section 「外部程序」 of the application `panel.here` names, and its rows: the runners
/// attached to it, from the newest read of this machine's runners; what that read says when it did
/// not list them; that none is attached; whether its changes show and can be begun, and whether a
/// copy attached to none is there to attach. Nothing while no application's Auto Rules show it.
fn here_view(panel: &RunnersPanel, labels: &Labels) -> (RunnersHereData, Vec<RunnerView>) {
    let Some(alias) = panel.here.as_deref() else {
        return (RunnersHereData::default(), Vec::new());
    };
    let lang = lang_of(labels);
    let busy = panel.out.is_some() || edit_out(panel);
    let mut data = RunnersHereData { shown: true, reread_enabled: !busy, ..RunnersHereData::default() };
    let mut rows = Vec::new();
    let ran = match &panel.came {
        Some(Came::Read(RunnersRead::Ran { list, check, .. })) => list.answer.as_ref().ok().map(|listed| (listed, check)),
        _ => None,
    };
    let status = match ran {
        // What the read says when it listed none: as the Settings page says it.
        None => came_status(panel, labels, lang, &mut RunnersData::default(), &mut Vec::new()),
        Some((listed, _)) if listed.instances.is_none() => Some(Status::failed(labels.runners_instances_unsaid.to_owned())),
        Some((listed, check)) => {
            data.notes = warning_notes(listed, &check.answer, labels).join("\n").into();
            rows.extend(
                listed
                    .attached_to(alias)
                    .into_iter()
                    .map(|runner| row_view(runner, listed, &check.answer, panel.open.contains(&runner.runner), true, labels)),
            );
            if rows.is_empty() {
                data.empty = labels.runners_here_none.into();
            }
            data.edits = edits_offered(panel) && attach_on(panel);
            data.edit_enabled = data.edits && !busy;
            if listed.unattached().is_empty() {
                data.attach_off = labels.runners_here_no_copy.into();
            } else {
                data.attach_enabled = data.edit_enabled;
            }
            (!listed.applications().contains(&alias)).then(|| Status::warning(fill(labels.runners_here_unknown, &[alias])))
        }
    };
    let status = if panel.out.is_some() { Some(Status::plain(labels.runners_reading.to_owned())) } else { status };
    if let Some(status) = status {
        data.status = status.text.into();
        data.status_failed = status.failed;
        data.status_warning = status.warning;
    }
    (data, rows)
}

fn in_effect_said(in_effect: &InEffect, labels: &Labels) -> String {
    match in_effect {
        InEffect::Yes => labels.runners_in_effect_yes.to_owned(),
        InEffect::No => labels.runners_in_effect_no.to_owned(),
        InEffect::RuntimeStopped => labels.runners_in_effect_stopped.to_owned(),
        InEffect::Unknown => labels.runners_in_effect_unknown.to_owned(),
        InEffect::NotApplicable => labels.runners_in_effect_not_applicable.to_owned(),
        InEffect::Other(word) => fill(labels.runners_in_effect_other, &[word]),
    }
}

fn run_state_said(state: &RunState, labels: &Labels) -> String {
    match state {
        RunState::NotFound => labels.runners_run_not_found.to_owned(),
        RunState::Admitted => labels.runners_run_admitted.to_owned(),
        RunState::Running => labels.runners_run_running.to_owned(),
        RunState::Succeeded => labels.runners_run_succeeded.to_owned(),
        RunState::Failed => labels.runners_run_failed.to_owned(),
        RunState::Cancelled => labels.runners_run_cancelled.to_owned(),
        RunState::InterruptedUnterminated => labels.runners_run_interrupted.to_owned(),
        RunState::Other(word) => fill(labels.runners_run_other, &[word]),
    }
}

fn access_said(access: &DeviceAccess, labels: &Labels) -> String {
    match access {
        DeviceAccess::Lent => labels.runners_lent.to_owned(),
        DeviceAccess::Proxy => labels.runners_proxy.to_owned(),
        DeviceAccess::Other(word) => fill(labels.runners_access_other, &[word]),
    }
}

fn longest_said(max_ms: u64, labels: &Labels) -> String {
    match max_time(max_ms) {
        MaxTime::Minutes(n) => fill(labels.runners_max_minutes, &[&n.to_string()]),
        MaxTime::Seconds(n) => fill(labels.runners_max_seconds, &[&n.to_string()]),
        MaxTime::Millis(n) => fill(labels.runners_max_ms, &[&n.to_string()]),
    }
}

/// A file's place: the program, or the n-th of the runner's files.
fn place_said(file: &FileChecked, labels: &Labels) -> String {
    match file.file {
        0 => labels.runners_place_program.to_owned(),
        n => fill(labels.runners_place_file, &[&n.to_string()]),
    }
}

/// A file's state; one found whose digest is not written is said so.
fn state_said(file: &FileChecked, labels: &Labels) -> String {
    match &file.state {
        FileState::Ok if !file.sha256_written => labels.runners_state_unhashed.to_owned(),
        FileState::Ok => labels.runners_state_ok.to_owned(),
        FileState::Missing => labels.runners_state_missing.to_owned(),
        FileState::Sha256Mismatch => labels.runners_state_mismatch.to_owned(),
        FileState::Unreadable => labels.runners_state_unreadable.to_owned(),
        FileState::Other(word) => fill(labels.runners_state_other, &[word]),
    }
}

/// One file's line: its place, its path, its state, and the cause of one that cannot be read.
fn file_line(file: &FileChecked, labels: &Labels) -> String {
    let mut line = fill(labels.runners_file_line, &[&place_said(file, labels), &file.path, &state_said(file, labels)]);
    if let Some(cause) = &file.cause {
        line.push_str(&fill(labels.runners_file_cause, &[cause]));
    }
    line
}

/// The runner's newest run, or why none is named.
fn last_run_line(runner: &RunnerListed, listed: &Listed, labels: &Labels) -> String {
    match (&runner.last_run, &listed.runs) {
        (Some(run), _) => run_line(run, labels),
        (None, Some(runs)) if runs.complete => {
            fill(labels.runners_last_none, &[&acui_rows::format_minute(runs.since_unix_ms)])
        }
        (None, Some(runs)) => fill(
            labels.runners_last_not_found,
            &[&acui_rows::format_minute(runs.since_unix_ms), &runs.examined.to_string()],
        ),
        (None, None) if runner.in_effect == InEffect::RuntimeStopped => labels.runners_last_stopped.to_owned(),
        (None, None) => labels.runners_last_unread.to_owned(),
    }
}

fn run_line(run: &LastRun, labels: &Labels) -> String {
    let began = acui_rows::format_minute(run.first_fact_unix_ms);
    let state = run_state_said(&run.state, labels);
    match &run.failure_code {
        Some(code) => fill(labels.runners_last_run_failed, &[&began, &state, code, &run.request_id]),
        None => fill(labels.runners_last_run, &[&began, &state, &run.request_id]),
    }
}

/// The runner's health by the check, how it shows (red when it cannot run or was not checked), and
/// every file's line when the check named it.
fn health(runner: &RunnerListed, check: &Result<Checked, NotAnswered>, labels: &Labels) -> (String, bool, Vec<String>) {
    let checked = match check {
        Ok(checked) => checked,
        Err(NotAnswered::Refused { code, outcome, .. }) => {
            return (fill(labels.runners_health_refused, &[code, outcome]), true, Vec::new())
        }
        Err(NotAnswered::Unknown(why)) => return (fill(labels.runners_health_unknown, &[why]), true, Vec::new()),
    };
    let Some(row) = checked.runners.iter().find(|row| row.runner == runner.runner) else {
        return (labels.runners_health_absent.to_owned(), true, Vec::new());
    };
    let files = row.files.iter().map(|file| file_line(file, labels)).collect();
    match row.worst() {
        Some(worst) => {
            let said = fill(
                labels.runners_health_bad,
                &[
                    &row.files.len().to_string(),
                    &row.failing().to_string(),
                    &place_said(worst, labels),
                    &worst.path,
                    &state_said(worst, labels),
                ],
            );
            (said, true, files)
        }
        // Every file passes, yet the check says it does not: as the Lab answered, not known.
        None if !row.ok => (fill(labels.runners_health_unknown, &["ok false, every file ok"]), true, files),
        None => (labels.runners_health_ok.to_owned(), false, files),
    }
}

/// A runner's label and the program's own name and version when read, beside its identifier; the
/// name once when the label is that name.
fn subtitle(label: Option<&str>, described: Option<&Described>) -> String {
    let mut parts: Vec<String> = label.map(str::to_owned).into_iter().collect();
    if let Some(described) = described.filter(|described| described.read) {
        let name = described.name.as_deref().filter(|name| Some(*name) != label);
        let named = [name, described.version.as_deref()].into_iter().flatten().collect::<Vec<_>>();
        if !named.is_empty() {
            parts.push(named.join(" "));
        }
    }
    parts.join(" · ")
}

/// L1: the application a runner is attached to, its kind and its folder; or, amber (`true`), that
/// it is attached to none, which no application may use.
fn attached_said(runner: &RunnerListed, labels: &Labels) -> (String, bool) {
    let kind = runner.kind.as_deref().unwrap_or("?");
    match (&runner.instance, &runner.home) {
        (Some(alias), Some(home)) => (fill(labels.runners_attached, &[alias, kind, home]), false),
        (Some(alias), None) => (fill(labels.runners_attached_no_home, &[alias, kind]), false),
        (None, _) => (labels.runners_unattached.to_owned(), true),
    }
}

/// One runner's row; with `l1`, the application it is attached to.
fn row_view(
    runner: &RunnerListed,
    listed: &Listed,
    check: &Result<Checked, NotAnswered>,
    open: bool,
    l1: bool,
    labels: &Labels,
) -> RunnerView {
    let (attached, attached_warning) = if l1 { attached_said(runner, labels) } else { (String::new(), false) };
    let program = if runner.program_sha256_written { labels.runners_program } else { labels.runners_program_unhashed };
    let lines = [
        fill(labels.runners_line_in_effect, &[&in_effect_said(&runner.in_effect, labels)]),
        fill(program, &[&runner.program]),
        access_said(&runner.device_access, labels),
        longest_said(runner.max_ms, labels),
        fill(labels.runners_files, &[&runner.files.to_string(), &runner.files_sha256_written.to_string()]),
        last_run_line(runner, listed, labels),
    ];
    let (health, health_failed, files) = health(runner, check, labels);
    RunnerView {
        runner: runner.runner.as_str().into(),
        title: runner.runner.as_str().into(),
        subtitle: subtitle(runner.label.as_deref(), runner.describe.as_ref()).into(),
        lines: lines.join("\n").into(),
        health: health.into(),
        health_failed,
        files_offered: !files.is_empty(),
        files_open: open,
        files: if open { files.join("\n").into() } else { SharedString::new() },
        attached: attached.into(),
        attached_warning,
    }
}

// ---------------------------------------------------------------------------------------------
// The panel of a change.

/// What the panel shows of an answer: its lines, red or amber; in amber what must be read; a
/// restart's command and its warning; the Lab's own words.
#[derive(Default)]
pub(super) struct AnswerView {
    pub(super) text: Vec<String>,
    pub(super) failed: bool,
    pub(super) warning: bool,
    pub(super) amber: Vec<String>,
    pub(super) restart: String,
    pub(super) restart_warning: bool,
    pub(super) lab: Vec<String>,
}

/// The program's own name and version, or that they were not both read.
fn described_line(described: &Described, labels: &Labels) -> String {
    match (described.read, &described.name, &described.version) {
        (true, Some(name), Some(version)) => fill(labels.runners_plan_described, &[name, version]),
        _ => {
            let mut line = fill(labels.runners_plan_described_unread, &[&described.file]);
            if let Some(cause) = &described.cause {
                line.push_str(&fill(labels.runners_file_cause, &[cause]));
            }
            line
        }
    }
}

/// What a plan says the entry would be, and what it found.
fn shown_lines(shown: &ChangeShown, labels: &Labels) -> Vec<String> {
    let mut lines = vec![match &shown.declared_id {
        Some(declared) if *declared != shown.runner => fill(labels.runners_plan_runner_declared, &[&shown.runner, declared]),
        _ => fill(labels.runners_plan_runner, &[&shown.runner]),
    }];
    if let Some(label) = &shown.label {
        lines.push(fill(labels.runners_plan_label, &[label]));
    }
    if let Some(described) = &shown.describe {
        lines.push(described_line(described, labels));
    }
    // L1: where the entry belongs, as the change leaves it (a removal's as it was); a Lab before L1
    // names none of it.
    if let Some(kind) = &shown.kind {
        lines.push(fill(labels.runners_plan_kind, &[kind]));
        lines.push(match &shown.instance {
            Some(alias) => fill(labels.runners_plan_instance, &[alias]),
            None => labels.runners_plan_unattached.to_owned(),
        });
    }
    if let Some(home) = &shown.home {
        lines.push(fill(labels.runners_plan_home, &[home]));
    }
    if let Some(entry) = &shown.entry {
        let program = if entry.program_sha256_written { labels.runners_program } else { labels.runners_program_unhashed };
        lines.push(fill(program, &[&entry.program]));
        lines.push(if entry.args.is_empty() {
            labels.runners_plan_no_args.to_owned()
        } else {
            fill(labels.runners_plan_args, &[&entry.args.join(" ")])
        });
        // `{home}` as written (Runtime 0.12.194): the program's folder, filled in at each start.
        if entry.args.iter().any(|arg| arg.contains("{home}")) {
            lines.push(labels.runners_plan_home_note.to_owned());
        }
        lines.push(match entry.bytes {
            Some(bytes) => fill(
                labels.runners_plan_files,
                &[&entry.files.to_string(), &bytes.to_string(), &entry.files_sha256_written.to_string()],
            ),
            // The Lab gave no byte count (`null`): the files and their digests alone.
            None => fill(
                labels.runners_plan_files_unsized,
                &[&entry.files.to_string(), &entry.files_sha256_written.to_string()],
            ),
        });
        lines.push(if entry.file_list == "kept" { labels.runners_plan_kept } else { labels.runners_plan_listed }.to_owned());
        lines.push(access_said(&entry.device_access, labels));
        lines.push(longest_said(entry.max_ms, labels));
    }
    for matched in &shown.matched_files {
        lines.push(fill(labels.runners_plan_matched, &[&matched.item, &matched.count.to_string()]));
    }
    for matched in &shown.matched_exclude {
        lines.push(fill(labels.runners_plan_excluded, &[&matched.item, &matched.count.to_string()]));
    }
    for item in &shown.exclude_unmatched {
        lines.push(fill(labels.runners_plan_exclude_unmatched, &[item]));
    }
    for passed in &shown.passed_over {
        lines.push(fill(labels.runners_plan_passed_over, &[&passed.place, &passed.why]));
    }
    if let Some(changes) = &shown.changes {
        if changes.changed.is_empty() && changes.added.is_empty() && changes.removed.is_empty() {
            lines.push(labels.runners_plan_no_changes.to_owned());
        }
        lines.extend(changes.changed.iter().map(|path| fill(labels.runners_plan_changed, &[path])));
        lines.extend(changes.added.iter().map(|path| fill(labels.runners_plan_added, &[path])));
        lines.extend(changes.removed.iter().map(|path| fill(labels.runners_plan_removed, &[path])));
    }
    if let Some(work_dir) = &shown.work_dir {
        let there = if work_dir.exists { labels.runners_work_dir_exists } else { labels.runners_work_dir_absent };
        lines.push(fill(labels.runners_plan_work_dir, &[&work_dir.path, there]));
    }
    if let Some(named_by) = &shown.named_by {
        if named_by.packages.is_empty() {
            lines.push(labels.runners_plan_named_by_none.to_owned());
        } else {
            lines.push(labels.runners_plan_named_by.to_owned());
            lines.extend(named_by.packages.iter().map(|(game, package)| fill(labels.runners_plan_named_by_row, &[game, package])));
        }
        lines.extend(named_by.unread.iter().map(|path| fill(labels.runners_plan_named_by_unread, &[path])));
    }
    lines.extend(shown.warnings.iter().map(|warning| fill(labels.runners_warning, &[warning])));
    lines
}

/// What must be read before a confirm, or what took effect with a change, in amber: what a link led
/// out of its folder, the other runners that take effect with it, or that the Runtime was not read.
fn amber_lines(shown: &ChangeShown, done: bool, labels: &Labels) -> Vec<String> {
    let mut lines = Vec::new();
    if !shown.outside.is_empty() {
        lines.push(labels.runners_outside_head.to_owned());
        lines.extend(
            shown.outside.iter().map(|outside| fill(labels.runners_outside_row, &[&outside.item, &outside.place, &outside.path])),
        );
    }
    match &shown.also_takes_effect {
        Also::Rows(rows) if !rows.is_empty() => {
            lines.push(if done { labels.runners_also_done_head } else { labels.runners_also_head }.to_owned());
            for row in rows {
                let change = match row.change.as_str() {
                    "add" => labels.runners_also_add.to_owned(),
                    "remove" => labels.runners_also_remove.to_owned(),
                    "update" => labels.runners_also_update.to_owned(),
                    other => fill(labels.runners_also_other, &[other]),
                };
                lines.push(fill(labels.runners_also_row, &[&row.runner, &change]));
            }
        }
        Also::NotRead => lines.push(labels.runners_also_unread.to_owned()),
        Also::Rows(_) | Also::NotAsked => {}
    }
    lines
}

/// L1: a part of an entry a refusal names, in words, counted from 1 for a person.
pub(super) fn part_said(part: &EntryPart, labels: &Labels) -> String {
    match part {
        EntryPart::Home => labels.runners_part_home.to_owned(),
        EntryPart::Program => labels.runners_part_program.to_owned(),
        EntryPart::File(n) => fill(labels.runners_part_file, &[&(n + 1).to_string()]),
        EntryPart::Arg(n) => fill(labels.runners_part_arg, &[&(n + 1).to_string()]),
        EntryPart::Other(pointer) => fill(labels.runners_part_other, &[pointer]),
    }
}

/// L1: a refusal of where a runner belongs or of the copy it is, by its members (`Refusal::place`):
/// for `runner_home_in_use` the pointer `/home` says the folder given is another application's copy,
/// any other that a part of the entry still names that copy.
fn refusal_place_said(place: &PlaceRefusal, labels: &Labels) -> String {
    let mark = |value: &Option<String>| value.clone().unwrap_or_else(|| "?".to_owned());
    let part_of = |named: &Option<EntryPart>| named.as_ref().map_or_else(|| "?".to_owned(), |named| part_said(named, labels));
    match place {
        PlaceRefusal::CopyTaken { alias: Some(alias), path, .. } => fill(labels.runners_copy_taken, &[alias, &mark(path)]),
        PlaceRefusal::CopyTaken { alias: None, runner, path } => {
            fill(labels.runners_copy_taken_unattached, &[&mark(runner), &mark(path)])
        }
        PlaceRefusal::CopyNamed { part, alias: Some(alias), path, .. } => {
            fill(labels.runners_copy_named, &[&part_said(part, labels), alias, &mark(path)])
        }
        PlaceRefusal::CopyNamed { part, alias: None, runner, path } => {
            fill(labels.runners_copy_named_unattached, &[&part_said(part, labels), &mark(runner), &mark(path)])
        }
        PlaceRefusal::KindTaken { alias, runner } => fill(labels.runners_kind_taken, &[&mark(alias), &mark(runner)]),
        PlaceRefusal::Unrelated { part: None, runner, path } => fill(labels.runners_home_unrelated, &[&mark(path), &mark(runner)]),
        PlaceRefusal::Unrelated { part: named, path, .. } => {
            fill(labels.runners_home_unrelated_named, &[&mark(path), &part_of(named)])
        }
        PlaceRefusal::FileChanged { path, expected, actual, .. } => {
            fill(labels.runners_file_changed, &[&mark(path), &mark(expected), &mark(actual)])
        }
        PlaceRefusal::LeftNamed { part: named, path, .. } => fill(labels.runners_home_left_named, &[&part_of(named), &mark(path)]),
        PlaceRefusal::NoApplication { alias } => fill(labels.runners_no_application, &[&mark(alias)]),
    }
}

/// A refusal in words, by its code.
fn refusal_said(refusal: &Refusal, labels: &Labels) -> String {
    let or_mark = |value: &Option<String>| value.clone().unwrap_or_else(|| "?".to_owned());
    // L1 (Runtime 0.12.194): where a runner belongs, by its members.
    if let Some(place) = refusal.place() {
        return refusal_place_said(&place, labels);
    }
    // External runners R1 (Runtime 0.12.194): one copy of a program registered twice, and two
    // runners of one kind on one application, as the configuration's check refuses them (runtime-
    // config `codes.rs:175-181` at 36e96c4a), in the same words.
    let problem = refusal.problem.as_deref();
    match refusal.code.as_str() {
        _ if problem == Some("runner_home_shared") => {
            fill(labels.runners_refused_home_shared, &["runner_home_shared"])
        }
        _ if problem == Some("runner_kind_repeated") => {
            fill(labels.runners_refused_kind_repeated, &["runner_kind_repeated"])
        }
        "runner_exists" => fill(labels.runners_refused_exists, &[&or_mark(&refusal.runner)]),
        "runner_declaration_invalid" => match refusal.json_pointer.as_deref() {
            Some("") => labels.runners_refused_invalid_entry.to_owned(),
            Some(pointer) => fill(labels.runners_refused_invalid, &[pointer]),
            None => fill(labels.runners_refused_other, &[&refusal.code]),
        },
        "runner_file_unmatched" => {
            fill(labels.runners_refused_unmatched, &[&or_mark(&refusal.json_pointer), &or_mark(&refusal.path)])
        }
        "runner_files_too_many" => fill(
            labels.runners_refused_too_many,
            &[&refusal.count.map_or_else(|| "?".to_owned(), |n| n.to_string()), &refusal.limit_count.map_or_else(|| "?".to_owned(), |n| n.to_string())],
        ),
        "runner_entry_changed" => labels.runners_refused_changed.to_owned(),
        "runner_not_registered" => fill(labels.runners_refused_not_registered, &[&or_mark(&refusal.runner)]),
        code if refusal.argument.is_some() => fill(
            labels.runners_refused_usage,
            &[code, &or_mark(&refusal.argument), refusal.argument_problem.as_deref().unwrap_or("")],
        ),
        code => fill(labels.runners_refused_other, &[code]),
    }
}

/// A command line a person can run: the program, then each word, those with a space quoted.
fn command_line(program: &Path, words: &[String]) -> String {
    std::iter::once(program.display().to_string())
        .chain(words.iter().cloned())
        .map(|word| if word.is_empty() || word.contains(' ') { format!("\"{word}\"") } else { word })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a finished change says.
fn changed_view(changed: &Changed, labels: &Labels) -> AnswerView {
    let done = match (changed.runtime_running, changed.applied) {
        (true, Some(true)) => labels.runners_done_applied,
        (true, Some(false)) => labels.runners_done_already,
        (true, None) => labels.runners_done_unclear,
        (false, _) => labels.runners_done_stopped,
    };
    let mut text = vec![done.to_owned()];
    // Which tasks their own rule still keeps paused, not known (`null`): said, never taken for none.
    if changed.paused_tasks.is_none() {
        text.push(labels.runners_paused_unclear.to_owned());
    }
    if let Some(backup) = &changed.backup {
        text.push(fill(labels.runners_done_backup, &[backup]));
    }
    text.extend(shown_lines(&changed.shown, labels));
    AnswerView { text, amber: amber_lines(&changed.shown, true, labels), ..AnswerView::default() }
}

/// What the Lab answered a plan or a change, by the Lab `program` that ran it. The command lines
/// of the Lab a person would run themselves (a restart's `config replace`, an interrupted
/// change's next steps), which the console never runs, show only with `entries`
/// (`Ui::lab_entries_shown`); without, the words say where the switch is that shows them.
fn answer_view(answer: &ChangeAnswer, program: &Path, labels: &Labels, entries: bool) -> AnswerView {
    let lab = |outcome: &String| vec![fill(labels.runners_lab_outcome, &[outcome.as_str()])];
    match answer {
        ChangeAnswer::Planned(planned) => planned_view(planned, labels),
        ChangeAnswer::Unchanged(planned) => {
            let mut text = vec![labels.runners_done_unchanged.to_owned()];
            text.extend(shown_lines(&planned.shown, labels));
            AnswerView { text, ..AnswerView::default() }
        }
        ChangeAnswer::Changed(changed) => changed_view(changed, labels),
        ChangeAnswer::NeedsRestart { code, problem, next, outcome } => {
            let codes = match problem {
                Some(problem) => format!("{code}, {problem}"),
                None => code.clone(),
            };
            if !entries {
                return AnswerView {
                    text: vec![fill(labels.runners_restart_head_plain, &[&codes])],
                    warning: true,
                    lab: lab(outcome),
                    ..AnswerView::default()
                };
            }
            AnswerView {
                text: vec![fill(labels.runners_restart_head, &[&codes])],
                warning: true,
                restart: command_line(program, next),
                restart_warning: true,
                lab: lab(outcome),
                ..AnswerView::default()
            }
        }
        // Refused, naming which instances, and no more: what to do is to wait for those runs. No
        // restart command or line, even when the Lab names `config replace`.
        ChangeAnswer::InUse { aliases, runners, outcome } => {
            let mut text = vec![fill(labels.runners_in_use, &[&aliases.join(", ")])];
            if !runners.is_empty() {
                text.push(fill(labels.runners_in_use_runners, &[&runners.join(", ")]));
            }
            AnswerView { text, failed: true, lab: lab(outcome), ..AnswerView::default() }
        }
        ChangeAnswer::Unchecked { failed_checks, outcome } => AnswerView {
            text: vec![fill(labels.runners_unchecked, &[&failed_checks.join(", ")])],
            warning: true,
            lab: lab(outcome),
            ..AnswerView::default()
        },
        ChangeAnswer::Interrupted { operation_id, next, outcome } => {
            let id = operation_id.as_deref().unwrap_or("?");
            let text = if entries {
                let mut text = vec![fill(labels.runners_interrupted, &[id])];
                text.extend(next.iter().map(|(_, words)| fill(labels.runners_next_step, &[&command_line(program, words)])));
                text
            } else {
                vec![fill(labels.runners_interrupted_plain, &[id])]
            };
            AnswerView { text, failed: true, lab: lab(outcome), ..AnswerView::default() }
        }
        ChangeAnswer::Refused(refusal) => {
            let mut words = lab(&refusal.outcome);
            if let Some(message) = &refusal.message {
                words.push(fill(labels.runners_lab_message, &[message]));
            }
            AnswerView { text: vec![refusal_said(refusal, labels)], failed: true, lab: words, ..AnswerView::default() }
        }
        ChangeAnswer::Unknown(why) => {
            AnswerView { text: vec![fill(labels.runners_change_unknown, &[why])], failed: true, ..AnswerView::default() }
        }
    }
}

/// What a plan says: the entry, what it found, whether it would change anything; in amber what must
/// be read before the confirm.
fn planned_view(planned: &Planned, labels: &Labels) -> AnswerView {
    let mut text = shown_lines(&planned.shown, labels);
    text.push(fill(labels.runners_config, &[&planned.config.path, &in_effect_said(&planned.config.in_effect, labels)]));
    if planned.unchanged {
        text.push(labels.runners_plan_unchanged.to_owned());
    }
    AnswerView { text, amber: amber_lines(&planned.shown, false, labels), ..AnswerView::default() }
}

/// What a plan or a change came to, as the panel shows it.
pub(super) fn came_view(run: &Result<ChangeRun, String>, labels: &Labels, lang: Lang, entries: bool) -> AnswerView {
    let failed = |text: String| AnswerView { text: vec![text], failed: true, ..AnswerView::default() };
    let warning = |text: String| AnswerView { text: vec![text], warning: true, ..AnswerView::default() };
    match run {
        Err(why) => failed(fill(labels.runners_change_failed, &[why])),
        Ok(ChangeRun::NotThisRoot) => warning(labels.runners_change_not_this_root.to_owned()),
        Ok(ChangeRun::NotRun(InstallState::Unreadable(why))) => failed(fill(labels.runners_change_unreadable, &[why])),
        Ok(ChangeRun::NotRun(InstallState::Unfinished { .. })) => warning(labels.runners_change_unfinished.to_owned()),
        Ok(ChangeRun::NotRun(InstallState::Working | InstallState::Idle)) => warning(labels.runners_change_working.to_owned()),
        Ok(ChangeRun::NoLab(None)) => failed(labels.runners_change_no_lab.to_owned()),
        Ok(ChangeRun::NoLab(Some(why))) => failed(fill(labels.runners_change_lab_unknown, &[why.in_lang(lang)])),
        Ok(ChangeRun::Refused(why)) => failed(fill(labels.runners_change_words, &[why.in_lang(lang)])),
        Ok(ChangeRun::LeftRunning { why, .. }) => {
            failed(format!("{}: {}", labels.runners_change_left_running, why.in_lang(lang)))
        }
        Ok(ChangeRun::Ran { program, answer, .. }) => answer_view(answer, program, labels, entries),
    }
}

/// What the window shows of the panel of a change: its words, its folders' rows, an add's
/// identifier field (one row with the text typed; none for another change), L1's choices and the
/// program's folder's field (one row while it is asked).
struct EditShown {
    data: RunnerEditData,
    folders: Vec<RunnerFolderView>,
    id_field: Vec<SharedString>,
    choices: Vec<AddChoice>,
    home_field: Vec<SharedString>,
}

/// L1: an add's applications to pick from, each with the kinds attached to it; an attach's copies,
/// those attached to none, each with its program and its folder as the list has them. Their
/// caption, and why there are none.
fn choices_of(edit: &Edit, listed: Option<&Listed>, labels: &Labels) -> (Vec<AddChoice>, String, String) {
    let choice = |key: &str, title: String, note: String, selected: bool| AddChoice {
        key: key.into(),
        title: title.into(),
        note: note.into(),
        why: SharedString::new(),
        warning: false,
        enabled: true,
        selected,
    };
    match &edit.what {
        EditWhat::Add if edit.attach => {
            let applications = listed.and_then(|listed| listed.instances.as_ref());
            let rows: Vec<AddChoice> = applications
                .into_iter()
                .flatten()
                .map(|application| {
                    let kinds: Vec<&str> = application.runners.iter().map(|runner| runner.kind.as_str()).collect();
                    let note = if kinds.is_empty() {
                        labels.runners_application_empty.to_owned()
                    } else {
                        fill(labels.runners_application_kinds, &[&kinds.join(", ")])
                    };
                    let selected = edit.instance.as_deref() == Some(application.instance.as_str());
                    choice(application.instance.as_str(), application.instance.clone(), note, selected)
                })
                .collect();
            let none = if rows.is_empty() { labels.runners_no_applications.to_owned() } else { String::new() };
            (rows, labels.runners_choose_application.to_owned(), none)
        }
        EditWhat::Attach { .. } => {
            let rows: Vec<AddChoice> = listed
                .map(Listed::unattached)
                .unwrap_or_default()
                .into_iter()
                .map(|runner| {
                    let named = subtitle(runner.label.as_deref(), runner.describe.as_ref());
                    let title = if named.is_empty() { runner.runner.clone() } else { format!("{} · {named}", runner.runner) };
                    let mut note = fill(labels.runners_program, &[&runner.program]);
                    if let Some(home) = &runner.home {
                        note.push('\n');
                        note.push_str(&fill(labels.runners_plan_home, &[home]));
                    }
                    let selected = edit.picked.as_ref().is_some_and(|(picked, _)| *picked == runner.runner);
                    choice(runner.runner.as_str(), title, note, selected)
                })
                .collect();
            let none = if rows.is_empty() { labels.runners_here_no_copy.to_owned() } else { String::new() };
            (rows, labels.runners_choose_copy.to_owned(), none)
        }
        _ => (Vec::new(), String::new(), String::new()),
    }
}

fn edit_view(panel: &RunnersPanel, labels: &Labels, entries: bool) -> EditShown {
    let Some(edit) = &panel.edit else {
        return EditShown {
            data: RunnerEditData::default(),
            folders: Vec::new(),
            id_field: Vec::new(),
            choices: Vec::new(),
            home_field: Vec::new(),
        };
    };
    let lang = lang_of(labels);
    let free = edit.out.is_none() && edit.dialog.is_none();
    let mut data = RunnerEditData {
        shown: true,
        pick_enabled: free,
        close_enabled: edit.out.is_none(),
        ack: edit.ack,
        from_rules: edit.of.is_some(),
        ..RunnerEditData::default()
    };
    let shown_home = |runner: &str| {
        listed(panel).and_then(|listed| listed.runner(runner)).and_then(|row| row.home.clone()).unwrap_or_else(|| "?".to_owned())
    };
    let (title, confirm, note) = match &edit.what {
        EditWhat::Add if edit.attach => (labels.runners_add_title.to_owned(), labels.runners_confirm_add, labels.runners_add_attach_note.to_owned()),
        EditWhat::Add => (labels.runners_add_title.to_owned(), labels.runners_confirm_add, String::new()),
        EditWhat::Update { runner, .. } => (
            fill(labels.runners_update_title, &[runner]),
            labels.runners_confirm_update,
            labels.runners_update_note.to_owned(),
        ),
        // L1: taken off from an application's Auto Rules: the entry and its application together.
        EditWhat::Remove { runner } if edit.of.is_some() => (
            fill(labels.runners_detach_title, &[runner, edit.of.as_deref().unwrap_or("?")]),
            labels.runners_confirm_detach,
            labels.runners_detach_note.to_owned(),
        ),
        EditWhat::Remove { runner } => {
            (fill(labels.runners_remove_title, &[runner]), labels.runners_confirm_remove, labels.runners_remove_note.to_owned())
        }
        EditWhat::Attach { alias } => {
            (fill(labels.runners_attach_title, &[alias]), labels.runners_confirm_attach, labels.runners_attach_note.to_owned())
        }
        EditWhat::Home { runner } => (
            fill(labels.runners_home_title, &[runner]),
            labels.runners_confirm_home,
            fill(labels.runners_home_note, &[&shown_home(runner.as_str())]),
        ),
    };
    data.title = title.into();
    data.confirm_label = confirm.into();
    data.note = note.into();
    let (choices, caption, none) = choices_of(edit, listed(panel), labels);
    data.choices_caption = caption.into();
    data.choices_note = none.into();
    let home_field = if edit.home_asked() { vec![edit.home.as_str().into()] } else { Vec::new() };
    data.redeclare_offered = matches!(edit.what, EditWhat::Update { again: false, .. });
    data.declaration_shown = edit.declared();
    if edit.declared() {
        match &edit.declaration {
            None => data.declaration = labels.runners_no_declaration.into(),
            Some((path, read)) => {
                data.declaration = fill(labels.runners_declaration_line, &[&path.display().to_string()]).into();
                match read {
                    Err(why) => {
                        data.declaration_note = fill(labels.runners_declaration_unread, &[why.in_lang(lang)]).into();
                        data.declaration_failed = true;
                    }
                    Ok(declaration) if declaration.folders.is_empty() => {
                        data.declaration_note = labels.runners_declaration_no_folder.into();
                    }
                    Ok(declaration) => {
                        let id = declaration.id.as_deref().unwrap_or("?");
                        let count = declaration.folders.len().to_string();
                        data.declaration_note = fill(labels.runners_declaration_asks, &[id, &count]).into();
                    }
                }
            }
        }
    }
    let id_field = if matches!(edit.what, EditWhat::Add) {
        let own = match &edit.declaration {
            Some((_, Ok(declaration))) => Some(declaration.id.as_deref()),
            _ => None,
        };
        data.id_note = match (edit.id_given(), own) {
            (Some(id), _) => fill(labels.runners_id_typed, &[&id]),
            (None, Some(Some(own))) => fill(labels.runners_id_declared, &[own]),
            (None, Some(None)) => labels.runners_id_none.to_owned(),
            (None, None) => labels.runners_id_unknown.to_owned(),
        }
        .into();
        vec![edit.id.as_str().into()]
    } else {
        Vec::new()
    };
    if let Some(why) = &edit.dialog_failed {
        data.dialog_failed = fill(labels.runners_dialog_failed, &[why]).into();
    }
    let list_out = panel.out.is_some();
    match edit.ready(list_out, false) {
        Ok(_) => data.plan_enabled = true,
        Err(off) => data.plan_off = off_said(&off, edit, labels).into(),
    }
    match edit.ready(list_out, true) {
        Ok(_) => data.confirm_enabled = true,
        Err(off) => data.confirm_off = off_said(&off, edit, labels).into(),
    }
    if let Some(out) = &edit.out {
        let since = acui_rows::format_minute(out.since_ms);
        let doing = if out.confirm { labels.runners_writing } else { labels.runners_planning };
        data.progress = fill(doing, &[&since]).into();
    }
    if let Some((_, run)) = &edit.came {
        let view = came_view(run, labels, lang, entries);
        data.answer = view.text.join("\n").into();
        data.answer_failed = view.failed;
        data.answer_warning = view.warning;
        data.amber = view.amber.join("\n").into();
        data.restart = view.restart.into();
        if view.restart_warning {
            data.restart_warning = labels.runners_restart_warning.into();
        }
        data.lab = view.lab.join("\n").into();
    }
    data.ack_shown = matches!(edit.planned(), Some(ChangeAnswer::Planned(planned)) if ack_needed(&planned.shown));
    let folders = edit
        .folders
        .iter()
        .map(|(name, folder)| RunnerFolderView { name: name.as_str().into(), path: folder.as_str().into() })
        .collect();
    EditShown { data, folders, id_field, choices, home_field }
}

/// Why a plan or the confirm cannot be sent, in words; nothing while one runs, which the panel says
/// in its place.
fn off_said(off: &Off, edit: &Edit, labels: &Labels) -> String {
    match off {
        Off::Busy if edit.out.is_some() => String::new(),
        Off::Busy => labels.runners_plan_off_busy.to_owned(),
        Off::Declaration => labels.runners_plan_off_declaration.to_owned(),
        Off::Folders => labels.runners_plan_off_folders.to_owned(),
        Off::Instance => labels.runners_plan_off_instance.to_owned(),
        Off::Pick => labels.runners_plan_off_pick.to_owned(),
        Off::Home => labels.runners_plan_off_home.to_owned(),
        Off::Plan => labels.runners_confirm_off_plan.to_owned(),
        Off::Unchanged => labels.runners_confirm_off_unchanged.to_owned(),
        Off::Ack => labels.runners_confirm_off_ack.to_owned(),
    }
}
