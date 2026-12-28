// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #467 UI-RPT-1: the ledger window's one-press problem report, on the errors view (the
//! owner's rulings of 11-14 on board #467: the export is of the ledger view being looked at, the
//! errors view now and the per-package view later; screenshots are in by default and can be
//! unticked; nothing is sent anywhere, one file is written on this machine and its place is told).
//!
//! "Export Problem Report…" takes what it exports from the window at the press: the application
//! the application box picks (online by its alias, offline the ADB port it picks; every
//! application while it picks none) and whether "With Screenshots" is ticked, as it is when the
//! window opens. Then it asks for a folder in the system's folder dialog, owned by the window, on
//! a thread of its own (`acui_glass::pick_folder`); closing it exports nothing. With a folder
//! picked, the root's Lab's `report export` runs on a thread of its own (`THREAD`,
//! `acui_source::report_export::run_export`): not when the folder lies inside the installation
//! folder or the state root, not in root mode while the Runtime at the state root is not the
//! root's, and not while an installer operation is under way at the root. Meanwhile the line beside
//! the press says what it exports and how long it has waited, and the press is off. Then the line
//! says where the archive is, with "Open Folder", which shows it selected in Explorer; or the Lab's
//! refusal in its own words; or why it did not run. A console whose paths lead to no installation
//! folder (opened from none, and its settings naming no installation's Runtime) has no root's Lab:
//! the press says so.
//!
//! Workflow #467 RPT-2 (Runtime 0.12.195): "Export the Problem Report of This Run", in the detail
//! pane of an event that names a run (its `run_id`, else its `request_id`), exports that run alone
//! (`report export --view run --id <id>`), whatever it ended with: the same press, the same folder
//! dialog, the same Lab run with the same size bound (the row's default) and the same "With
//! Screenshots" box, shown beside it too. Its line is in the detail pane: the run it exports, then
//! as the window's report's line, the run named; a run the ledger does not hold (`run_unknown`) in
//! words. It is offered only while the root's Lab says its `report export` takes the view `run`
//! (`acui_source::report_export::read_run_gate`, `help report export`): asked on `THREAD` once a
//! selected event first names a run, and asked again after a reopen; whether it does when that
//! cannot be told is said on the detail pane, red, with why. Each part either report could not
//! read (`report_part_missing`) is said in words on the line of the archive written.
//!
//! Every press, the folder, the Lab's command line and whole answer, and what it came to are in the
//! technical log; what did not export marks the log for the windows to show. An export that lands
//! after its window closed goes to the log alone. One export at a time per window, of either kind.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use acui_rows::{code, short_id, LedgerView};
use acui_source::install_guard::InstallState;
use acui_source::report_export::{
    read_run_gate, run_export, show_in_explorer, ExportAnswer, ExportOf, ExportRequest, ExportRun, Exported, Lang,
    OutputRoot, RunGate, Said, Window, RUN_UNKNOWN,
};
use slint::{ComponentHandle, Timer, TimerMode};

use crate::install::ToolIssue;
use crate::launcher::spawn_worker;
use crate::ledger::state::{box_pick, LedgerState, PortChoice};
use crate::ledger::{find, LedgerHandle};
use crate::report;
use crate::strings::{fill, Labels, Language};
use crate::ui::{self, Ui};
use crate::workbench::read::panic_message;
use crate::LedgerWindow;

/// The thread an export runs on, and what the technical log's lines of the export are under.
pub const THREAD: &str = "acui-report-export";

/// How often the line's clock moves while the Lab runs.
const CLOCK: Duration = Duration::from_secs(1);

/// One window's problem report: how many presses it had, where the last one is, the clock of the
/// one out, why Explorer did not start for the archive shown, and whether the root's Lab exports
/// one run.
#[derive(Default)]
pub struct Export {
    pressed: u64,
    stage: Stage,
    clock: Timer,
    open_failed: Option<String>,
    /// How many times this window asked the Lab whether it exports one run.
    asked: u64,
    gate: Gate,
}

impl Export {
    /// Whether an export is out: its folder dialog open, or its Lab at work.
    fn out(&self) -> bool {
        matches!(self.stage, Stage::Picking { .. } | Stage::Running { .. })
    }

    /// What the last press asked, while the window shows what it came to.
    fn last(&self) -> Option<&Ask> {
        match &self.stage {
            Stage::Idle => None,
            Stage::Picking { ask, .. } | Stage::Running { ask, .. } | Stage::Came { ask, .. } => Some(ask),
        }
    }

