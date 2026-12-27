// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #467 UI-RPT-1: the ledger window's one-press problem report, through the root's own
//! Lab's row `report export` (Runtime 0224c704 `contracts/problem-report.md`;
//! `contracts/lab-operations.json:299-322`, slice RPT-1). The owner's rulings of 11-14 on board
//! #467: the export is of the ledger view being looked at (the errors view now, the per-package
//! view later); screenshots are in by default and can be left out; nothing is sent anywhere, one
//! file is written on this machine and its place is told.
//!
//! The pure parts: the Lab's words ([`export_words`]), whether a folder lies inside the
//! installation root or the state root ([`inside_root`]), what the Lab answered ([`read_answer`]),
//! and Explorer's argument that shows the archive ([`select_argument`]). And [`run_export`], which
//! runs the Lab off the window's thread, the one function here that starts it.
//!
//! **The words**: `report export --view errors --since <1h|24h|168h> [--instance <x>] --out
//! <folder> [--no-frames]`. The view is named though it is the row's default, so the line says
//! which view it exports; the window always, the one picked ([`Window`]; 24 hours, the row's
//! default, Runtime `crates/lab-ops/src/report.rs:69`, unless another is picked). The instance is given as
//! `--instance`, which a row with a positional instance reads as that positional (Runtime
//! `apps/actinglab/src/cli_module/words.rs:33-38`), so no alias is ever read as a flag.
//!
//! **The folder**: the Lab refuses a folder inside the installation root or the state root,
//! before it reads anything (`report_output_refused`; Runtime `crates/lab-ops/src/report.rs:
//! 524-548`). The console refuses it first, so the Lab is not run for it: each path as given and as
//! the system resolves it (`std::fs::canonicalize`, junctions and links followed), compared as
//! Windows compares paths (`acui_host::winpath::within`). The Lab's own check stays the last word.
//!
//! **The run** ([`run_export`]): only once `install_guard::clear_to_run` finds no installer
//! operation under the root, as the add does (`add_instance::run_add`), and in root mode only while
//! the Runtime the state root names is the root's (`crate::tool_may_connect`), as the watchdog's
//! status: the row asks the Runtime it finds for `Status`, `QueryEvents` and `ReadMaterial`. It runs
//! as `Lab-救急` in the root, with no variable of the Runtime's or the Lab's inherited, and is ended
//! at [`REPORT_TIMEOUT`]: it reads, and writes only its archive (`writes` false), and it starts no
//! program of its own. Its reads have one deadline of 120 s (Runtime `crates/lab-ops/src/report.rs:
//! 94-95`), so the bound is well past it.
//!
//! **One run** (Workflow #467 RPT-2, Runtime 0.12.195, a07f72e6 `contracts/lab-operations.json:
//! 305-331` and `contracts/problem-report.md:58-87`): `report export --view run --id <id> --out
//! <folder> [--no-frames]`, the run by its `request_id` or `run_id`, whatever it ended with or as far
//! as it went ([`ExportOf::Run`]). That view refuses an instance, a window and `max_runs`
//! (`actingctl_usage_invalid`, `conflicting`), so none is given; the folder, the size bound (the
//! row's default, as the window's export leaves it) and the screenshots are as for the window. A run
//! the ledger does not hold is [`RUN_UNKNOWN`], exit 1, nothing written; a part the Runtime's
//! cleaner swept is written without, each named by a [`PART_MISSING`] warning
//! (`contracts/problem-report.md:77-82, 409, 414-415`). The answer keeps its members' names
//! (`problem-report.md:84-87, 395-398`): `view` `run`, `window` null, `runs` the one run.
//!
//! **Whether the Lab has it** ([`read_run_gate`], [`run_gate`]): `help report export`, as the
//! console asks the Lab for its other rows (`add_instance::help_row`): the view `run` is offered
//! only when the row lists `view` taking `run` and lists `id`. RPT-1's row lists `view` too, as
//! `enum:errors` alone (Runtime 0224c704 `contracts/lab-operations.json:303`), so the parameter's
//! name alone does not tell; its type does (`enum:errors|run`, a07f72e6
//! `contracts/lab-operations.json:310-311`).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_host::child::{outcome_text, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, Answer, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_host::winpath::within;
use serde_json::Value;

use crate::add_instance::{help_params, look_for_lab, not_whole, run_lab, HelpParam};
use crate::install_guard::{self, InstallState};

pub use acui_host::{Lang, Said};

/// The bound at which the Lab is ended: its reads stop at 120 s, and an archive of at most 64 MiB
/// is written after them.
pub const REPORT_TIMEOUT: Duration = Duration::from_secs(300);

/// The bound of `help report export`, as of the console's other `help` reads.
const HELP_TIMEOUT: Duration = Duration::from_secs(120);

/// How far apart `install_guard::clear_to_run`'s two looks are, as the add's.
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

/// The row, as `help` is asked about it.
pub const ROW: &str = "report export";

/// The view of a window: its failed and unfinished runs and its error rows (RPT-1).
pub const VIEW_ERRORS: &str = "errors";

/// The view of one run by its id (RPT-2).
pub const VIEW_RUN: &str = "run";

/// The parameter that names the run of the view `run`.
const ID_PARAM: &str = "id";

/// The parameter that names the view.
const VIEW_PARAM: &str = "view";

/// The refusal of a run the ledger does not hold: exit 1, nothing written.
pub const RUN_UNKNOWN: &str = "run_unknown";

