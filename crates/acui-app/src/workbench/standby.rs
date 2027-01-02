// SPDX-License-Identifier: GPL-3.0-only
//! The standby section of an application's rules panel (Workflow #526 standby, Runtime
//! 0.12.193): which package the application rests by in place of going home, through the root's own
//! Lab (`acui_source::standby`: `standby`, `standby set`, `standby clear`, each as `Lab-救急`), as the
//! Settings page's external runners are read and changed (`super::runners`). It shows under the
//! panel's other rules while the panel shows them and the Runtime declares the rows' revision,
//! `actingd-config` 70 (`AccountRules::standby`); otherwise nothing of it shows.
//!
//! **The read** runs on a thread of its own (`THREAD`) when the section first shows for an
//! application, on its "Read Again", with the switch that lists the packages it may not name too
//! (`--all`), and after every change the Lab answered; one at a time and never on a clock. The
//! window's thread never waits for it. It shows the configured package, or that none is set;
//! whether the application ever rests under its idle action; the packages
//! it may name as a list to pick from, each by its title in the console's language (another's when
//! it has none in it, its id when it has no title) with its id and the time one run may take; with
//! the switch, those it may not in grey with the rule each breaks; that the game's packages register
//! none, or why none could be listed. Whatever is not read is said with its code, never as an empty
//! list.
//!
//! **The two buttons**, one press each and no hold: 「用这个待机包」 names the package picked
//! (`standby set`), and 「清除待机包设置」 clears it (`standby clear`), each with the settings'
//! version the read answered (`--expected-version`, the exact integer). Before the first is pressed
//! the section says in amber when it will change the idle action too: the action now, and that it
//! becomes resting at home. One change at a time, none while a read is out, and none while another
//! change of settings holds the panel's rules. Its answer says each key it changed in words, and the
//! section reads again; settings at another version than the one read change nothing, and are read
//! again and said so; a package the Runtime refuses is said by the rule it breaks. A change answered
//! counts as a write for the console's own reads (`super::wrote`), so its settings show it.
//!
//! **What the Runtime holds now** (Workflow #526 standby read, Runtime 0.12.205): under the
//! configured package, read-only, the newest `Status` of the same Runtime says whether the
//! application rests and on what, the standby package set aside and until when, the next work and
//! the member its device rests on (`live_lines`). It is asked only of a Runtime whose own build
//! manifest declares `runtime-client` 53. A status whose idle check was busy keeps the lines shown,
//! with a grey note that says so; it is never shown as not resting. The phones page and the shared
//! device's section say the same of their rows (`device_rest`).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use acui_source::external_runners::{max_time, MaxTime};
use acui_source::install_guard::InstallState;
use acui_source::standby::{
    change_standby, read_standby, Application, Change, ChangeAnswer, ChangedKey, Context, KeyChange, Lang,
    Listed, NotAnswered, NotRun, Package, RowRun, Said, Unfit, RESTS_AT_HOME,
};
use acui_source::workbench::standby_state::{self, Beside, Say, StandbyAnswer};
use acui_source::workbench::{InstanceLive, SettingName, ShownValue};
use slint::SharedString;

use super::model::Model;
use super::paint::{now_ms, sync};
use super::read::panic_message;
use super::settings::value_words;
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, Labels, Language, EN, ZH};
use crate::ui::Ui;
use crate::{AddChoice, StandbyData};

/// The thread a read or a change runs on, and what the technical log's lines of the section are
/// under.
pub const THREAD: &str = "acui-standby";

/// The application whose rules the panel shows, as the section is of it: its instance id, which
/// the Lab is asked by, and its alias, for the log; `held` while another change of settings holds
/// the panel's rules (`AccountRules::hold`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub context: Context,
    pub held: bool,
}

/// The section: the application it is of, the read out and the newest that came, the package
/// picked, and the change out and what the last came to. In the workbench's `Model`.
#[derive(Default)]
pub struct StandbyPanel {
    /// The application the section shows now; `None` while it shows none.
    target: Option<Arc<Context>>,
    held: bool,
    closing: bool,
    /// How many reads were asked this run: each is told by its number.
    asked: u64,
    /// The read out, by its number: at most one.
    out: Option<u64>,
    /// The newest read of the target that came, or why none could be.
    came: Option<Came>,
    /// Whether the reads ask for the packages it may not name too (`--all`).
    all: bool,
    /// The package picked, by its id.
    picked: Option<String>,
    /// How many changes were asked this run.
    changes_asked: u64,
    /// The change out: at most one, of whatever application.
    change_out: Option<ChangeOut>,
    /// What the last change of the target came to.
    change_came: Option<ChangeCame>,
}

/// Why there is no installation folder to run the Lab in.
enum NoRoot {
    /// The console's settings cannot be read (the red bar above says why).
    Settings,
    /// The console's paths lead to no installation folder: the check that failed, in its words.
    Tools(String),
}

/// What the newest read came to.
enum Came {
    Stale,
    NoRoot(NoRoot),
    Read(Result<RowRun<Result<Listed, NotAnswered>>, NotRun>),
    /// The thread to read on did not start, or the read panicked.
    Failed(String),
}