    /// Whether the last press was of one run: its line is in the detail pane.
    fn last_of_run(&self) -> bool {
        self.last().is_some_and(|ask| matches!(ask.what, What::Run { .. }))
    }

    /// The window closed: the clock stops. An export out lands in the log alone.
    pub fn closed(&self) {
        self.clock.stop();
    }

    /// A new session of the window: the Lab is asked again whether it exports one run, as it may
    /// have been replaced meanwhile. An answer still out is let go when it lands.
    pub fn reopened(&mut self) {
        self.gate = Gate::Unasked;
    }
}

#[derive(Default)]
enum Stage {
    /// No press yet, or the last one's dialog closed without a folder.
    #[default]
    Idle,
    /// Press `seq`'s folder dialog is open.
    Picking { seq: u64, ask: Ask },
    /// Press `seq`'s Lab is at work, since `since`.
    Running { seq: u64, ask: Ask, since: Instant },
    /// What the last press, which asked `ask`, came to.
    Came { ask: Ask, came: Came },
}

/// What a press exports, as the window stood at it.
#[derive(Clone)]
struct Ask {
    what: What,
    frames: bool,
}

/// The view a press exports.
#[derive(Clone)]
enum What {
    /// The errors view: the applications the box picks, and how far back.
    Window { scope: Scope, window: Window },
    /// RPT-2: the run the selected event named, as the ledger spells its id.
    Run { id: String },
}

impl What {
    fn of(&self) -> ExportOf {
        match self {
            Self::Window { scope, window } => ExportOf::Errors { instance: scope.word(), window: *window },
            Self::Run { id } => ExportOf::Run { id: id.clone() },
        }
    }

    /// For the technical log.
    fn log(&self) -> String {
        match self {
            Self::Window { scope, window } => format!("{}, since {}", scope.log(), window.word()),
            Self::Run { id } => format!("the run {id}"),
        }
    }
}

/// The applications the application box picks.
#[derive(Clone)]
enum Scope {
    All,
    /// Online, one application, by its alias (by its id when the list does not name it).
    Application(String),
    /// Offline, the application on an ADB port.
    Port(u16),
}

impl Scope {
    /// What the window's box picks now.
    fn of(state: &LedgerState) -> Self {
        let Some(model) = state.model.as_ref() else {
            return Self::All;
        };
        match box_pick(&model.filters) {
            None => Self::All,
            Some(PortChoice::Port(port)) => Self::Port(port),
            Some(PortChoice::Instance(id)) => {
                Self::Application(state.port_map.alias_of(&id).unwrap_or_else(|| code(&id)))
            }
        }
    }

    /// The Lab's instance word: an alias, an id or an ADB port; `None` for every one.
    fn word(&self) -> Option<String> {
        match self {
            Self::All => None,
            Self::Application(alias) => Some(alias.clone()),
            Self::Port(port) => Some(port.to_string()),
        }
    }

    fn text(&self, labels: &Labels) -> String {
        match self {
            Self::All => labels.export_all.to_owned(),
            Self::Application(alias) => fill(labels.export_one, &[alias.as_str()]),
            Self::Port(port) => fill(labels.export_port, &[port.to_string().as_str()]),
        }
    }

    /// For the technical log.
    fn log(&self) -> String {
        match self {
            Self::All => "every instance".to_owned(),
            Self::Application(alias) => format!("instance {alias}"),
            Self::Port(port) => format!("the instance on ADB port {port}"),
        }
    }
}

/// RPT-2: whether the root's Lab exports one run, as this window asked it.
#[derive(Default)]
enum Gate {
    /// Not asked yet: no selected event has named a run since the window's session began.
    #[default]
    Unasked,
    /// Ask `seq` is out.
    Reading { seq: u64 },
    /// What the Lab said, or why that cannot be told.
    Read(RunGate),
    /// Not asked: this console's paths lead to no installation folder (the log says which check).
    NoRoot,
    /// No thread to ask on: the system's words.
    NoThread(String),
}

/// Why there is no root's Lab to export with: which check failed (the coordinator's rule of
/// 12-18: say which, never guess).
enum NoRoot {
    /// The console's settings could not be read (`InstallIssue`, in the log).
    Settings,
    /// The settings name no installation folder the tool paths accept.
    Tools(ToolIssue),
}