/// The warning of a part that could not be read, or not to its end.
pub const PART_MISSING: &str = "report_part_missing";

/// How far back the report reaches, of the three the ledger window offers: the last hour, the last
/// 24 hours (the row's default) or the last 7 days (the longest the row takes). Said in the Lab's
/// own words, a whole number of hours (Runtime `crates/lab-ops/src/core_ops.rs:2411-2423`, a
/// duration of `ms`, `s`, `m` or `h`; one longer than 7 days is refused `since_out_of_range`,
/// `core_ops.rs:343`, 7 days itself taken).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Window {
    Hour,
    #[default]
    Day,
    Week,
}

impl Window {
    /// In the order the window offers them.
    pub const ALL: [Self; 3] = [Self::Hour, Self::Day, Self::Week];

    /// `--since`'s word.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Hour => "1h",
            Self::Day => "24h",
            Self::Week => "168h",
        }
    }

    /// The one at `index` of [`Self::ALL`]; the row's default for any other.
    pub fn at(index: i32) -> Self {
        usize::try_from(index).ok().and_then(|index| Self::ALL.get(index).copied()).unwrap_or_default()
    }
}

/// The answer's top code when the archive was written.
pub const EXPORTED: &str = "report_exported";

/// Which root a folder lies inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputRoot {
    /// The installation folder.
    Install,
    /// The Runtime's state root.
    State,
}

/// What an export is of: its view, and what that view is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportOf {
    /// The view `errors`: the instance (its alias, `instance_id` or ADB port; `None` for every
    /// instance) and how far back it reaches.
    Errors { instance: Option<String>, window: Window },
    /// The view `run` (RPT-2): the run, by its `request_id` or `run_id` as the ledger spells it.
    Run { id: String },
}

impl ExportOf {
    /// The view's word, as the Lab's `--view` and its answer's `view` spell it.
    pub fn view(&self) -> &'static str {
        match self {
            Self::Errors { .. } => VIEW_ERRORS,
            Self::Run { .. } => VIEW_RUN,
        }
    }
}

/// What the export is asked: the installation folder whose Lab runs it, the state root the window
/// reads, what it is of, the folder the archive goes into, and whether screenshots are in it.
#[derive(Debug, Clone)]
pub struct ExportRequest {
    pub root: PathBuf,
    pub state_root: PathBuf,
    pub of: ExportOf,
    pub folder: PathBuf,
    pub frames: bool,
}

/// What [`run_export`] came to.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportRun {
    /// Not run: the folder lies inside the installation folder or the state root, `root`.
    Inside { which: OutputRoot, root: PathBuf },
    /// Not run: in root mode the Runtime the state root names is not the root's, or cannot be told
    /// to be (`crate::tool_may_connect`).
    NotThisRoot,
    /// Not run: an installer operation is under way at the root, or its writer lock could not be
    /// tried.
    NotRun(InstallState),
    /// Not run: the root has no Lab; or whether it has one cannot be told, and why.
    NoLab(Option<Said>),
    /// The Lab gave no answer to read: it did not start, it was ended at [`REPORT_TIMEOUT`], or its
    /// output could not be read or was not whole. Its command line, and why.
    NoAnswer { command: String, why: Said },
    /// The Lab answered: its command line, and what it answered.
    Ran { command: String, answer: ExportAnswer },
}

/// What the Lab answered ([`read_answer`]).
#[derive(Debug, Clone, PartialEq)]
pub enum ExportAnswer {
    /// `report_exported`: the archive is written.
    Exported(Exported),
    /// It refused, or failed: its top code, its outcome on one line with every value and link (the
    /// Lab's own words), and its `message` when it has one.
    Refused { code: Option<String>, outcome: String, message: Option<String> },
    /// An answer that says neither: why, with what it answered.
    Unknown { why: String },
}

/// The archive, as the answer line names it (Runtime a07f72e6 `crates/lab-ops/src/report.rs:
/// 1616-1645`).
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    /// The archive's real path.
    pub path: String,
    pub sha256: Option<String>,
    pub size: Option<u64>,
    /// Whether the archive is within its size bound; `None` when the answer does not say.
    pub within_bound: Option<bool>,
    /// The view the answer names; `None` when it names none.
    pub view: Option<String>,
    /// The runs in it, newest first: the failed and unfinished runs of the view `errors`, the one
    /// run of the view `run`.
    pub runs: Vec<ExportedRun>,
    /// How many screenshots are in it: the answer's `frames` counts the archive's stored entries,
    /// the frames (Runtime `crates/lab-ops/src/report.rs:1140-1146, 1606`); `None` when it does not
    /// say.
    pub frames: Option<u64>,
    /// The parts left out (by the size bound, or the screenshots left out).
    pub left_out: usize,
    /// Each [`PART_MISSING`] warning with its two values, in the answer's order.
    pub missing: Vec<PartMissing>,
    /// Each warning's outcome on one line, as the Lab wrote it, those of `missing` too.
    pub warnings: Vec<String>,
}

impl Exported {
    /// How many warnings are not of `missing`.
    pub fn other_warnings(&self) -> usize {
        self.warnings.len().saturating_sub(self.missing.len())
    }