impl StandbyPanel {
    pub(super) fn changing(&self) -> bool {
        self.change_out.is_some()
    }
}

/// A change out: its number, the application it is of, and since when.
struct ChangeOut {
    seq: u64,
    // None after leaving this editor. The weak version may expire earlier if
    // the settings lane sees the resulting version before the Lab answers.
    context: Option<Weak<Context>>,
    since_ms: u64,
}

/// What a change came to: whether it was a clear; its run, or why none came (no installation
/// folder, no thread, a panic), in both languages.
struct ChangeCame {
    clear: bool,
    run: Result<Result<RowRun<ChangeAnswer>, NotRun>, Said>,
}

/// A change that ran on no thread, or whose thread panicked: whether it was done is not known.
fn thread_failed(why: &str) -> Said {
    Said::new(fill(ZH.runners_change_failed, &[why]), fill(EN.runners_change_failed, &[why]))
}

/// Where the Lab is run: the installation folder the console's paths lead to, as the workbench's
/// tools find it, and the state root of its Runtime.
fn place(ui: &Ui) -> Result<(PathBuf, PathBuf), NoRoot> {
    let launcher = ui.launcher.as_ref().map_err(|_| NoRoot::Settings)?;
    let paths = launcher.tool_paths().map_err(|issue| NoRoot::Tools(issue.to_string()))?;
    Ok((paths.root, launcher.state_root.clone()))
}

/// The application's read, when the newest one answered.
fn listed(panel: &StandbyPanel) -> Option<&Listed> {
    match &panel.came {
        Some(Came::Read(Ok(RowRun { answer: Ok(listed), .. }))) => Some(listed),
        _ => None,
    }
}

/// The section of the application `target` names, as the rules panel shows it now (`None`: it shows
/// none). A different connection, application or settings version starts a new read.
/// A temporary hold alone does not invalidate a read or authorize a change.
pub fn follow(ui: &Ui, target: Option<Target>) {
    let read = {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        panel.held = target.as_ref().is_some_and(|target| target.held);
        let next = target.filter(|_| !panel.closing).map(|target| target.context);
        let changed = panel.target.as_deref() != next.as_ref();
        if changed {
            let same_app = matches!((panel.target.as_deref(), next.as_ref()), (Some(old), Some(new)) if old.same_app(new));
            if !same_app {
                if let Some(out) = &mut panel.change_out {
                    out.context = None;
                }
            }
            panel.target = next.map(Arc::new);
            // Another application, or none: a read out of the one before is let go when it lands.
            panel.out = None;
            panel.came = None;
            panel.all = false;
            panel.picked = None;
            // Keep a refusal or an unconfirmed outcome visible through the ensuing reread.
            // A success belongs only to the resulting version, never to a later change.
            if !same_app || matches!(&panel.change_came, Some(ChangeCame {
                run: Ok(Ok(RowRun { answer: ChangeAnswer::Changed(result), .. })), ..
            }) if result.config_version != panel.target.as_ref().and_then(|app| app.version)) {
                panel.change_came = None;
            }
        }
        changed && panel.target.is_some() && panel.change_out.is_none()
    };
    if read {
        ask(ui);
    } else {
        paint(ui);
    }
}

/// Invalidate a submission still waiting for the install guard, including during a fade.
pub fn closing(ui: &Ui, closing: bool) {
    ui.model.borrow_mut().standby_panel_mut().closing = closing;
    if closing {
        follow(ui, None);
    } else {
        super::paint::rescue(ui);
    }
}