/// What a press came to.
enum Came {
    /// Not asked: this console's paths lead to no installation folder, and why.
    NoRoot(NoRoot),
    /// The folder dialog could not be shown, or failed: why.
    Picker(String),
    /// No thread to export on: the system's words.
    NoThread(String),
    /// What `run_export` came to.
    Run(ExportRun),
    /// The thread that ran it panicked: whether the archive was written is not known.
    Panicked(String),
}

/// The installation folder whose Lab exports: the one the console's paths lead to, as the
/// workbench's tools find it (`Launcher::tool_paths`, which checks the configuration is
/// `<root>\actingd.config.json` and the program is under `<root>\runtime\`): a console opened
/// from an installation folder, or one whose settings name an installation's Runtime and
/// configuration (the owner's console, 12-18 walk). Else which check failed, and `log` says it
/// whole: `report::log` for a press, `report::log_quiet` for the question whether the Lab exports
/// one run, which the detail pane says.
fn install_root(ui: &Ui, log: fn(&str, &str)) -> Result<PathBuf, NoRoot> {
    let launcher = match ui.launcher.as_ref() {
        Ok(launcher) => launcher,
        Err(issue) => {
            log(THREAD, &format!("export: the console's settings cannot be read: {}", issue.text(&ui.labels())));
            return Err(NoRoot::Settings);
        }
    };
    launcher.tool_paths().map(|paths| paths.root).map_err(|issue| {
        log(THREAD, &format!("export: the settings lead to no installation folder: {issue}"));
        NoRoot::Tools(issue)
    })
}

/// What the line says of a [`NoRoot`].
fn no_root_text(why: &NoRoot, labels: &Labels) -> String {
    match why {
        NoRoot::Settings => labels.export_no_settings.to_owned(),
        NoRoot::Tools(ToolIssue::NoActingdExe) => labels.export_no_exe.to_owned(),
        NoRoot::Tools(ToolIssue::NoActingdConfig) => labels.export_no_config.to_owned(),
        NoRoot::Tools(ToolIssue::NotUnderRuntime(exe)) => {
            fill(labels.export_not_under_runtime, &[&exe.display().to_string()])
        }
        NoRoot::Tools(ToolIssue::OtherConfig { config, expected }) => fill(
            labels.export_other_config,
            &[&config.display().to_string(), &expected.display().to_string()],
        ),
    }
}

/// How far back an export reaches, in words.
fn window_text(labels: &Labels, window: Window) -> &'static str {
    match window {
        Window::Hour => labels.export_window_hour,
        Window::Day => labels.export_window_day,
        Window::Week => labels.export_window_week,
    }
}

fn frames_text(labels: &Labels, frames: bool) -> &'static str {
    if frames {
        labels.export_with_frames
    } else {
        labels.export_without_frames
    }
}

fn lang(labels: &Labels) -> Lang {
    match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    }
}

/// The run the selected event names, as the ledger spells it: its `run_id`, else its `request_id`
/// (a run admitted and not yet started names only its request; an event of another request names
/// one too, and the Lab answers `run_unknown` for it); `None` when it names neither, or no event
/// is selected.
fn selected_run(state: &LedgerState) -> Option<String> {
    let links = &state.live()?.selected()?.links;
    links.run_id().map(code).or_else(|| links.request_id().map(code))
}

/// "Export Problem Report…", pressed: what it exports is taken now, then the folder dialog opens.
/// A press while one is out asks nothing.
pub fn pressed(ledger: &LedgerHandle, ui: &Ui) {
    if ledger.is_closed() {
        return;
    }
    let what = What::Window {
        scope: Scope::of(&ledger.lock()),
        window: Window::at(ledger.window.get_export_window()),
    };
    ask(ledger, ui, Ask { what, frames: ledger.window.get_export_frames() });
}

/// RPT-2: "Export the Problem Report of This Run", pressed: the run the selected event names is
/// taken now, then the folder dialog opens, as for the window's report. Offered only while the
/// root's Lab exports one run: a press that finds it not, or no run selected, asks nothing.
pub fn run_pressed(ledger: &LedgerHandle, ui: &Ui) {
    if ledger.is_closed() {
        return;
    }
    let id = ledger.id;
    if !matches!(ledger.export.borrow().gate, Gate::Read(RunGate::Offered)) {
        report::log_quiet(THREAD, &format!("ledger window {id}: one run's export pressed while not offered: nothing asked"));
        return;
    }
    let Some(run) = selected_run(&ledger.lock()) else {
        report::log_quiet(THREAD, &format!("ledger window {id}: one run's export pressed with no run selected: nothing asked"));
        return;
    };
    ask(ledger, ui, Ask { what: What::Run { id: run }, frames: ledger.window.get_export_frames() });
}