    /// Each part missing for one reason, once, with how many times it was: in the order the
    /// answer first names it (one frame each, so a run's swept screenshots are one line).
    pub fn missing_grouped(&self) -> Vec<(&str, &str, usize)> {
        let mut grouped: Vec<(&str, &str, usize)> = Vec::new();
        for missing in &self.missing {
            match grouped.iter_mut().find(|(part, reason, _)| *part == missing.part && *reason == missing.reason) {
                Some((_, _, count)) => *count += 1,
                None => grouped.push((missing.part.as_str(), missing.reason.as_str(), 1)),
            }
        }
        grouped
    }
}

/// One run of the answer's `runs`, its members as written; one the row lacks is `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExportedRun {
    pub request_id: Option<String>,
    pub run_id: Option<String>,
    pub alias: Option<String>,
    pub state: Option<String>,
}

/// A [`PART_MISSING`] warning: `report_part` and `report_part_reason`, the contract's closed
/// vocabularies kept as written (`contracts/problem-report.md:409, 414-415`), and the archive's
/// entry, the instance and the run where it names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartMissing {
    pub part: String,
    pub reason: String,
    pub file: Option<String>,
    pub alias: Option<String>,
    pub request_id: Option<String>,
}

/// The Lab's words after `--json`: see the module's description.
pub fn export_words(of: &ExportOf, folder: &Path, frames: bool) -> Vec<OsString> {
    let mut words: Vec<OsString> = ["report", "export", "--view", of.view()].map(OsString::from).into();
    match of {
        ExportOf::Errors { instance, window } => {
            words.push(OsString::from("--since"));
            words.push(OsString::from(window.word()));
            if let Some(instance) = instance {
                words.push(OsString::from("--instance"));
                words.push(OsString::from(instance));
            }
        }
        ExportOf::Run { id } => {
            words.push(OsString::from("--id"));
            words.push(OsString::from(id));
        }
    }
    words.push(OsString::from("--out"));
    words.push(folder.as_os_str().to_owned());
    if !frames {
        words.push(OsString::from("--no-frames"));
    }
    words
}

/// Which root the folder lies inside or is, given each path's forms (as written, as resolved):
/// the installation folder first, then the state root; `None` when it is inside neither. Any form
/// of the folder inside any form of a root is inside it.
pub fn inside_root(folder: &[String], install_root: &[String], state_root: &[String]) -> Option<OutputRoot> {
    let inside = |roots: &[String]| folder.iter().any(|form| roots.iter().any(|root| within(form, root)));
    if inside(install_root) {
        return Some(OutputRoot::Install);
    }
    inside(state_root).then_some(OutputRoot::State)
}

/// A path's forms for [`inside_root`]: as written, and as the system resolves it when it can.
fn forms(path: &Path) -> Vec<String> {
    let mut forms = vec![path.to_string_lossy().into_owned()];
    if let Ok(resolved) = std::fs::canonicalize(path) {
        forms.push(resolved.to_string_lossy().into_owned());
    }
    forms
}

/// What the Lab's answer to an export of the view `view` says, by its exit code and its result
/// line: see [`ExportAnswer`]. A success is `report_exported` with the archive's path (the line's
/// `path`, else its outcome's), of that view when the line names one: a line that names another is
/// not known to be the archive asked for. Any other exit with an outcome is a refusal in the Lab's
/// own words ([`RUN_UNKNOWN`] among them).
pub fn read_answer(code: Option<i32>, line: Option<&Value>, view: &str) -> ExportAnswer {
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return ExportAnswer::Unknown { why: format!("exit {exit}, no answer line") };
    };
    let outcome = &line["outcome"];
    let top = outcome["code"].as_str();
    if code != Some(0) {
        return match top {
            Some(top) => ExportAnswer::Refused {
                code: Some(top.to_owned()),
                outcome: outcome_text(outcome),
                message: line.get("message").and_then(Value::as_str).map(str::to_owned),
            },
            None => ExportAnswer::Unknown { why: format!("exit {exit}, a line with no outcome code: {line}") },
        };
    }
    if top != Some(EXPORTED) {
        return ExportAnswer::Unknown { why: format!("exit 0 with {}", outcome_text(outcome)) };
    }
    let path = line
        .get("path")
        .and_then(Value::as_str)
        .or_else(|| outcome["values"]["path"].as_str())
        .filter(|path| !path.is_empty());
    let Some(path) = path else {
        return ExportAnswer::Unknown { why: format!("{EXPORTED} without the archive's path: {}", outcome_text(outcome)) };
    };
    let answered = line.get("view").and_then(Value::as_str);
    if let Some(answered) = answered.filter(|answered| *answered != view) {
        return ExportAnswer::Unknown {
            why: format!("asked the view {view}, the answer is of the view {answered}: {path}"),
        };
    }
    let text = |value: &Value, member: &str| value.get(member).and_then(Value::as_str).map(str::to_owned);
    let runs: Vec<ExportedRun> = line
        .get("runs")
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .map(|run| ExportedRun {
                    request_id: text(run, "request_id"),
                    run_id: text(run, "run_id"),
                    alias: text(run, "alias"),
                    state: text(run, "state"),
                })
                .collect()
        })
        .unwrap_or_default();
    let warnings: &[Value] = line.get("warnings").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let missing: Vec<PartMissing> = warnings
        .iter()
        .map(|warning| &warning["outcome"])
        .filter(|outcome| outcome["code"].as_str() == Some(PART_MISSING))
        .filter_map(|outcome| {
            let values = &outcome["values"];
            Some(PartMissing {
                part: text(values, "report_part")?,
                reason: text(values, "report_part_reason")?,
                file: text(values, "file"),
                alias: text(values, "alias"),
                request_id: text(values, "request_id"),
            })
        })
        .collect();
    ExportAnswer::Exported(Exported {
        path: path.to_owned(),
        sha256: text(line, "sha256"),
        size: line.get("size").and_then(Value::as_u64),
        within_bound: line.get("within_bound").and_then(Value::as_bool),
        view: answered.map(str::to_owned),
        runs,
        frames: line.get("frames").and_then(Value::as_u64),
        left_out: line.get("left_out").and_then(Value::as_array).map_or(0, Vec::len),
        missing,
        warnings: warnings.iter().map(|warning| outcome_text(&warning["outcome"])).collect(),
    })
}

