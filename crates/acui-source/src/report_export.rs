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

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_host::child::{outcome_text, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_host::winpath::within;
use serde_json::Value;

use crate::add_instance::{look_for_lab, not_whole};
use crate::install_guard::{self, InstallState};

pub use acui_host::{Lang, Said};

/// The bound at which the Lab is ended: its reads stop at 120 s, and an archive of at most 64 MiB
/// is written after them.
pub const REPORT_TIMEOUT: Duration = Duration::from_secs(300);

/// How far apart `install_guard::clear_to_run`'s two looks are, as the add's.
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

/// The view exported: the only one of RPT-1.
pub const VIEW: &str = "errors";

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

/// What the export is asked: the installation folder whose Lab runs it, the state root the window
/// reads, the instance (its alias, `instance_id` or ADB port; `None` for every instance), the folder
/// the archive goes into, whether screenshots are in it, and how far back it reaches.
#[derive(Debug, Clone)]
pub struct ExportRequest {
    pub root: PathBuf,
    pub state_root: PathBuf,
    pub instance: Option<String>,
    pub folder: PathBuf,
    pub frames: bool,
    pub window: Window,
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

/// The archive, as the answer line names it (Runtime `crates/lab-ops/src/report.rs:1494-1526`).
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    /// The archive's real path.
    pub path: String,
    pub sha256: Option<String>,
    pub size: Option<u64>,
    /// Whether the archive is within its size bound; `None` when the answer does not say.
    pub within_bound: Option<bool>,
    /// The failed and unfinished runs in it.
    pub runs: usize,
    /// Whether screenshots are in it; `None` when the answer does not say.
    pub frames: Option<bool>,
    /// The parts left out (by the size bound, or the screenshots left out).
    pub left_out: usize,
    /// Each warning's outcome on one line, as the Lab wrote it.
    pub warnings: Vec<String>,
}

/// The Lab's words after `--json`: see the module's description.
pub fn export_words(instance: Option<&str>, folder: &Path, frames: bool, window: Window) -> Vec<OsString> {
    let mut words: Vec<OsString> =
        ["report", "export", "--view", VIEW, "--since", window.word()].into_iter().map(OsString::from).collect();
    if let Some(instance) = instance {
        words.push(OsString::from("--instance"));
        words.push(OsString::from(instance));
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

/// What the Lab's answer says, by its exit code and its result line: see [`ExportAnswer`]. A
/// success is `report_exported` with the archive's path (the line's `path`, else its outcome's);
/// any other exit with an outcome is a refusal in the Lab's own words.
pub fn read_answer(code: Option<i32>, line: Option<&Value>) -> ExportAnswer {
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
    let count = |member: &str| line.get(member).and_then(Value::as_array).map_or(0, Vec::len);
    let warnings: Vec<String> = line
        .get("warnings")
        .and_then(Value::as_array)
        .map(|warnings| warnings.iter().map(|warning| outcome_text(&warning["outcome"])).collect())
        .unwrap_or_default();
    ExportAnswer::Exported(Exported {
        path: path.to_owned(),
        sha256: line.get("sha256").and_then(Value::as_str).map(str::to_owned),
        size: line.get("size").and_then(Value::as_u64),
        within_bound: line.get("within_bound").and_then(Value::as_bool),
        runs: count("runs"),
        frames: line.get("frames").and_then(Value::as_bool),
        left_out: count("left_out"),
        warnings,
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
    for word in export_words(request.instance.as_deref(), &request.folder, request.frames, request.window) {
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
    ExportRun::Ran { command, answer: read_answer(answer.code, line.as_ref()) }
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

    #[test]
    fn the_words_name_the_view_the_window_the_folder_and_leave_frames_out_only_when_asked() {
        let folder = Path::new(r"X:\Reports");
        assert_eq!(
            export_words(None, folder, true, Window::Day),
            words(&["report", "export", "--view", "errors", "--since", "24h", "--out", r"X:\Reports"])
        );
        assert_eq!(
            export_words(Some("mumu-0"), folder, false, Window::Day),
            words(&[
                "report", "export", "--view", "errors", "--since", "24h", "--instance", "mumu-0", "--out", r"X:\Reports",
                "--no-frames",
            ])
        );
        // An ADB port offline, and a folder with spaces, each one word.
        assert_eq!(
            export_words(Some("16384"), Path::new(r"X:\My Reports"), true, Window::Day)[6..],
            words(&["--instance", "16384", "--out", r"X:\My Reports"])[..]
        );
        // The three windows, each in the Lab's own word, 7 days the longest it takes; any other
        // place is the row's default.
        let since = |window| export_words(None, folder, true, window)[5].clone();
        assert_eq!(since(Window::Hour), OsString::from("1h"));
        assert_eq!(since(Window::Day), OsString::from("24h"));
        assert_eq!(since(Window::Week), OsString::from("168h"));
        assert_eq!(Window::ALL.map(|window| window as i32), [0, 1, 2]);
        assert_eq!((Window::at(0), Window::at(2), Window::at(7), Window::at(-1)), (Window::Hour, Window::Week, Window::Day, Window::Day));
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
            "frames": true,
            "left_out": [{"file": "report/runs/a/frames/1-run-last.png", "why": "size_bound"}],
            "not_in_this_report_yet": [],
            "warnings": [{"outcome": {"code": "report_trimmed", "category": "warning", "values": {"count": 1}}}],
            "outcome": {"code": "report_exported", "category": "success", "values": {"path": "ignored"}}
        });
        let ExportAnswer::Exported(exported) = read_answer(Some(0), Some(&line)) else {
            panic!("exported");
        };
        assert_eq!(exported.path, r"X:\Reports\problem-report-20261218-101500Z-0123abcd.zip");
        assert_eq!(exported.size, Some(1234));
        assert_eq!(exported.within_bound, Some(true));
        assert_eq!(exported.runs, 2);
        assert_eq!(exported.frames, Some(true));
        assert_eq!(exported.left_out, 1);
        assert_eq!(exported.warnings, vec![r#"report_trimmed [warning] {"count":1}"#.to_owned()]);
        // The outcome's path when the line has none.
        let line = json!({"outcome": {"code": "report_exported", "category": "success", "values": {"path": r"X:\r.zip"}}});
        let ExportAnswer::Exported(exported) = read_answer(Some(0), Some(&line)) else {
            panic!("exported");
        };
        assert_eq!(exported.path, r"X:\r.zip");
        assert_eq!((exported.runs, exported.frames, exported.within_bound), (0, None, None));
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
        let ExportAnswer::Refused { code, outcome, message } = read_answer(Some(1), Some(&line)) else {
            panic!("refused");
        };
        assert_eq!(code.as_deref(), Some("report_output_refused"));
        assert!(outcome.starts_with("report_output_refused [error] "), "{outcome}");
        assert!(outcome.contains("install_root"), "{outcome}");
        assert_eq!(message.as_deref(), Some("inside the installation root"));
        assert!(matches!(read_answer(Some(1), None), ExportAnswer::Unknown { .. }));
        assert!(matches!(read_answer(None, Some(&json!({"x": 1}))), ExportAnswer::Unknown { .. }));
        // Exit 0 with another code, or with no path, is no archive.
        let other = json!({"outcome": {"code": "frame_read", "category": "success"}});
        assert!(matches!(read_answer(Some(0), Some(&other)), ExportAnswer::Unknown { .. }));
        let pathless = json!({"path": "", "outcome": {"code": "report_exported", "category": "success"}});
        assert!(matches!(read_answer(Some(0), Some(&pathless)), ExportAnswer::Unknown { .. }));
    }

    #[test]
    fn explorer_is_asked_to_select_the_archive() {
        assert_eq!(
            select_argument(Path::new(r"X:\My Reports\problem-report.zip")),
            OsString::from(r#"/select,"X:\My Reports\problem-report.zip""#)
        );
    }
}