/// A press that asks `ask`: the folder dialog opens. A press while one is out asks nothing.
fn ask(ledger: &LedgerHandle, ui: &Ui, ask: Ask) {
    let id = ledger.id;
    if ledger.export.borrow().out() {
        report::log_quiet(THREAD, &format!("ledger window {id}: export pressed while one is out: nothing asked"));
        return;
    }
    let seq = {
        let mut export = ledger.export.borrow_mut();
        export.pressed += 1;
        export.open_failed = None;
        export.pressed
    };
    let frames = if ask.frames { "with frames" } else { "without frames (--no-frames)" };
    report::log_quiet(THREAD, &format!("ledger window {id}: export {seq} pressed: {}, {frames}", ask.what.log()));
    if let Err(why) = install_root(ui, report::log) {
        report::log(
            THREAD,
            &format!("ledger window {id}: export {seq} not asked: this console's paths lead to no installation folder, so it has no root's Lab"),
        );
        ledger.export.borrow_mut().stage = Stage::Came { ask, came: Came::NoRoot(why) };
        return;
    }
    let handle = ledger.window.window().window_handle();
    let asked = acui_glass::pick_folder(&handle, ui.labels().export_folder_title, move |picked| {
        report::post(THREAD, move || folder_picked(id, seq, picked));
    });
    let stage = match asked {
        Ok(()) => Stage::Picking { seq, ask },
        Err(error) => {
            report::log(THREAD, &format!("ledger window {id}: export {seq}: the folder dialog was not shown: {error}"));
            Stage::Came { ask, came: Came::Picker(error) }
        }
    };
    ledger.export.borrow_mut().stage = stage;
}

/// The folder dialog's answer, on the event loop: none picked exports nothing; a folder picked
/// starts the export.
fn folder_picked(id: u64, seq: u64, picked: Result<Option<PathBuf>, String>) {
    let (Some(ledger), Some(ui)) = (find(id), ui::current()) else {
        report::log_quiet(THREAD, &format!("ledger window {id}: export {seq}: the folder dialog closed after the window: nothing exported"));
        return;
    };
    if ledger.is_closed() {
        report::log_quiet(THREAD, &format!("ledger window {id}: export {seq}: the folder dialog closed after the window: nothing exported"));
        return;
    }
    let ask = match &ledger.export.borrow().stage {
        Stage::Picking { seq: asked, ask } if *asked == seq => ask.clone(),
        _ => return,
    };
    match picked {
        Ok(None) => {
            report::log_quiet(THREAD, &format!("ledger window {id}: export {seq}: no folder picked, nothing exported"));
            ledger.export.borrow_mut().stage = Stage::Idle;
        }
        Err(error) => {
            report::log(THREAD, &format!("ledger window {id}: export {seq}: the folder dialog failed: {error}"));
            ledger.export.borrow_mut().stage = Stage::Came { ask, came: Came::Picker(error) };
        }
        Ok(Some(folder)) => start(&ledger, &ui, seq, ask, folder),
    }
    ledger.refresh(&ui);
}

