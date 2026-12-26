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
//! Every press, the folder, the Lab's command line and whole answer, and what it came to are in the
//! technical log; what did not export marks the log for the windows to show. An export that lands
//! after its window closed goes to the log alone. One export at a time per window.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use acui_rows::{code, LedgerView};
use acui_source::install_guard::InstallState;
use acui_source::report_export::{
    run_export, show_in_explorer, ExportAnswer, ExportRequest, ExportRun, Exported, Lang, OutputRoot,
    Said, Window,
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
/// one out, and why Explorer did not start for the archive shown.
#[derive(Default)]
pub struct Export {
    pressed: u64,
    stage: Stage,
    clock: Timer,
    open_failed: Option<String>,
}

impl Export {
    /// Whether an export is out: its folder dialog open, or its Lab at work.
    fn out(&self) -> bool {
        matches!(self.stage, Stage::Picking { .. } | Stage::Running { .. })
    }

    /// The window closed: the clock stops. An export out lands in the log alone.
    pub fn closed(&self) {
        self.clock.stop();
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
    /// What the last press came to.
    Came(Came),
}

/// What a press exports, as the window stood at it.
#[derive(Clone)]
struct Ask {
    scope: Scope,
    frames: bool,
    window: Window,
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
/// configuration (the owner's console, 12-18 walk). Else which check failed, and the log says it
/// whole.
fn install_root(ui: &Ui) -> Result<PathBuf, NoRoot> {
    let launcher = match ui.launcher.as_ref() {
        Ok(launcher) => launcher,
        Err(issue) => {
            report::log(THREAD, &format!("export: the console's settings cannot be read: {}", issue.text(&ui.labels())));
            return Err(NoRoot::Settings);
        }
    };
    launcher.tool_paths().map(|paths| paths.root).map_err(|issue| {
        report::log(THREAD, &format!("export: the settings lead to no installation folder: {issue}"));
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

/// "Export Problem Report…", pressed: what it exports is taken now, then the folder dialog opens.
/// A press while one is out asks nothing.
pub fn pressed(ledger: &LedgerHandle, ui: &Ui) {
    if ledger.is_closed() {
        return;
    }
    let id = ledger.id;
    if ledger.export.borrow().out() {
        report::log_quiet(THREAD, &format!("ledger window {id}: export pressed while one is out: nothing asked"));
        return;
    }
    let ask = Ask {
        scope: Scope::of(&ledger.lock()),
        frames: ledger.window.get_export_frames(),
        window: Window::at(ledger.window.get_export_window()),
    };
    let seq = {
        let mut export = ledger.export.borrow_mut();
        export.pressed += 1;
        export.open_failed = None;
        export.pressed
    };
    let frames = if ask.frames { "with frames" } else { "without frames (--no-frames)" };
    let since = ask.window.word();
    report::log_quiet(THREAD, &format!("ledger window {id}: export {seq} pressed: {}, since {since}, {frames}", ask.scope.log()));
    if let Err(why) = install_root(ui) {
        report::log(
            THREAD,
            &format!("ledger window {id}: export {seq} not asked: this console's paths lead to no installation folder, so it has no root's Lab"),
        );
        ledger.export.borrow_mut().stage = Stage::Came(Came::NoRoot(why));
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
            Stage::Came(Came::Picker(error))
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
            ledger.export.borrow_mut().stage = Stage::Came(Came::Picker(error));
        }
        Ok(Some(folder)) => start(&ledger, &ui, seq, ask, folder),
    }
    ledger.refresh(&ui);
}

/// The export of press `seq` into `folder`, on its own thread; the line's clock runs meanwhile.
fn start(ledger: &LedgerHandle, ui: &Ui, seq: u64, ask: Ask, folder: PathBuf) {
    let id = ledger.id;
    let root = match install_root(ui) {
        Ok(root) => root,
        Err(why) => {
            report::log(THREAD, &format!("ledger window {id}: export {seq} not run: this console's paths lead to no installation folder"));
            ledger.export.borrow_mut().stage = Stage::Came(Came::NoRoot(why));
            return;
        }
    };
    let request = ExportRequest {
        root,
        state_root: ledger.open.state_root.clone(),
        instance: ask.scope.word(),
        folder,
        frames: ask.frames,
        window: ask.window,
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
            export.stage = Stage::Came(Came::NoThread(error.to_string()));
        }
    }
}

/// The line's clock: only the export's row painted again.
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
        let out = matches!(&export.stage, Stage::Running { seq: running, .. } if *running == seq);
        if !out {
            report::log_quiet(THREAD, &format!("ledger window {id}: export {seq} came when it was not out: let go"));
            return;
        }
        export.clock.stop();
        export.stage = Stage::Came(match run {
            Ok(run) => Came::Run(run),
            Err(why) => Came::Panicked(why),
        });
    }
    ledger.refresh(&ui);
}

/// "Open Folder": Explorer shows the archive selected in its folder. A failure to start it is said
/// on the line until the next press, and in the log.
pub fn open_folder(ledger: &LedgerHandle) {
    let path = match &ledger.export.borrow().stage {
        Stage::Came(Came::Run(ExportRun::Ran { answer: ExportAnswer::Exported(exported), .. })) => {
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
                "written: {} ({} bytes, {}, {} runs, frames {:?}, {} parts left out, within its bound {:?}, {} warnings); ran {command}",
                exported.path,
                exported.size.map_or_else(|| "?".to_owned(), |size| size.to_string()),
                exported.sha256.as_deref().unwrap_or("no sha256"),
                exported.runs,
                exported.frames,
                exported.left_out,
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

/// The export's row as it stands, in the words of `labels`: offered on the errors view, and while
/// an export is out whatever the view; off while one is out.
pub fn paint(window: &LedgerWindow, ledger: &LedgerHandle, labels: &Labels, state: &LedgerState) {
    let export = ledger.export.borrow();
    let errors_view = state.live().is_some_and(|model| model.tab == LedgerView::Errors);
    window.set_export_offered(errors_view || export.out());
    window.set_export_enabled(!export.out());
    let shown = shown(&export, labels, state);
    window.set_export_line(shown.text.into());
    window.set_export_failed(shown.failed);
    window.set_export_open_offered(shown.open);
}

/// The line beside the press, whether it says a failure, and whether "Open Folder" is beside it.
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

fn shown(export: &Export, labels: &Labels, state: &LedgerState) -> Shown {
    let mut shown = match &export.stage {
        Stage::Idle => Shown::said(fill(labels.export_note, &[Scope::of(state).text(labels).as_str()])),
        Stage::Picking { .. } => Shown::said(labels.export_picking.to_owned()),
        Stage::Running { ask, since, .. } => Shown::said(fill(
            labels.export_running,
            &[
                ask.scope.text(labels).as_str(),
                window_text(labels, ask.window),
                frames_text(labels, ask.frames),
                since.elapsed().as_secs().to_string().as_str(),
            ],
        )),
        Stage::Came(came) => came_shown(came, labels),
    };
    if let Some(error) = &export.open_failed {
        let failed = fill(labels.export_open_failed, &[error.as_str()]);
        shown.text = format!("{}{}{failed}", shown.text, labels.export_join);
        shown.failed = true;
    }
    shown
}

fn came_shown(came: &Came, labels: &Labels) -> Shown {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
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
        ExportRun::Ran { answer, .. } => match answer {
            ExportAnswer::Exported(exported) => Shown { text: done_text(exported, labels), failed: false, open: true },
            ExportAnswer::Refused { outcome, message, .. } => {
                let words = match message {
                    Some(message) => format!("{outcome} · {message}"),
                    None => outcome.clone(),
                };
                Shown::failed(fill(labels.export_refused, &[words.as_str()]))
            }
            ExportAnswer::Unknown { why } => Shown::failed(fill(labels.export_unknown, &[why.as_str()])),
        },
    }
}

/// The archive's path, and what the answer says is in it.
fn done_text(exported: &Exported, labels: &Labels) -> String {
    let mut parts = vec![fill(labels.export_done_runs, &[exported.runs.to_string().as_str()])];
    if let Some(frames) = exported.frames {
        parts.push(frames_text(labels, frames).to_owned());
    }
    if exported.left_out > 0 {
        parts.push(fill(labels.export_done_left_out, &[exported.left_out.to_string().as_str()]));
    }
    if exported.within_bound == Some(false) {
        parts.push(labels.export_done_over.to_owned());
    }
    if !exported.warnings.is_empty() {
        parts.push(fill(labels.export_done_warnings, &[exported.warnings.len().to_string().as_str()]));
    }
    fill(labels.export_done, &[exported.path.as_str(), parts.join(labels.export_join).as_str()])
}