/// The section's "Read Again", or a read after a change or with the switch turned: a read of the
/// application it shows, unless one is out or a change is.
pub fn ask(ui: &Ui) {
    let (seq, context, alias, all) = {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        let Some(target) = &panel.target else {
            return;
        };
        if panel.out.is_some() || panel.change_out.is_some() {
            return;
        }
        panel.asked += 1;
        panel.out = Some(panel.asked);
        (panel.asked, Arc::downgrade(target), target.alias.clone(), panel.all)
    };
    let (root, state_root) = match place(ui) {
        Ok(place) => place,
        Err(why) => {
            let line = match &why {
                NoRoot::Settings => "the console's settings cannot be read".to_owned(),
                NoRoot::Tools(issue) => issue.clone(),
            };
            report::log(THREAD, &format!("read {seq} of {alias} not run: no installation folder: {line}"));
            settle(ui, seq, Came::NoRoot(why));
            return;
        }
    };
    report::log_quiet(THREAD, &format!("read {seq} of {alias} asked of {}, all {all}", root.display()));
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let read = catch_unwind(AssertUnwindSafe(|| {
            read_standby(&root, &state_root, &context, all, &mut |said: Said| report::log_quiet(THREAD, &said.to_string()))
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

/// A read is over, on the event loop: what it came to in the log, then in the section.
fn landed(seq: u64, read: Result<Result<RowRun<Result<Listed, NotAnswered>>, NotRun>, String>, took: Duration) {
    let ms = took.as_millis();
    let line = match &read {
        Ok(Ok(run)) => format!("read {seq} came ({ms} ms): {}: {:?}", run.command, run.answer),
        Ok(Err(not_run)) => format!("read {seq} not run ({ms} ms): {not_run:?}"),
        Err(why) => format!("read {seq} panicked ({ms} ms): {why}"),
    };
    if matches!(&read, Ok(Ok(RowRun { answer: Ok(_), .. }))) {
        report::log_quiet(THREAD, &line);
    } else {
        report::log(THREAD, &line);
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

/// The read `seq` came to `came`: the section shows it, unless another read was asked since or the
/// section shows another application. The package picked stays while the application may name it;
/// otherwise the configured one may be preselected, except after an unconfirmed submission.
fn settle(ui: &Ui, seq: u64, came: Came) {
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        if panel.out != Some(seq) {
            report::log_quiet(THREAD, &format!("read {seq} came when it was not out: let go"));
            return;
        }
        panel.out = None;
        panel.came = Some(came);
        if listed(panel).is_some_and(|read| !panel.target.as_ref().is_some_and(|target| target.matches(read))) {
            report::log(THREAD, &format!("read {seq}: application or settings version not verified; no change enabled"));
            panel.came = Some(Came::Stale);
        }
        let application = listed(panel).map(|listed| listed.application.clone());
        if let Some(application) = application {
            let kept = panel.picked.as_deref().is_some_and(|picked| application.package(picked).is_some());
            if !kept {
                // A reread reports the current value. After a conflict or lost receipt
                // it must not turn that reading back into a pending user selection.
                let preset = matches!(&panel.change_came, None | Some(ChangeCame {
                    run: Ok(Ok(RowRun { answer: ChangeAnswer::Changed(_), .. })), ..
                }));
                panel.picked = application
                    .standby_package
                    .clone()
                    .filter(|current| preset && application.package(current).is_some());
            }
        } else {
            panel.picked = None;
        }
    }
    paint(ui);
    ui.paint_log_notes();
}

/// A package picked, by its id: only one the application may name.
pub fn picked(ui: &Ui, package_id: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        let may = listed(panel).is_some_and(|listed| listed.application.package(package_id).is_some());
        if !may {
            report::log_quiet(THREAD, &format!("{package_id} picked while it cannot be: nothing picked"));
            return;
        }
        panel.picked = Some(package_id.to_owned());
    }
    paint(ui);
}

/// The switch that lists the packages it may not name too: turned, it reads again with or without
/// them; while something is out it stays as it was.
pub fn all_toggled(ui: &Ui, on: bool) {
    let read = {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        let free = panel.out.is_none() && panel.change_out.is_none();
        if free && panel.all != on {
            panel.all = on;
            true
        } else {
            false
        }
    };
    if read {
        ask(ui);
    } else {
        paint(ui);
    }
}

/// Why a button cannot be pressed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Off {
    /// A read or a change is out, which the section says in its place.
    Busy,
    /// Another change of settings holds the panel's rules.
    Held,
    /// No package is picked.
    Pick,
    /// The package picked is in use, and naming it again would change nothing.
    Same,
}

/// The change "use this standby package" (`clear` false) or "rest at home" (`clear` true) would ask
/// now; why not otherwise. `None` when the section has no read that answered to change by.
fn ready(panel: &StandbyPanel, clear: bool) -> Option<Result<Change, Off>> {
    let listed = listed(panel)?;
    let target = panel.target.as_ref()?;
    let application = &listed.application;
    if clear && application.standby_package.is_none() {
        return None;
    }
    if panel.out.is_some() || panel.change_out.is_some() {
        return Some(Err(Off::Busy));
    }
    if panel.held || !target.matches(listed) {
        return Some(Err(Off::Held));
    }
    let instance = target.instance_id.clone();
    let expected_version = listed.config_version;
    if clear {
        return Some(Ok(Change::Clear { instance, expected_version }));
    }
    let Some(package) = panel.picked.clone().filter(|picked| application.package(picked).is_some()) else {
        return Some(Err(Off::Pick));
    };
    if application.standby_package.as_deref() == Some(package.as_str()) && !application.set_changes_action() {
        return Some(Err(Off::Same));
    }
    Some(Ok(Change::Set { instance, package, expected_version }))
}

/// 「用这个待机包」.
pub fn set_pressed(ui: &Ui) {
    send(ui, false);
}

/// 「不用了，回主页歇着」.
pub fn clear_pressed(ui: &Ui) {
    send(ui, true);
}

/// The change, sent when the section lets it (`ready`), once, on a thread of its own.
fn send(ui: &Ui, clear: bool) {
    let (seq, context, change) = {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        let Some(Ok(change)) = ready(panel, clear) else {
            report::log_quiet(THREAD, "a change pressed while it cannot be sent: nothing sent");
            return;
        };
        let Some(target) = &panel.target else {
            return;
        };
        panel.changes_asked += 1;
        (panel.changes_asked, Arc::downgrade(target), change)
    };
    let (root, state_root) = match place(ui) {
        Ok(place) => place,
        Err(why) => {
            // Since the read found it: said in the section, as a change not run.
            let line = match &why {
                NoRoot::Settings => "the console's settings cannot be read".to_owned(),
                NoRoot::Tools(issue) => issue.clone(),
            };
            report::log(THREAD, &format!("change {seq} not sent: no installation folder: {line}"));
            ui.model.borrow_mut().standby_panel_mut().change_came = Some(ChangeCame { clear, run: Err(no_root_said(&why)) });
            paint(ui);
            return;
        }
    };
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        panel.change_out = Some(ChangeOut { seq, context: Some(context.clone()), since_ms: now_ms() });
        panel.change_came = None;
    }
    report::log(THREAD, &format!("change {seq} sent: {change:?}"));
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let run = catch_unwind(AssertUnwindSafe(|| {
            change_standby(&root, &state_root, &context, &change, &mut |said: Said| report::log_quiet(THREAD, &said.to_string()))
        }))
        .map_err(|panic| panic_message(&*panic));
        let took = started.elapsed();
        report::post(THREAD, move || change_landed(seq, clear, run, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        report::log(THREAD, &format!("change {seq}: no thread to run it on: {why}"));
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        panel.change_out = None;
        panel.change_came = Some(ChangeCame { clear, run: Err(thread_failed(&why)) });
    }
    // The same configuration version also protects the shared device's idle member.
    super::paint::rescue(ui);
    ui.paint_log_notes();
}

/// A change not run for want of an installation folder, as the section says it.
fn no_root_said(why: &NoRoot) -> Said {
    let (zh, en) = match why {
        NoRoot::Settings => (ZH.runners_no_settings.to_owned(), EN.runners_no_settings.to_owned()),
        NoRoot::Tools(issue) => (fill(ZH.runners_no_root, &[issue]), fill(EN.runners_no_root, &[issue])),
    };
    Said::new(fill(ZH.runners_change_words, &[&zh]), fill(EN.runners_change_words, &[&en]))
}

/// A change is over, on the event loop: what it came to in the log first; a change done counts as a
/// write for the console's reads, whichever application it was of. Then, while the section still
/// shows that application, what it came to there; and every answer of the Lab has the section read
/// again.
fn change_landed(seq: u64, clear: bool, run: Result<Result<RowRun<ChangeAnswer>, NotRun>, String>, took: Duration) {
    let line = format!("change {seq} came ({} ms): {run:?}", took.as_millis());
    let done = matches!(&run, Ok(Ok(RowRun { answer: ChangeAnswer::Changed(_), .. })));
    if done {
        report::log_quiet(THREAD, &line);
    } else {
        report::log(THREAD, &line);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    let uncertain = matches!(&run, Err(_) | Ok(Err(NotRun::NoAnswer { .. } | NotRun::LeftRunning { .. }))
        | Ok(Ok(RowRun { answer: ChangeAnswer::Unknown(_), .. })));
    let moved = matches!(&run, Ok(Ok(RowRun { answer: ChangeAnswer::VersionMoved { .. }, .. })));
    if done || uncertain || moved {
        super::wrote(&ui);
    }
    let answered = matches!(&run, Ok(Ok(_)));
    let read_again = {
        let mut model = ui.model.borrow_mut();
        let panel = model.standby_panel_mut();
        if panel.change_out.as_ref().map(|out| out.seq) != Some(seq) {
            report::log(THREAD, &format!("change {seq} came when it was not out: let go"));
            return;
        }
        let Some(out) = panel.change_out.take() else {
            return;
        };
        if let (Some(original), Some(current)) = (out.context, &panel.target) {
            if done || uncertain || moved {
                panel.came = None;
                panel.picked = None;
            }
            let mut run = run.map_err(|why| thread_failed(&why));
            if let Ok(Ok(RowRun { answer: ChangeAnswer::Changed(result), .. })) = &run {
                if original.upgrade().is_none() && current.version != result.config_version {
                    report::log(THREAD, &format!("change {seq}: the settings moved beyond this receipt"));
                    run = Err(Said::new(
                        "设置版本已变，上次提交的回执不能确认当前设置。请核对最新读数。",
                        "The settings version changed. The previous receipt cannot confirm the current settings. Check the latest values.",
                    ));
                }
            }
            panel.change_came = Some(ChangeCame { clear, run });
        } else {
            report::log(THREAD, &format!("change {seq}: the original editor is gone; its outcome does not confirm the current settings"));
        }
        // Read again after any answer of the Lab; and the application shown since, which no read
        // could be asked of while the change was out.
        panel.target.is_some() && (answered || panel.came.is_none()) && !matches!(&panel.change_came,
            Some(ChangeCame { run: Ok(Err(NotRun::LeftRunning { .. })), .. }))
    };
    if read_again {
        ask(&ui);
    }
    super::paint::rescue(&ui);
    ui.paint_log_notes();
}

// ---------------------------------------------------------------------------------------------
// The section in the window.

/// The section as it stands, into the window, in the language shown.
pub fn paint(ui: &Ui) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let labels = ui.labels();
    let (data, choices) = {
        let model = ui.model.borrow();
        let panel = model.standby_panel();
        let (mut data, choices) = view(panel, labels);
        // Workflow #526 standby read: beside it, read-only, how the Runtime holds the application's
        // standby now, by the status of the same Runtime.
        if let Some(target) = panel.target.as_deref().filter(|target| model.online_epoch() == Some(target.epoch.as_str())) {
            let application = listed(panel).map(|read| &read.application);
            let package = |id: &str| package_words(application, id, labels);
            let (shown, note) = live_lines(&model, &target.instance_id, &target.alias, labels, &package, true);
            data.live = shown.join("\n").into();
            data.live_note = note.into();
        }
        (data, choices)
    };
    sync(window.get_standby_choices(), choices, |rows| window.set_standby_choices(rows));
    if window.get_standby() != data {
        window.set_standby(data);
    }
}

fn lang_of(labels: &Labels) -> Lang {
    match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    }
}

/// Workflow #526 standby read (Runtime 0.12.205, `runtime-client` 53): how the newest `Status`
/// says the application `id` (`alias`) rests: its lines (`standby_state::lines`, with the member its
/// device rests on when `with_device`), and, while the idle check was busy, the neutral note that says
/// so, the lines then being the last ones read. Nothing while that status did not ask, is not fresh
/// or does not list the application. `package` names a standby package.
pub(super) fn live_lines(
    model: &Model,
    id: &str,
    alias: &str,
    labels: &Labels,
    package: &dyn Fn(&str) -> String,
    with_device: bool,
) -> (Vec<String>, String) {
    let (Some(answer), Some(row)) = (model.standby_answer(), model.phone_instance(alias, id)) else {
        return (Vec::new(), String::new());
    };
    let lang = lang_of(labels);
    let minute = acui_rows::format_minute;
    let say = Say { time: &minute, package };
    let mut shown = Vec::new();
    if let Some(standby) = &row.standby {
        let beside = Beside::of(row, model.all_paused());
        shown.extend(standby_state::lines(standby, beside, &say).iter().map(|said| said.in_lang(lang).to_owned()));
        if with_device {
            shown.extend(standby.device.iter().map(|device| standby_state::device_line(device, &say).in_lang(lang).to_owned()));
        }
    }
    let note = match answer {
        StandbyAnswer::Busy => standby_state::busy_note(row.standby.is_some()).in_lang(lang).to_owned(),
        StandbyAnswer::Read | StandbyAnswer::NotAsked => String::new(),
    };
    (shown, note)
}

/// Workflow #526 standby read: the member a shared device rests on, as the newest `Status` says it
/// on the rows of `members` (each id and alias), that it is told none, and while the idle check was
/// busy the note that says so. Empty while that status did not ask, is not fresh or lists none of them.
pub(super) fn device_rest(model: &Model, members: &[(&str, &str)], labels: &Labels) -> String {
    let Some(answer) = model.standby_answer() else {
        return String::new();
    };
    let rows: Vec<&InstanceLive> = members.iter().filter_map(|(id, alias)| model.phone_instance(alias, id)).collect();
    if rows.is_empty() {
        return String::new();
    }
    let lang = lang_of(labels);
    let minute = acui_rows::format_minute;
    let by_id = |id: &str| id.to_owned();
    let say = Say { time: &minute, package: &by_id };
    let told = rows.iter().find_map(|row| row.standby.as_ref()?.device.as_ref());
    let mut text = match told {
        Some(device) => standby_state::device_line(device, &say).in_lang(lang).to_owned(),
        None if rows.iter().any(|row| row.standby.is_some()) => standby_state::no_device_line().in_lang(lang).to_owned(),
        None => String::new(),
    };
    if answer == StandbyAnswer::Busy {
        let note = standby_state::busy_note(!text.is_empty());
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(note.in_lang(lang));
    }
    text
}

/// A standby package by its title where the read lists it (those it may not name too), else its id.
fn package_words(application: Option<&Application>, id: &str, labels: &Labels) -> String {
    application
        .and_then(|application| application.package(id).or_else(|| application.unfit_package(id).map(|unfit| &unfit.package)))
        .map_or_else(|| id.to_owned(), |package| named(package, labels))
}

/// An idle action in words, as the settings page says it.
fn action_words(labels: &Labels, action: &str) -> String {
    value_words(labels, &SettingName::IdleAction, &ShownValue::Word(action.to_owned()))
}

/// The time one run of a package may take, in words.
fn timeout_words(timeout_ms: u64, labels: &Labels) -> String {
    match max_time(timeout_ms) {
        MaxTime::Minutes(n) => fill(labels.runners_max_minutes, &[&n.to_string()]),
        MaxTime::Seconds(n) => fill(labels.runners_max_seconds, &[&n.to_string()]),
        MaxTime::Millis(n) => fill(labels.runners_max_ms, &[&n.to_string()]),
    }
}

/// A package's title in the console's language, and with its id when that is not its title.
fn named(package: &Package, labels: &Labels) -> String {
    let title = package.title_in(labels.tongue.outcome_tongue());
    if title == package.package_id {
        title.to_owned()
    } else {
        fill(labels.standby_named, &[title, &package.package_id])
    }
}

/// A package's line under its title: its id, the time one run may take, and whether it is in use.
fn package_note(package: &Package, in_use: bool, labels: &Labels) -> String {
    let mut parts = vec![package.package_id.clone()];
    parts.extend(package.timeout_ms.map(|timeout_ms| timeout_words(timeout_ms, labels)));
    if in_use {
        parts.push(labels.standby_in_use.to_owned());
    }
    parts.join(" · ")
}

/// The rule a package breaks in words, and what the rule names.
fn unfit_words(problem: &str, page_id: Option<&str>, pool_id: Option<&str>, blocking: Option<&str>, labels: &Labels) -> String {
    let words = labels.standby_problem(problem).to_owned();
    let mut named: Vec<String> = Vec::new();
    named.extend(page_id.map(|page| fill(labels.standby_unfit_page, &[page])));
    named.extend(pool_id.map(|pool| fill(labels.standby_unfit_pool, &[pool])));
    named.extend(blocking.map(|package| fill(labels.standby_unfit_blocking, &[package])));
    if named.is_empty() {
        return words;
    }
    fill(labels.standby_named, &[&words, &named.join(labels.standby_separator)])
}

fn unfit_row(unfit: &Unfit, labels: &Labels) -> AddChoice {
    let why = unfit_words(
        &unfit.problem,
        unfit.page_id.as_deref(),
        unfit.pool_id.as_deref(),
        unfit.blocking_package_id.as_deref(),
        labels,
    );
    AddChoice {
        key: unfit.package.package_id.as_str().into(),
        title: unfit.package.title_in(labels.tongue.outcome_tongue()).into(),
        note: package_note(&unfit.package, false, labels).into(),
        why: fill(labels.standby_unfit_why, &[&why]).into(),
        warning: false,
        enabled: false,
        selected: false,
    }
}

/// What a read that did not run says, and whether it is red (`true`) or amber.
fn not_run_said(not_run: &NotRun, labels: &Labels, lang: Lang) -> (String, bool) {
    match not_run {
        NotRun::Context(why) => (why.in_lang(lang).to_owned(), true),
        NotRun::NotThisRoot => (labels.runners_not_this_root.to_owned(), false),
        NotRun::Install(InstallState::Unreadable(why)) => (fill(labels.runners_install_unreadable, &[why]), true),
        NotRun::Install(InstallState::Unfinished { .. }) => (labels.runners_install_unfinished.to_owned(), false),
        NotRun::Install(InstallState::Working | InstallState::Idle) => (labels.runners_install_working.to_owned(), false),
        NotRun::NoLab(None) => (labels.runners_no_lab.to_owned(), true),
        NotRun::NoLab(Some(why)) => (fill(labels.runners_lab_unknown, &[why.in_lang(lang)]), true),
        NotRun::Words(why) => (fill(labels.runners_change_words, &[why.in_lang(lang)]), true),
        NotRun::NoAnswer { why, .. } => (fill(labels.standby_no_answer, &[why.in_lang(lang)]), true),
        NotRun::LeftRunning { why, .. } => (format!("{}: {}", labels.runners_change_left_running, why.in_lang(lang)), true),
    }
}

/// What a change that did not run says, and whether it is red (`true`) or amber.
fn change_not_run_said(not_run: &NotRun, labels: &Labels, lang: Lang) -> (String, bool) {
    match not_run {
        NotRun::Context(why) => (fill(labels.runners_change_words, &[why.in_lang(lang)]), true),
        NotRun::NoAnswer { why, .. } => (fill(labels.standby_change_unknown, &[why.in_lang(lang)]), true),
        NotRun::LeftRunning { why, .. } => {
            let pending = Said::new("Lab 可能仍在写入，未将它停止", "The Lab may still be writing and was not stopped").with_said(why);
            (fill(labels.standby_change_unknown, &[pending.in_lang(lang)]), true)
        }
        NotRun::NotThisRoot => (labels.runners_change_not_this_root.to_owned(), false),
        NotRun::Install(InstallState::Unreadable(why)) => (fill(labels.runners_change_unreadable, &[why]), true),
        NotRun::Install(InstallState::Unfinished { .. }) => (labels.runners_change_unfinished.to_owned(), false),
        NotRun::Install(InstallState::Working | InstallState::Idle) => (labels.runners_change_working.to_owned(), false),
        NotRun::NoLab(None) => (labels.runners_change_no_lab.to_owned(), true),
        NotRun::NoLab(Some(why)) => (fill(labels.runners_change_lab_unknown, &[why.in_lang(lang)]), true),
        other => not_run_said(other, labels, lang),
    }
}

/// A key's value in words: the package by its title where the read lists it, an idle action as the
/// settings page says it, none as resting at home.
fn change_value(key: &ChangedKey, value: Option<&str>, application: Option<&Application>, labels: &Labels) -> String {
    let Some(value) = value else {
        return labels.standby_no_value.to_owned();
    };
    match key {
        ChangedKey::Package => package_words(application, value, labels),
        ChangedKey::Action => action_words(labels, value),
        ChangedKey::Other(_) => value.to_owned(),
    }
}

/// One key a change wrote, in words.
fn change_line(change: &KeyChange, application: Option<&Application>, labels: &Labels) -> String {
    let from = change_value(&change.key, change.from.as_deref(), application, labels);
    let to = change_value(&change.key, change.to.as_deref(), application, labels);
    match &change.key {
        ChangedKey::Package => fill(labels.standby_change_package, &[&from, &to]),
        ChangedKey::Action => fill(labels.standby_change_action, &[&from, &to]),
        ChangedKey::Other(key) => fill(labels.standby_change_other, &[key, &from, &to]),
    }
}

/// What the last change came to: its lines, red (`failed`) or amber (`warning`), and the Lab's own
/// words. `application` is the read's, which names the packages by their titles.
struct ChangeView {
    text: Vec<String>,
    failed: bool,
    warning: bool,
    lab: Vec<String>,
}

fn change_view(came: &ChangeCame, application: Option<&Application>, labels: &Labels, lang: Lang) -> ChangeView {
    let plain = |text: Vec<String>| ChangeView { text, failed: false, warning: false, lab: Vec::new() };
    let lab = |outcome: &String| vec![fill(labels.runners_lab_outcome, &[outcome.as_str()])];
    let answer = match &came.run {
        Err(why) => return ChangeView { failed: true, ..plain(vec![why.in_lang(lang).to_owned()]) },
        Ok(Err(not_run)) => {
            let (text, failed) = change_not_run_said(not_run, labels, lang);
            return ChangeView { failed, warning: !failed, ..plain(vec![text]) };
        }
        Ok(Ok(run)) => &run.answer,
    };
    match answer {
        ChangeAnswer::Changed(changed) => {
            let mut text = vec![labels.standby_changed.to_owned()];
            if changed.changes.is_empty() {
                text.push(labels.standby_change_nothing.to_owned());
            }
            text.extend(changed.changes.iter().map(|change| change_line(change, application, labels)));
            // A clear leaves the package the configuration file names in effect.
            if let Some(package) = changed.standby_package.as_deref().filter(|_| came.clear) {
                text.push(fill(labels.standby_cleared_file, &[package]));
            }
            ChangeView { warning: changed.changes.is_empty(), ..plain(text) }
        }
        ChangeAnswer::Unfit { problem, page_id, pool_id, blocking_package_id, outcome } => {
            let why = unfit_words(
                problem.as_deref().unwrap_or("?"),
                page_id.as_deref(),
                pool_id.as_deref(),
                blocking_package_id.as_deref(),
                labels,
            );
            ChangeView { failed: true, lab: lab(outcome), ..plain(vec![fill(labels.standby_unfit_refused, &[&why])]) }
        }
        ChangeAnswer::VersionMoved { current, outcome } => {
            let current = current.map_or_else(|| "?".to_owned(), |version| version.to_string());
            ChangeView { warning: true, lab: lab(outcome), ..plain(vec![fill(labels.standby_version_moved, &[&current])]) }
        }
        ChangeAnswer::Refused { code, outcome, message } => {
            let mut words = lab(outcome);
            words.extend(message.iter().map(|message| fill(labels.runners_lab_message, &[message])));
            ChangeView { failed: true, lab: words, ..plain(vec![fill(labels.standby_change_refused, &[code])]) }
        }
        ChangeAnswer::Unknown(why) => ChangeView { failed: true, ..plain(vec![fill(labels.standby_change_unknown, &[why])]) },
    }
}

/// What the window shows of the section, and its packages' rows: those it may name, then with the
/// switch those it may not.
fn view(panel: &StandbyPanel, labels: &Labels) -> (StandbyData, Vec<AddChoice>) {
    let Some(target) = &panel.target else {
        return (StandbyData::default(), Vec::new());
    };
    let lang = lang_of(labels);
    let busy = panel.out.is_some() || panel.change_out.is_some();
    let mut data = StandbyData {
        shown: true,
        title: fill(labels.standby_title, &[&target.alias]).into(),
        reread_label: labels.runners_reread.into(),
        reread_enabled: !busy,
        all_label: labels.standby_all.into(),
        all: panel.all,
        all_enabled: !busy,
        set_label: labels.standby_set.into(),
        clear_label: labels.standby_clear.into(),
        ..StandbyData::default()
    };
    let mut rows = Vec::new();
    let status = match &panel.came {
        _ if panel.out.is_some() => Some((labels.standby_reading.to_owned(), false, false)),
        Some(Came::Stale) => Some((labels.standby_stale.to_owned(), true, false)),
        None => None,
        Some(Came::NoRoot(NoRoot::Settings)) => Some((labels.runners_no_settings.to_owned(), true, false)),
        Some(Came::NoRoot(NoRoot::Tools(issue))) => Some((fill(labels.runners_no_root, &[issue]), true, false)),
        Some(Came::Failed(why)) => Some((fill(labels.runners_failed, &[why]), true, false)),
        Some(Came::Read(Err(not_run))) => {
            let (text, failed) = not_run_said(not_run, labels, lang);
            Some((text, failed, !failed))
        }
        Some(Came::Read(Ok(RowRun { answer: Err(NotAnswered::Refused { code, outcome, message }), .. }))) => {
            let mut text = fill(labels.standby_refused, &[code]);
            text.push('\n');
            text.push_str(&fill(labels.runners_lab_outcome, &[outcome]));
            if let Some(message) = message {
                text.push('\n');
                text.push_str(&fill(labels.runners_lab_message, &[message]));
            }
            Some((text, true, false))
        }
        Some(Came::Read(Ok(RowRun { answer: Err(NotAnswered::Unknown(why)), .. }))) => {
            Some((fill(labels.standby_unknown, &[why]), true, false))
        }
        Some(Came::Read(Ok(RowRun { answer: Ok(_), .. }))) => None,
    };
    if let Some((text, failed, warning)) = status {
        data.status = text.into();
        data.status_failed = failed;
        data.status_warning = warning;
    }
    let read = listed(panel);
    let application = read.map(|read| &read.application);
    if let Some(read) = read {
        read_view(read, panel, labels, &mut data, &mut rows);
    }
    if let Some(out) = &panel.change_out {
        if out.context.is_some() {
            data.progress = fill(labels.standby_writing, &[&acui_rows::format_minute(out.since_ms)]).into();
        } else {
            data.progress = labels.standby_previous.into();
        }
    }
    if let Some(came) = &panel.change_came {
        let shown = change_view(came, application, labels, lang);
        data.answer = shown.text.join("\n").into();
        data.answer_failed = shown.failed;
        data.answer_warning = shown.warning;
        data.lab = shown.lab.join("\n").into();
    }
    (data, rows)
}

/// The lines and rows of a read that answered, and its two buttons.
fn read_view(read: &Listed, panel: &StandbyPanel, labels: &Labels, data: &mut StandbyData, rows: &mut Vec<AddChoice>) {
    let application = &read.application;
    let current = application.standby_package.as_deref();
    data.current = match current {
        None => labels.standby_current_none.to_owned(),
        Some(package_id) => {
            let shown = application
                .package(package_id)
                .or_else(|| application.unfit_package(package_id).map(|unfit| &unfit.package))
                .map_or_else(|| package_id.to_owned(), |package| named(package, labels));
            fill(labels.standby_current, &[&shown])
        }
    }
    .into();
    // In use and not among those it may name, while they could be listed: the Runtime sets it aside.
    if current.is_some_and(|package_id| application.package(package_id).is_none()) && application.packages_problem.is_none() {
        data.current_warning = labels.standby_current_unlisted.into();
    }
    let action = action_words(labels, &application.idle_action);
    if application.rests {
        data.rests = fill(labels.standby_rests, &[&action]).into();
    } else {
        data.rests = fill(labels.standby_never_rests, &[&action]).into();
        data.rests_warning = true;
    }
    data.empty = match (&application.packages_problem, application.packages.is_empty(), application.unfit_total) {
        (Some(problem), _, _) => {
            data.empty_failed = problem != "game_unknown";
            fill(labels.standby_packages_problem, &[labels.standby_problem(problem)])
        }
        (None, true, 0) => labels.standby_none_registered.to_owned(),
        (None, true, unfit) => fill(labels.standby_all_unfit, &[&unfit.to_string()]),
        (None, false, 0) => String::new(),
        (None, false, unfit) => fill(labels.standby_some_unfit, &[&unfit.to_string()]),
    }
    .into();
    data.all_shown = application.unfit_total > 0 || panel.all;
    let notes: Vec<String> = read.warnings.iter().map(|warning| fill(labels.standby_warning, &[warning])).collect();
    data.notes = notes.join("\n").into();
    let tongue = labels.tongue.outcome_tongue();
    rows.extend(application.packages.iter().map(|package| AddChoice {
        key: package.package_id.as_str().into(),
        title: package.title_in(tongue).into(),
        note: package_note(package, current == Some(package.package_id.as_str()), labels).into(),
        why: SharedString::new(),
        warning: false,
        enabled: true,
        selected: panel.picked.as_deref() == Some(package.package_id.as_str()),
    }));
    if panel.all {
        rows.extend(application.unfit.iter().flatten().map(|unfit| unfit_row(unfit, labels)));
    }

    // The buttons: shown while it may name a package, or one is in use to clear.
    data.buttons_shown = !application.packages.is_empty();
    if application.set_changes_action() && data.buttons_shown {
        let home = action_words(labels, RESTS_AT_HOME);
        data.warn = fill(labels.standby_action_warn, &[&action, &home]).into();
    }
    match ready(panel, false) {
        Some(Ok(Change::Set { package, .. })) => {
            data.set_enabled = true;
            let shown = application.package(&package).map_or_else(|| package.clone(), |package| named(package, labels));
            data.set_after = fill(labels.standby_set_after, &[&application.instance_alias, &shown]).into();
        }
        Some(Ok(Change::Clear { .. })) | None => {}
        Some(Err(off)) => data.set_off = off_said(off, labels).into(),
    }
    match ready(panel, true) {
        Some(Ok(_)) => {
            data.clear_shown = true;
            data.clear_enabled = true;
            data.clear_after = fill(labels.standby_clear_after, &[&application.instance_alias]).into();
        }
        Some(Err(off)) => {
            data.clear_shown = true;
            data.clear_after = fill(labels.standby_clear_after, &[&application.instance_alias]).into();
            data.clear_off = off_said(off, labels).into();
        }
        None => {}
    }
}

/// Why a button cannot be pressed, in words; nothing while something is out, which the section says
/// in its place.
fn off_said(off: Off, labels: &Labels) -> &'static str {
    match off {
        Off::Busy => "",
        Off::Held => labels.standby_off_held,
        Off::Pick => labels.standby_off_pick,
        Off::Same => labels.standby_off_same,
    }
}