/// The export of press `seq` into `folder`, on its own thread; the line's clock runs meanwhile.
fn start(ledger: &LedgerHandle, ui: &Ui, seq: u64, ask: Ask, folder: PathBuf) {
    let id = ledger.id;
    let root = match install_root(ui, report::log) {
        Ok(root) => root,
        Err(why) => {
            report::log(THREAD, &format!("ledger window {id}: export {seq} not run: this console's paths lead to no installation folder"));
            ledger.export.borrow_mut().stage = Stage::Came { ask, came: Came::NoRoot(why) };
            return;
        }
    };
    let request = ExportRequest {
        root,
        state_root: ledger.open.state_root.clone(),
        of: ask.what.of(),
        folder,
        frames: ask.frames,
    };
    report::log_quiet(
        THREAD,
        &format!(
            "ledger window {id}: export {seq} into {}, with the Lab of {}, state root {}",
            request.folder.display(),
            request.root.display(),
            request.state_root.display()
        ),
    );
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let run = catch_unwind(AssertUnwindSafe(|| {
            run_export(&request, &mut |said: Said| {
                report::log_quiet(THREAD, &format!("ledger window {id}: export {seq}: {said}"));
            })
        }))
        .map_err(|panic| panic_message(&*panic));
        let took = started.elapsed();
        report::post(THREAD, move || landed(id, seq, run, took));
    });
    let mut export = ledger.export.borrow_mut();
    match spawned {
        Ok(()) => {
            export.stage = Stage::Running { seq, ask, since: Instant::now() };
            export.clock.start(TimerMode::Repeated, CLOCK, move || ticked(id));
        }
        Err(error) => {
            report::log(THREAD, &format!("ledger window {id}: export {seq} not run: no thread: {error}"));
            export.stage = Stage::Came { ask, came: Came::NoThread(error.to_string()) };
        }
    }
}

/// The line's clock: only the export's rows painted again.
fn ticked(id: u64) {
    let (Some(ledger), Some(ui)) = (find(id), ui::current()) else {
        return;
    };
    if ledger.is_closed() {
        return;
    }
    let state = ledger.lock();
    paint(&ledger.window, &ledger, ui.labels(), &state);
}

/// An export is over, on the event loop: what it came to, in the log first (so that one landing
/// once the window is gone is not lost), then on the window that asked it.
fn landed(id: u64, seq: u64, run: Result<ExportRun, String>, took: Duration) {
    let line = match &run {
        Ok(run) => run_line(run),
        Err(why) => format!("the thread that ran it panicked: {why}"),
    };
    let text = format!("ledger window {id}: export {seq} came ({} ms): {line}", took.as_millis());
    if matches!(&run, Ok(ExportRun::Ran { answer: ExportAnswer::Exported(_), .. })) {
        report::log_quiet(THREAD, &text);
    } else {
        report::log(THREAD, &text);
    }
    let (Some(ledger), Some(ui)) = (find(id), ui::current()) else {
        return;
    };
    if ledger.is_closed() {
        return;
    }
    {
        let mut export = ledger.export.borrow_mut();
        let ask = match &export.stage {
            Stage::Running { seq: running, ask, .. } if *running == seq => ask.clone(),
            _ => {
                report::log_quiet(THREAD, &format!("ledger window {id}: export {seq} came when it was not out: let go"));
                return;
            }
        };
        export.clock.stop();
        let came = match run {
            Ok(run) => Came::Run(run),
            Err(why) => Came::Panicked(why),
        };
        export.stage = Stage::Came { ask, came };
    }
    ledger.refresh(&ui);
}

/// "Open Folder": Explorer shows the archive selected in its folder. A failure to start it is said
/// on the line until the next press, and in the log.
pub fn open_folder(ledger: &LedgerHandle) {
    let path = match &ledger.export.borrow().stage {
        Stage::Came { came: Came::Run(ExportRun::Ran { answer: ExportAnswer::Exported(exported), .. }), .. } => {
            PathBuf::from(&exported.path)
        }
        _ => return,
    };
    let id = ledger.id;
    match show_in_explorer(&path) {
        Ok(()) => report::log_quiet(THREAD, &format!("ledger window {id}: Explorer started for {}", path.display())),
        Err(error) => {
            report::log(THREAD, &format!("ledger window {id}: Explorer did not start for {}: {error}", path.display()));
            ledger.export.borrow_mut().open_failed = Some(error.to_string());
        }
    }
}