/// Exports the problem report `request` asks for: see the module's description. Every step goes
/// to `log`: why it was not run, or the Lab's command line and whole answer. It runs the Lab and
/// waits for it, for minutes: call it off the window's thread.
pub fn run_export(request: &ExportRequest, log: &mut dyn FnMut(Said)) -> ExportRun {
    let folder = forms(&request.folder);
    if let Some(which) = inside_root(&folder, &forms(&request.root), &forms(&request.state_root)) {
        let root = match which {
            OutputRoot::Install => request.root.clone(),
            OutputRoot::State => request.state_root.clone(),
        };
        log(Said::new(
            "问题报告的文件夹在安装文件夹或状态根里面，没有导出",
            "the problem report's folder is inside the installation folder or the state root, so nothing was exported",
        )
        .with(format!("{} inside {}", request.folder.display(), root.display())));
        return ExportRun::Inside { which, root };
    }
    if !crate::tool_may_connect(&request.state_root) {
        log(Said::new(
            "状态根上的 Runtime 不是这个安装文件夹的，没有导出",
            "the Runtime at the state root is not this installation folder's, so nothing was exported",
        )
        .with(request.state_root.display()));
        return ExportRun::NotThisRoot;
    }
    let state = install_guard::clear_to_run(&request.root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        log(Said::new("安装器有操作在进行，没有导出", "an installer operation is under way, so nothing was exported")
            .with(state.describe()));
        return ExportRun::NotRun(state);
    }
    let program = match look_for_lab(&request.root) {
        Ok(Some(program)) => program,
        Ok(None) => {
            log(Said::new("安装文件夹里没有 Lab，没有导出", "the installation folder has no Lab, so nothing was exported")
                .with(request.root.display()));
            return ExportRun::NoLab(None);
        }
        Err(why) => {
            log(why.clone());
            return ExportRun::NoLab(Some(why));
        }
    };
    let mut spec = Spec::new(&program).arg("--json").env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(&request.root);
    for word in export_words(&request.of, &request.folder, request.frames) {
        spec = spec.arg(word);
    }
    let command = spec.text();
    log(Said::new("用 Lab 导出问题报告", "exporting a problem report with the Lab").with(&command));
    let answer = match lab::answer_or_left(&spec, REPORT_TIMEOUT, OnTimeout::End, OnHeld::Take) {
        Ok(answer) => answer,
        Err(failed) => {
            log(Said::new("Lab 的导出没有回答", "the Lab's export gave no answer").with_said(&failed.reason));
            return ExportRun::NoAnswer { command, why: failed.reason };
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    if answer.held && line.is_none() {
        return ExportRun::NoAnswer { command, why: not_whole(&answer) };
    }
    ExportRun::Ran { command, answer: read_answer(answer.code, line.as_ref(), request.of.view()) }
}

/// What the root's Lab says of the view `run` ([`run_gate`], [`read_run_gate`]).
#[derive(Debug, Clone, PartialEq)]
pub enum RunGate {
    /// Its `report export` lists `view` taking `run`, and `id`: one run's report is offered.
    Offered,
    /// It lists the row without them (RPT-1), or has no such row: nothing is offered.
    Lacking,
    /// Whether it has them cannot be told: an installer operation is under way, the root has no
    /// Lab or whether it has one cannot be told, or `help` gave no answer that reads; why.
    Unknown(Said),
}

/// Whether `params`, the row's as `help` lists them, export one run: `view` takes `run` among its
/// words, and `id` is there.
fn lists_run_view(params: &[HelpParam]) -> bool {
    let takes_run = |param: &HelpParam| {
        param
            .kind
            .as_deref()
            .and_then(|kind| kind.strip_prefix("enum:"))
            .is_some_and(|words| words.split('|').any(|word| word == VIEW_RUN))
    };
    params.iter().any(|param| param.name == VIEW_PARAM && takes_run(param))
        && params.iter().any(|param| param.name == ID_PARAM)
}

/// What `help report export`'s answer says of the view `run`: see [`RunGate`].
pub fn run_gate(answer: &Answer) -> RunGate {
    match help_params(answer, ROW) {
        Ok(Some(params)) if lists_run_view(&params) => RunGate::Offered,
        Ok(_) => RunGate::Lacking,
        Err(why) => RunGate::Unknown(why),
    }
}

/// Asks the Lab of the installation folder `root` whether it exports one run: `help report
/// export`, run as the export is, only once `install_guard::clear_to_run` finds no installer
/// operation under the root (a Lab at work holds its program against the installer). `help` reads
/// the Lab's own operation table and reaches no Runtime. Every step goes to `log`. It runs the Lab
/// and waits for it: call it off the window's thread.
pub fn read_run_gate(root: &Path, log: &mut dyn FnMut(Said)) -> RunGate {
    let state = install_guard::clear_to_run(root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        let why = Said::new("安装器有操作在进行，没有问 Lab", "an installer operation is under way, so the Lab was not asked")
            .with(state.describe());
        log(why.clone());
        return RunGate::Unknown(why);
    }
    let program = match look_for_lab(root) {
        Ok(Some(program)) => program,
        Ok(None) => {
            let why = Said::new("安装文件夹里没有 Lab", "the installation folder has no Lab").with(root.display());
            log(why.clone());
            return RunGate::Unknown(why);
        }
        Err(why) => {
            log(why.clone());
            return RunGate::Unknown(why);
        }
    };
    let words = ["help", "report", "export"];
    log(Said::new("问 Lab 能不能只导一趟的问题报告", "asking the Lab whether it exports one run's problem report")
        .with(format!("{} --json {}", program.display(), words.join(" "))));
    let answer = match run_lab(&program, root, &words, HELP_TIMEOUT) {
        Ok(answer) => answer,
        Err(why) => {
            log(Said::new("Lab 没有回答", "the Lab gave no answer").with_said(&why));
            return RunGate::Unknown(why);
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    run_gate(&answer)
}

/// Explorer's argument that opens the archive's folder with the archive selected:
/// `/select,"<path>"`, given as it is (a Windows path holds no `"`).
pub fn select_argument(path: &Path) -> OsString {
    let mut argument = OsString::from("/select,\"");
    argument.push(path.as_os_str());
    argument.push("\"");
    argument
}

/// Shows `path` in Explorer, selected in its folder; Explorer is started apart and not waited for.
#[cfg(windows)]
pub fn show_in_explorer(path: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    /// `DETACHED_PROCESS` and `CREATE_NEW_PROCESS_GROUP`, as the wizard starts Explorer.
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let mut command = Command::new(windows.join("explorer.exe"));
    acui_host::child::clear_inherited(&mut command);
    command
        .raw_arg(select_argument(path))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED)
        .spawn()
        .map(|_child| ())
}

/// Off Windows there is no Explorer.
#[cfg(not(windows))]
pub fn show_in_explorer(_path: &Path) -> io::Result<()> {
    Err(io::Error::other("Explorer exists on Windows only"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn words(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn one(path: &str) -> Vec<String> {
        vec![path.to_owned()]
    }

    fn errors(instance: Option<&str>, window: Window) -> ExportOf {
        ExportOf::Errors { instance: instance.map(str::to_owned), window }
    }

    fn run(id: &str) -> ExportOf {
        ExportOf::Run { id: id.to_owned() }
    }

    #[test]
    fn the_words_name_the_view_the_window_the_folder_and_leave_frames_out_only_when_asked() {
        let folder = Path::new(r"X:\Reports");
        assert_eq!(
            export_words(&errors(None, Window::Day), folder, true),
            words(&["report", "export", "--view", "errors", "--since", "24h", "--out", r"X:\Reports"])
        );
        assert_eq!(
            export_words(&errors(Some("mumu-0"), Window::Day), folder, false),
            words(&[
                "report", "export", "--view", "errors", "--since", "24h", "--instance", "mumu-0", "--out", r"X:\Reports",
                "--no-frames",
            ])
        );
        // An ADB port offline, and a folder with spaces, each one word.
        assert_eq!(
            export_words(&errors(Some("16384"), Window::Day), Path::new(r"X:\My Reports"), true)[6..],
            words(&["--instance", "16384", "--out", r"X:\My Reports"])[..]
        );
        // The three windows, each in the Lab's own word, 7 days the longest it takes; any other
        // place is the row's default.
        let since = |window| export_words(&errors(None, window), folder, true)[5].clone();
        assert_eq!(since(Window::Hour), OsString::from("1h"));
        assert_eq!(since(Window::Day), OsString::from("24h"));
        assert_eq!(since(Window::Week), OsString::from("168h"));
        assert_eq!(Window::ALL.map(|window| window as i32), [0, 1, 2]);
        assert_eq!((Window::at(0), Window::at(2), Window::at(7), Window::at(-1)), (Window::Hour, Window::Week, Window::Day, Window::Day));
    }

    #[test]
    fn one_run_is_named_by_its_id_with_no_instance_no_window_and_no_run_bound() {
        let folder = Path::new(r"X:\My Reports");
        // `report export --view run --id <id>`: the view refuses `--instance`, `--since`,
        // `--until-unix-ms` and `--max-runs` (contracts/problem-report.md:68-72), so none is given;
        // the folder and the screenshots as for a window, and no size bound, the row's default.
        assert_eq!(
            export_words(&run("run_0123456789abcdef0123456789abcdef"), folder, true),
            words(&[
                "report", "export", "--view", "run", "--id", "run_0123456789abcdef0123456789abcdef", "--out", r"X:\My Reports",
            ])
        );
        assert_eq!(
            export_words(&run("req_0123"), folder, false),
            words(&["report", "export", "--view", "run", "--id", "req_0123", "--out", r"X:\My Reports", "--no-frames"])
        );
        for of in [run("req_0123"), errors(Some("mumu-0"), Window::Week)] {
            let said = export_words(&of, folder, true);
            for refused in ["--max-mib", "--max-runs", "--until-unix-ms"] {
                assert!(!said.contains(&OsString::from(refused)), "{refused} in {said:?}");
            }
        }
        let said = export_words(&run("req_0123"), folder, true);
        assert!(!said.contains(&OsString::from("--instance")) && !said.contains(&OsString::from("--since")));
        assert_eq!((run("x").view(), errors(None, Window::Day).view()), ("run", "errors"));
    }

    /// `help report export`'s answer: the row with the parameters as the table lists them
    /// (Runtime a07f72e6 `apps/actinglab/src/cli_help.rs:496-510, 723-734`), each with its name and type.
    fn help_answer(code: Option<i32>, line: Option<Value>) -> Answer {
        Answer {
            command: "actinglab --json help report export".to_owned(),
            code,
            line,
            outcome: Default::default(),
            stdout: String::new(),
            stderr: String::new(),
            held: false,
        }
    }

    fn help_line(params: &[(&str, &str)]) -> Value {
        let params: Vec<Value> = params.iter().map(|(name, kind)| json!({"name": name, "form": "option", "type": kind})).collect();
        json!({"command": {"name": "report export", "module": "core", "params": params}})
    }

    #[test]
    fn the_run_view_is_offered_only_when_view_takes_run_and_id_is_listed() {
        // Runtime a07f72e6, contracts/lab-operations.json:309-317.
        let rpt2 = [
            ("instance", "instance"),
            ("view", "enum:errors|run"),
            ("id", "run_ref"),
            ("out", "dir"),
            ("since", "duration"),
            ("until_unix_ms", "unsigned"),
            ("max_runs", "integer"),
            ("max_mib", "integer"),
            ("no_frames", "boolean"),
        ];
        assert_eq!(run_gate(&help_answer(Some(0), Some(help_line(&rpt2)))), RunGate::Offered);
        // A later view beside them changes nothing.
        let later = [("view", "enum:errors|run|package"), ("id", "run_ref")];
        assert_eq!(run_gate(&help_answer(Some(0), Some(help_line(&later)))), RunGate::Offered);
        // RPT-1 (Runtime 0224c704, contracts/lab-operations.json:303): `view` is listed, as
        // `enum:errors` alone, and there is no `id`; the name `view` alone does not tell.
        let rpt1 = [("instance", "instance"), ("view", "enum:errors"), ("out", "dir"), ("since", "duration")];
        assert_eq!(run_gate(&help_answer(Some(0), Some(help_line(&rpt1)))), RunGate::Lacking);
        // Either half alone is not enough; a word that only contains `run` is not `run`.
        let no_id = [("view", "enum:errors|run")];
        assert_eq!(run_gate(&help_answer(Some(0), Some(help_line(&no_id)))), RunGate::Lacking);
        let no_run = [("view", "enum:errors|runs"), ("id", "run_ref")];
        assert_eq!(run_gate(&help_answer(Some(0), Some(help_line(&no_run)))), RunGate::Lacking);
        let untyped = json!({"command": {"name": "report export", "params": [{"name": "view"}, {"name": "id"}]}});
        assert_eq!(run_gate(&help_answer(Some(0), Some(untyped))), RunGate::Lacking);
    }

    #[test]
    fn a_lab_without_the_row_lacks_the_view_and_an_answer_that_does_not_read_is_not_known() {
        // A Lab before RPT-1: `help` answers the group the words begin, or refuses the word.
        let group = json!({"group": "report", "members": []});
        assert_eq!(run_gate(&help_answer(Some(0), Some(group))), RunGate::Lacking);
        let other = json!({"command": {"name": "report", "params": []}});
        assert_eq!(run_gate(&help_answer(Some(0), Some(other))), RunGate::Lacking);
        let refused = json!({
            "outcome": {"code": "validation_failed", "category": "error", "values": {"argument_problem": "unknown"}}
        });
        assert_eq!(run_gate(&help_answer(Some(1), Some(refused))), RunGate::Lacking);
        // Anything else cannot be told, and says what the Lab answered.
        for (code, line) in [
            (Some(2), Some(json!({"outcome": {"code": "operation_table_unreadable", "category": "fatal"}}))),
            (Some(0), None),
            (None, None),
            (Some(0), Some(json!({"command": {"name": "report export"}}))),
            (Some(0), Some(json!({"something": "else"}))),
        ] {
            let RunGate::Unknown(why) = run_gate(&help_answer(code, line.clone())) else {
                panic!("not known: {code:?} {line:?}");
            };
            assert!(why.in_lang(Lang::En).contains("report export"), "{why}");
        }
    }

    #[test]
    fn a_folder_inside_either_root_is_refused_and_one_beside_them_is_not() {
        let install = one(r"X:\ActingCommand");
        let state = one(r"Y:\State");
        assert_eq!(inside_root(&one(r"X:\ActingCommand"), &install, &state), Some(OutputRoot::Install));
        assert_eq!(inside_root(&one(r"x:/actingcommand/reports/"), &install, &state), Some(OutputRoot::Install));
        assert_eq!(inside_root(&one(r"Y:\State\ledger"), &install, &state), Some(OutputRoot::State));
        assert_eq!(inside_root(&one(r"\\?\Y:\STATE"), &install, &state), Some(OutputRoot::State));
        // A name that only begins like the root's is beside it.
        assert_eq!(inside_root(&one(r"X:\ActingCommand-2\Reports"), &install, &state), None);
        assert_eq!(inside_root(&one(r"Z:\Reports"), &install, &state), None);
        // A state root inside the installation folder: the installation folder is named.
        assert_eq!(
            inside_root(&one(r"X:\ActingCommand\state\x"), &install, &one(r"X:\ActingCommand\state")),
            Some(OutputRoot::Install)
        );
    }

    #[test]
    fn a_folder_inside_a_root_by_any_of_its_forms_is_inside() {
        // The folder as written lies elsewhere; as the system resolves it (a junction), inside.
        let folder = vec![r"Z:\Link\Reports".to_owned(), r"\\?\Y:\State\Reports".to_owned()];
        assert_eq!(inside_root(&folder, &one(r"X:\Root"), &one(r"Y:\State")), Some(OutputRoot::State));
        // The root as written is a junction; the folder is inside what it resolves to.
        let install = vec![r"W:\RootLink".to_owned(), r"X:\Root".to_owned()];
        assert_eq!(inside_root(&one(r"X:\Root\out"), &install, &one(r"Y:\State")), Some(OutputRoot::Install));
        assert_eq!(inside_root(&one(r"X:\Other"), &install, &one(r"Y:\State")), None);
    }

    #[test]
    fn an_exported_answer_names_the_archive_and_what_is_in_it() {
        let line = json!({
            "pid": 7,
            "initiator": "Lab-救急",
            "view": "errors",
            "path": r"X:\Reports\problem-report-20261218-101500Z-0123abcd.zip",
            "sha256": "sha256:00",
            "size": 1234,
            "within_bound": true,
            "instances": ["mumu-0"],
            "runs": [{"request_id": "request_1"}, {"request_id": "request_2"}],
            "frames": 3,
            "left_out": [{"file": "report/runs/a/frames/1-run-last.png", "why": "size_bound"}],
            "not_in_this_report_yet": [],
            "warnings": [{"outcome": {"code": "report_trimmed", "category": "warning", "values": {"count": 1}}}],
            "outcome": {"code": "report_exported", "category": "success", "values": {"path": "ignored"}}
        });
        let ExportAnswer::Exported(exported) = read_answer(Some(0), Some(&line), VIEW_ERRORS) else {
            panic!("exported");
        };
        assert_eq!(exported.path, r"X:\Reports\problem-report-20261218-101500Z-0123abcd.zip");
        assert_eq!(exported.size, Some(1234));
        assert_eq!(exported.within_bound, Some(true));
        assert_eq!(exported.view.as_deref(), Some("errors"));
        assert_eq!(exported.runs.len(), 2);
        assert_eq!(exported.runs[1].request_id.as_deref(), Some("request_2"));
        // `frames` counts the screenshots stored (Runtime report.rs:1606); a switch is no count.
        assert_eq!(exported.frames, Some(3));
        assert_eq!(exported.left_out, 1);
        assert_eq!(exported.warnings, vec![r#"report_trimmed [warning] {"count":1}"#.to_owned()]);
        assert_eq!((exported.missing.len(), exported.other_warnings()), (0, 1));
        // The outcome's path when the line has none.
        let line = json!({"frames": true, "outcome": {"code": "report_exported", "category": "success", "values": {"path": r"X:\r.zip"}}});
        let ExportAnswer::Exported(exported) = read_answer(Some(0), Some(&line), VIEW_ERRORS) else {
            panic!("exported");
        };
        assert_eq!(exported.path, r"X:\r.zip");
        assert_eq!((exported.runs.len(), exported.frames, exported.within_bound, exported.view), (0, None, None, None));
    }

    /// The view `run`'s answer as Runtime a07f72e6 writes it (`crates/lab-ops/src/report.rs:
    /// 1616-1645`): the member names of the view `errors`, `window` null and `runs` the one run;
    /// here its screenshots and its diagnostic records swept by the Runtime's cleaner
    /// (`contracts/problem-report.md:79-82`), neutral ids.
    fn run_line() -> Value {
        let missing = |part: &str, file: &str| {
            json!({"outcome": {
                "code": "report_part_missing",
                "category": "warning",
                "values": {
                    "report_part": part,
                    "report_part_reason": "runtime_refused",
                    "request_id": "req_0123",
                    "file": file
                },
                "causes": [{"relation": "caused_by", "code": "material_read_missing", "category": "error"}]
            }})
        };
        json!({
            "view": "run",
            "path": r"X:\Reports\problem-report-20261228-101500Z-89abcdef.zip",
            "sha256": "sha256:01",
            "size": 4096,
            "within_bound": true,
            "instances": ["alpha"],
            "window": null,
            "runs": [{
                "request_id": "req_0123",
                "run_id": "run_4567",
                "alias": "alpha",
                "state": "succeeded",
                "package": "neutral.package"
            }],
            "frames": 0,
            "left_out": [],
            "not_in_this_report_yet": [{"part": "view_package", "slice": "RPT-2"}],
            "warnings": [
                missing("frame", "report/runs/a/frames/1-step.png"),
                missing("frame", "report/runs/a/frames/2-run-last.png"),
                missing("run_excerpt", "report/runs/a/excerpt.jsonl"),
                {"outcome": {"code": "run_index_not_covering", "category": "warning", "values": {"alias": "alpha"}}},
                {"outcome": {"code": "report_part_missing", "category": "warning", "values": {"report_part": "frame"}}}
            ],
            "outcome": {"code": "report_exported", "category": "success", "values": {"path": "ignored"}}
        })
    }

    #[test]
    fn one_runs_answer_names_its_run_and_each_part_the_cleaner_took() {
        let ExportAnswer::Exported(exported) = read_answer(Some(0), Some(&run_line()), VIEW_RUN) else {
            panic!("exported");
        };
        assert_eq!(exported.path, r"X:\Reports\problem-report-20261228-101500Z-89abcdef.zip");
        assert_eq!(exported.view.as_deref(), Some("run"));
        assert_eq!(
            exported.runs,
            vec![ExportedRun {
                request_id: Some("req_0123".to_owned()),
                run_id: Some("run_4567".to_owned()),
                alias: Some("alpha".to_owned()),
                state: Some("succeeded".to_owned()),
            }]
        );
        assert_eq!((exported.frames, exported.left_out, exported.within_bound), (Some(0), 0, Some(true)));
        // Each part missing with its two values, in the answer's order; one without them is
        // another warning, said in the log as the Lab wrote it.
        assert_eq!(exported.missing.len(), 3);
        assert_eq!(
            exported.missing[0],
            PartMissing {
                part: "frame".to_owned(),
                reason: "runtime_refused".to_owned(),
                file: Some("report/runs/a/frames/1-step.png".to_owned()),
                alias: None,
                request_id: Some("req_0123".to_owned()),
            }
        );
        assert_eq!(exported.missing_grouped(), vec![("frame", "runtime_refused", 2), ("run_excerpt", "runtime_refused", 1)]);
        assert_eq!((exported.warnings.len(), exported.other_warnings()), (5, 2));
        assert!(exported.warnings[0].contains("caused_by: material_read_missing"), "{}", exported.warnings[0]);
    }

    #[test]
    fn an_archive_of_another_view_than_the_one_asked_is_not_known() {
        // A Lab that read past `--view run` would write the window's report.
        let mut line = run_line();
        line["view"] = json!("errors");
        let ExportAnswer::Unknown { why } = read_answer(Some(0), Some(&line), VIEW_RUN) else {
            panic!("not known");
        };
        assert!(why.contains("asked the view run") && why.contains("problem-report-20261228"), "{why}");
        assert!(matches!(read_answer(Some(0), Some(&run_line()), VIEW_ERRORS), ExportAnswer::Unknown { .. }));
    }

    #[test]
    fn a_run_the_ledger_does_not_hold_is_refused_as_unknown() {
        // contracts/problem-report.md:77-78: `run_unknown`, `run_state` `not_found` and the
        // request_id given, exit 1, nothing written.
        let line = json!({
            "outcome": {
                "code": "run_unknown",
                "category": "error",
                "values": {"run_state": "not_found", "request_id": "req_0123"}
            }
        });
        let ExportAnswer::Refused { code, outcome, message } = read_answer(Some(1), Some(&line), VIEW_RUN) else {
            panic!("refused");
        };
        assert_eq!(code.as_deref(), Some(RUN_UNKNOWN));
        assert!(outcome.starts_with("run_unknown [error] ") && outcome.contains("not_found"), "{outcome}");
        assert_eq!(message, None);
        // The view's own refusals of what it does not take are the Lab's words too.
        let conflicting = json!({
            "outcome": {
                "code": "actingctl_usage_invalid",
                "category": "error",
                "values": {"argument": "--instance", "argument_problem": "conflicting"}
            }
        });
        let ExportAnswer::Refused { code, .. } = read_answer(Some(1), Some(&conflicting), VIEW_RUN) else {
            panic!("refused");
        };
        assert_eq!(code.as_deref(), Some("actingctl_usage_invalid"));
    }

    #[test]
    fn a_refusal_is_said_in_the_labs_own_words_and_anything_else_is_not_known() {
        let line = json!({
            "outcome": {
                "code": "report_output_refused",
                "category": "error",
                "values": {"path": r"X:\Root\out", "report_output_root": "install_root", "install_root": r"X:\Root"}
            },
            "message": "inside the installation root"
        });
        let ExportAnswer::Refused { code, outcome, message } = read_answer(Some(1), Some(&line), VIEW_ERRORS) else {
            panic!("refused");
        };
        assert_eq!(code.as_deref(), Some("report_output_refused"));
        assert!(outcome.starts_with("report_output_refused [error] "), "{outcome}");
        assert!(outcome.contains("install_root"), "{outcome}");
        assert_eq!(message.as_deref(), Some("inside the installation root"));
        assert!(matches!(read_answer(Some(1), None, VIEW_ERRORS), ExportAnswer::Unknown { .. }));
        assert!(matches!(read_answer(None, Some(&json!({"x": 1})), VIEW_ERRORS), ExportAnswer::Unknown { .. }));
        // Exit 0 with another code, or with no path, is no archive.
        let other = json!({"outcome": {"code": "frame_read", "category": "success"}});
        assert!(matches!(read_answer(Some(0), Some(&other), VIEW_ERRORS), ExportAnswer::Unknown { .. }));
        let pathless = json!({"path": "", "outcome": {"code": "report_exported", "category": "success"}});
        assert!(matches!(read_answer(Some(0), Some(&pathless), VIEW_ERRORS), ExportAnswer::Unknown { .. }));
    }

    #[test]
    fn explorer_is_asked_to_select_the_archive() {
        assert_eq!(
            select_argument(Path::new(r"X:\My Reports\problem-report.zip")),
            OsString::from(r#"/select,"X:\My Reports\problem-report.zip""#)
        );
    }
}