/// RPT-2: asks the root's Lab whether it exports one run, once a selected event names a run and
/// this window's session has not asked; on `THREAD`, off the event loop. The answer lands in
/// [`gate_settled`].
pub fn sync(ledger: &LedgerHandle, ui: &Ui, state: &LedgerState) {
    if ledger.is_closed()
        || !matches!(ledger.export.borrow().gate, Gate::Unasked)
        || selected_run(state).is_none()
    {
        return;
    }
    let id = ledger.id;
    let root = match install_root(ui, report::log_quiet) {
        Ok(root) => root,
        Err(_) => {
            report::log_quiet(
                THREAD,
                &format!("ledger window {id}: whether the Lab exports one run not asked: this console's paths lead to no installation folder"),
            );
            ledger.export.borrow_mut().gate = Gate::NoRoot;
            return;
        }
    };
    let seq = {
        let mut export = ledger.export.borrow_mut();
        export.asked += 1;
        export.asked
    };
    let spawned = spawn_worker(THREAD, move || {
        let gate = catch_unwind(AssertUnwindSafe(|| {
            read_run_gate(&root, &mut |said: Said| {
                report::log_quiet(THREAD, &format!("ledger window {id}: one run's export, ask {seq}: {said}"));
            })
        }))
        .unwrap_or_else(|panic| {
            RunGate::Unknown(
                Said::new("问 Lab 的线程出错停了", "the thread that asked the Lab stopped on an error")
                    .with(panic_message(&*panic)),
            )
        });
        report::post(THREAD, move || gate_settled(id, seq, gate));
    });
    ledger.export.borrow_mut().gate = match spawned {
        Ok(()) => Gate::Reading { seq },
        Err(error) => {
            report::log(THREAD, &format!("ledger window {id}: whether the Lab exports one run not asked: no thread: {error}"));
            Gate::NoThread(error.to_string())
        }
    };
}

/// The Lab's answer whether it exports one run, on the event loop: in the log first, a failure to
/// tell marking it; kept, and the window painted again, while the window still waits for that ask.
fn gate_settled(id: u64, seq: u64, gate: RunGate) {
    match &gate {
        RunGate::Offered => report::log_quiet(THREAD, &format!("ledger window {id}: ask {seq}: the Lab exports one run")),
        RunGate::Lacking => report::log_quiet(
            THREAD,
            &format!("ledger window {id}: ask {seq}: the Lab's report export takes no view run: one run's export not offered"),
        ),
        RunGate::Unknown(why) => report::log(
            THREAD,
            &format!("ledger window {id}: ask {seq}: whether the Lab exports one run cannot be told: {why}"),
        ),
    }
    let (Some(ledger), Some(ui)) = (find(id), ui::current()) else {
        return;
    };
    if ledger.is_closed() {
        return;
    }
    {
        let mut export = ledger.export.borrow_mut();
        if !matches!(export.gate, Gate::Reading { seq: asked } if asked == seq) {
            report::log_quiet(THREAD, &format!("ledger window {id}: ask {seq} came when it was not out: let go"));
            return;
        }
        export.gate = Gate::Read(gate);
    }
    ledger.refresh(&ui);
}

/// What `run_export` came to, for the technical log.
fn run_line(run: &ExportRun) -> String {
    match run {
        ExportRun::Inside { which, root } => {
            let which = match which {
                OutputRoot::Install => "installation folder",
                OutputRoot::State => "state root",
            };
            format!("not run: the folder is inside the {which} {}", root.display())
        }
        ExportRun::NotThisRoot => "not run: the Runtime at the state root is not this installation folder's".to_owned(),
        ExportRun::NotRun(state) => format!("not run: {}", state.describe()),
        ExportRun::NoLab(None) => "not run: the installation folder has no Lab".to_owned(),
        ExportRun::NoLab(Some(why)) => format!("not run: {why}"),
        ExportRun::NoAnswer { command, why } => format!("no answer: {why}; ran {command}"),
        ExportRun::Ran { command, answer } => match answer {
            ExportAnswer::Exported(exported) => format!(
                "written: {} ({} bytes, {}, view {}, {} runs, {} frames, {} parts left out, {} parts missing, within its bound {:?}, {} warnings); ran {command}",
                exported.path,
                exported.size.map_or_else(|| "?".to_owned(), |size| size.to_string()),
                exported.sha256.as_deref().unwrap_or("no sha256"),
                exported.view.as_deref().unwrap_or("?"),
                exported.runs.len(),
                exported.frames.map_or_else(|| "?".to_owned(), |frames| frames.to_string()),
                exported.left_out,
                exported.missing.len(),
                exported.within_bound,
                exported.warnings.len(),
            ),
            ExportAnswer::Refused { outcome, message, .. } => match message {
                Some(message) => format!("refused: {outcome} | {message}; ran {command}"),
                None => format!("refused: {outcome}; ran {command}"),
            },
            ExportAnswer::Unknown { why } => format!("not known whether it was written: {why}; ran {command}"),
        },
    }
}

/// The export's two places as they stand, in the words of `labels`. The window's row: offered on
/// the errors view, and while a window's export is out whatever the view. The detail pane's: the
/// press offered while the selected event names a run and the root's Lab exports one; its line the
/// last press of one run, else the run the press would export, or why whether it may cannot be
/// told. Both presses off while either export is out; the last press's line where it was pressed.
pub fn paint(window: &LedgerWindow, ledger: &LedgerHandle, labels: &Labels, state: &LedgerState) {
    let export = ledger.export.borrow();
    let errors_view = state.live().is_some_and(|model| model.tab == LedgerView::Errors);
    let of_run = export.last_of_run();
    window.set_export_offered(errors_view || (export.out() && !of_run));
    window.set_export_enabled(!export.out());
    let row = if of_run { idle(labels, state) } else { shown(&export, labels, state) };
    window.set_export_line(row.text.into());
    window.set_export_failed(row.failed);
    window.set_export_open_offered(row.open);

    let run = selected_run(state);
    window.set_run_export_offered(run.is_some() && matches!(export.gate, Gate::Read(RunGate::Offered)));
    let pane = if of_run { Some(shown(&export, labels, state)) } else { gate_shown(&export.gate, run.as_deref(), labels) };
    let pane = pane.unwrap_or_else(|| Shown::said(String::new()));
    window.set_run_export_line(pane.text.into());
    window.set_run_export_failed(pane.failed);
    window.set_run_export_open_offered(pane.open);
}

/// The line beside a press, whether it says a failure, and whether "Open Folder" is beside it.
struct Shown {
    text: String,
    failed: bool,
    open: bool,
}

impl Shown {
    fn said(text: String) -> Self {
        Self { text, failed: false, open: false }
    }

    fn failed(text: String) -> Self {
        Self { text, failed: true, open: false }
    }
}

/// The window's row before a press: what it exports.
fn idle(labels: &Labels, state: &LedgerState) -> Shown {
    Shown::said(fill(labels.export_note, &[Scope::of(state).text(labels).as_str()]))
}

/// The detail pane's line while its last press is not of one run: the run the press would export,
/// or why it is not offered when that is a failure; nothing while no event names a run, while the
/// Lab is asked, and when the Lab takes no view `run`.
fn gate_shown(gate: &Gate, run: Option<&str>, labels: &Labels) -> Option<Shown> {
    let run = run?;
    match gate {
        Gate::Unasked | Gate::Reading { .. } | Gate::Read(RunGate::Lacking) => None,
        Gate::Read(RunGate::Offered) => Some(Shown::said(fill(labels.export_run_note, &[short_id(run).as_str()]))),
        Gate::Read(RunGate::Unknown(why)) => {
            Some(Shown::failed(fill(labels.export_run_gate_unknown, &[why.in_lang(lang(labels))])))
        }
        Gate::NoRoot => Some(Shown::failed(labels.export_run_no_root.to_owned())),
        Gate::NoThread(error) => Some(Shown::failed(fill(labels.export_run_gate_no_thread, &[error.as_str()]))),
    }
}

fn shown(export: &Export, labels: &Labels, state: &LedgerState) -> Shown {
    let mut shown = match &export.stage {
        Stage::Idle => idle(labels, state),
        Stage::Picking { .. } => Shown::said(labels.export_picking.to_owned()),
        Stage::Running { ask, since, .. } => {
            let waited = since.elapsed().as_secs().to_string();
            Shown::said(match &ask.what {
                What::Window { scope, window } => fill(
                    labels.export_running,
                    &[
                        scope.text(labels).as_str(),
                        window_text(labels, *window),
                        frames_text(labels, ask.frames),
                        waited.as_str(),
                    ],
                ),
                What::Run { id } => fill(
                    labels.export_run_running,
                    &[short_id(id).as_str(), frames_text(labels, ask.frames), waited.as_str()],
                ),
            })
        }
        Stage::Came { ask, came } => came_shown(came, &ask.what, labels),
    };
    if let Some(error) = &export.open_failed {
        let failed = fill(labels.export_open_failed, &[error.as_str()]);
        shown.text = format!("{}{}{failed}", shown.text, labels.export_join);
        shown.failed = true;
    }
    shown
}

fn came_shown(came: &Came, what: &What, labels: &Labels) -> Shown {
    let lang = lang(labels);
    let run = match came {
        Came::NoRoot(why) => return Shown::failed(no_root_text(why, labels)),
        Came::Picker(error) => return Shown::failed(fill(labels.export_picker_failed, &[error.as_str()])),
        Came::NoThread(error) => return Shown::failed(fill(labels.export_no_thread, &[error.as_str()])),
        Came::Panicked(why) => return Shown::failed(fill(labels.export_panicked, &[why.as_str()])),
        Came::Run(run) => run,
    };
    match run {
        ExportRun::Inside { which, root } => {
            let template = match which {
                OutputRoot::Install => labels.export_inside_install,
                OutputRoot::State => labels.export_inside_state,
            };
            Shown::failed(fill(template, &[root.display().to_string().as_str()]))
        }
        ExportRun::NotThisRoot => Shown::failed(labels.export_not_this_root.to_owned()),
        ExportRun::NotRun(InstallState::Working) => Shown::failed(labels.export_install_working.to_owned()),
        ExportRun::NotRun(InstallState::Unfinished { .. }) => {
            Shown::failed(labels.export_install_unfinished.to_owned())
        }
        ExportRun::NotRun(InstallState::Unreadable(_) | InstallState::Idle) => {
            Shown::failed(labels.export_install_unreadable.to_owned())
        }
        ExportRun::NoLab(None) => Shown::failed(labels.export_no_lab.to_owned()),
        ExportRun::NoLab(Some(why)) => Shown::failed(fill(labels.export_lab_unknown, &[why.in_lang(lang)])),
        ExportRun::NoAnswer { why, .. } => Shown::failed(fill(labels.export_no_answer, &[why.in_lang(lang)])),
        ExportRun::Ran { answer, .. } => match (answer, what) {
            (ExportAnswer::Exported(exported), _) => {
                Shown { text: done_text(exported, what, labels), failed: false, open: true }
            }
            // RPT-2: the ledger holds no such run; the Lab's own words are in the log.
            (ExportAnswer::Refused { code: Some(code), .. }, What::Run { id }) if code == RUN_UNKNOWN => {
                Shown::failed(fill(labels.export_run_unknown, &[short_id(id).as_str()]))
            }
            (ExportAnswer::Refused { outcome, message, .. }, _) => {
                let words = match message {
                    Some(message) => format!("{outcome} · {message}"),
                    None => outcome.clone(),
                };
                Shown::failed(fill(labels.export_refused, &[words.as_str()]))
            }
            (ExportAnswer::Unknown { why }, _) => Shown::failed(fill(labels.export_unknown, &[why.as_str()])),
        },
    }
}

/// The archive's path, and what the answer says is in it: the window's runs, the screenshots, the
/// parts left out, whether it is over its bound, each part missing and why in words, and how many
/// other warnings the log has.
fn done_text(exported: &Exported, what: &What, labels: &Labels) -> String {
    let mut parts = Vec::new();
    if let What::Window { .. } = what {
        parts.push(fill(labels.export_done_runs, &[exported.runs.len().to_string().as_str()]));
    }
    if let Some(frames) = exported.frames {
        parts.push(fill(labels.export_done_frames, &[frames.to_string().as_str()]));
    }
    if exported.left_out > 0 {
        parts.push(fill(labels.export_done_left_out, &[exported.left_out.to_string().as_str()]));
    }
    if exported.within_bound == Some(false) {
        parts.push(labels.export_done_over.to_owned());
    }
    let missing: Vec<String> = exported
        .missing_grouped()
        .into_iter()
        .map(|(part, reason, count)| {
            let (part, reason) = (labels.report_part(part), labels.report_part_reason(reason));
            if count > 1 {
                fill(labels.export_missing_items, &[part, count.to_string().as_str(), reason])
            } else {
                fill(labels.export_missing_item, &[part, reason])
            }
        })
        .collect();
    if !missing.is_empty() {
        parts.push(fill(labels.export_missing, &[missing.join(labels.export_join).as_str()]));
    }
    if exported.other_warnings() > 0 {
        parts.push(fill(labels.export_done_warnings, &[exported.other_warnings().to_string().as_str()]));
    }
    let parts = if parts.is_empty() { labels.export_done_unsaid.to_owned() } else { parts.join(labels.export_join) };
    match what {
        What::Window { .. } => fill(labels.export_done, &[exported.path.as_str(), parts.as_str()]),
        What::Run { id } => fill(labels.export_run_done, &[short_id(id).as_str(), exported.path.as_str(), parts.as_str()]),
    }
}
