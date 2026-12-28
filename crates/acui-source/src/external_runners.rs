// SPDX-License-Identifier: GPL-3.0-only
//! The Settings page's section of this machine's external runners (the configuration's
//! `external_runners`: the programs an external step of a task package may run), read through the
//! root's own Lab, and only read. Runtime 519dd82b (PR 2360, External runners E2, since 0.12.190)
//! for every Runtime line of this module: `contracts/install-cli.md:2545-2584`, "The external
//! runners of a configuration"; `contracts/lab-operations.json:4347-4383`; its gate
//! `crates/lab-rescue/src/install/gate_external_e2.rs`, whose answers the tests here copy.
//!
//! The pure parts read the two rows' answers ([`read_list`], [`read_check`]) into what the page
//! shows, every word of the Lab's that has one of the console's in an enum ([`InEffect`],
//! [`DeviceAccess`], [`RunState`], [`FileState`]), a word it does not know kept as written. A
//! member the answer must have and lacks makes it not known, never an empty list. [`read_runners`]
//! runs the Lab off the window's thread, the one function here that starts it.
//!
//! **The rows**, both `writes` false and `runtime` `optional` (`lab-operations.json:4355-4357,
//! 4374-4376`), on the root's own configuration (the console never names `--config`):
//!
//! - `external-runner`: `config {path, sha256, in_effect}`; `runners`, one row per runner in
//!   identifier order, `{runner, in_effect, program, program_sha256_written, device_access, max_ms,
//!   files, files_sha256_written, last_run}`, `last_run` the newest run that carries the runner's
//!   tag or `null`; `runs {since_unix_ms, examined, complete}` or `null` (none asked: no Runtime, or
//!   no runner; or they could not be read); `warnings` only when the Runtime could not be read
//!   (`install-cli.md:2557-2571, 2583-2584`; `crates/lab-rescue/src/install/external_runner.rs:
//!   189-250`). The runs are those of the last seven days, newest first, at most 500
//!   (`external_runner.rs:46`; `crates/lab-rescue/src/install/runtime.rs:300`): `complete` `false`
//!   says a runner without a run here may have an older one in that window.
//! - `external-runner check`: `config`, `ok`, `runners` `{runner, in_effect, ok, files}`, every
//!   file of each `{file, path, sha256_written, state, cause?}` (`file` 0 the program, n the n-th
//!   entry of `files`); its top `install_command_done` when every file passes, else
//!   `external_runner_unavailable`, a warning at exit 0 (`install-cli.md:2572-2582`;
//!   `external_runner.rs:254-338`).
//!
//! **The run** ([`read_runners`]): in root mode only while the Runtime the state root names is the
//! root's (`crate::tool_may_connect`), since the rows ask the Runtime they find for `Status`, its
//! fact snapshot and its runs; only once `install_guard::clear_to_run` finds no installer
//! operation under the root, as the problem report runs (`crate::report_export`); the root's Lab
//! found as the add panel finds it (`add_instance::look_for_lab`). `help` of each row first: a Lab
//! that lacks them is of a Runtime before E2, which the page says without an error
//! ([`RunnersRead::Lacking`]). Then the two rows, each as `Lab-救急` in the root, ended at its
//! bound: they only read.
//!
//! **External runners E3** (Runtime a7568f43, since 0.12.191): a row of the list shows `label` and
//! `describe` `{file, name, version, read, cause?}` when the entry writes them
//! (`contracts/install-cli.md:2585-2587`; `crates/lab-rescue/src/install/external_runner.rs:
//! 137-169, 303-328`), and the read asks `help` of `external-runner add` too, whose answer says
//! whether the page may offer to add, update and remove a runner ([`RunnersRead::Ran`]'s `edits`;
//! the three rows came together, `contracts/lab-operations.json:4412-4475`). Those changes are
//! `crate::runner_change`'s.
//!
//! **External runners L1** (Runtime 36e96c4a, since 0.12.194, `actingd-config` 71; the owner's
//! direction of 2026-12-27 that one copy of a program serves one application): a row also says
//! `kind`, what a package's external step names it by, `home`, the program's own folder, and
//! `instance`, the application it is attached to, the last two `null` for a runner attached to
//! none, which no application may use until it is attached; and the answer has `instances`, one row
//! `{instance, runners: [{runner, kind}]}` for each application the configuration has, in its order,
//! `[]` for one nothing is attached to (`contracts/install-cli.md:2641-2648`;
//! `contracts/lab-operations.json:4439, 4448`; `crates/lab-rescue/src/install/external_runner.rs:
//! 113-128, 223-236, 391`). A Lab before L1 writes none of them: [`Listed::instances`] is `None`,
//! and every row's three are. With `instances` written, a row that lacks one of its three is not
//! known.

use std::path::Path;
use std::time::Duration;

use acui_host::child::outcome_text;
use serde_json::Value;

use crate::add_instance::{help_row, look_for_lab, run_lab};
use crate::install_guard::{self, InstallState};

pub use acui_host::{Lang, Said};

/// The two rows (`lab-operations.json:4348, 4366`).
pub const LIST_ROW: &str = "external-runner";
pub const CHECK_ROW: &str = "external-runner check";

/// The bound at which `help` is ended: it reads only the table its build embeds (as the add
/// panel's).
const HELP_TIMEOUT: Duration = Duration::from_secs(120);
/// The bound at which the list is ended: the configuration read, then at most `Status`, the fact
/// snapshot and five pages of runs asked of a running Runtime (`runtime.rs:300`).
pub const LIST_TIMEOUT: Duration = Duration::from_secs(180);
/// The bound at which the check is ended: every program and file of every runner read and hashed.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(300);
/// How far apart `install_guard::clear_to_run`'s two looks are, as the add's.
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

/// An answer's top code: done.
const DONE: &str = "install_command_done";
/// The check's top code when a file of a runner does not pass: a warning (`install-cli.md:2578-2582`).
pub const UNAVAILABLE: &str = "external_runner_unavailable";

/// Whether the configuration file read is the one the running Runtime uses (`install-cli.md:
/// 2557-2562`; `external_runner.rs:48-74`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InEffect {
    /// `yes`: the running Runtime uses this file as it is now.
    Yes,
    /// `no`: it uses another file, or this one as it was before a change.
    No,
    /// `runtime_stopped`: no Runtime runs; its next start reads the root's file.
    RuntimeStopped,
    /// `unknown`: a Runtime runs and what it uses could not be read (the answer's `warnings` say
    /// why), or it records none.
    Unknown,
    /// `not_applicable`: a candidate named by `--config`, which the console never names.
    NotApplicable,
    /// A word this console does not know, as written.
    Other(String),
}

impl InEffect {
    /// The Lab's word.
    pub fn of(word: &str) -> Self {
        match word {
            "yes" => Self::Yes,
            "no" => Self::No,
            "runtime_stopped" => Self::RuntimeStopped,
            "unknown" => Self::Unknown,
            "not_applicable" => Self::NotApplicable,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// How a runner's program reaches the device (`device_access`; Runtime
/// `crates/actingcommand-contract/src/external_runner.rs:56-66`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceAccess {
    /// `lent`: the Runtime closes its own session of the device and lends it to the program.
    Lent,
    /// `proxy`: the program connects to no device; the run makes every frame and input it asks
    /// for.
    Proxy,
    /// A word this console does not know, as written.
    Other(String),
}

impl DeviceAccess {
    /// The Lab's word.
    pub fn of(word: &str) -> Self {
        match word {
            "lent" => Self::Lent,
            "proxy" => Self::Proxy,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// A run's state as the run listing gives it (Runtime
/// `crates/actingcommand-contract/src/run_summary.rs:70-82`, `snake_case`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunState {
    NotFound,
    Admitted,
    Running,
    Succeeded,
    Failed,
    Cancelled,
    /// A run fact precedes a later Runtime start, or its lease ended, without a terminal.
    InterruptedUnterminated,
    /// A word this console does not know, as written.
    Other(String),
}

impl RunState {
    /// The Lab's word.
    pub fn of(word: &str) -> Self {
        match word {
            "not_found" => Self::NotFound,
            "admitted" => Self::Admitted,
            "running" => Self::Running,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "interrupted_unterminated" => Self::InterruptedUnterminated,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// The configuration file both rows read (`config`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSeen {
    pub path: String,
    /// `sha256:<hex>`.
    pub sha256: String,
    pub in_effect: InEffect,
}

/// The newest run a runner took part in (`last_run`; `runtime.rs:302-315`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastRun {
    /// The run's request id, as the Lab wrote it.
    pub request_id: String,
    pub instance_id: Option<String>,
    /// How the program reached the device in that run.
    pub device_access: DeviceAccess,
    pub state: RunState,
    /// When the run recorded its first fact, and its terminal once it has one.
    pub first_fact_unix_ms: u64,
    pub terminal_unix_ms: Option<u64>,
    /// The code of the terminal's outcome, for a run that failed.
    pub failure_code: Option<String>,
}

/// What an entry writes for a person beside its program, `describe`: the file the program's own
/// name and version are read from, each text as read now (at most 256 bytes; `None` when it is not
/// there), whether both were, and the file's failure when it could not be read, on one line
/// (`contracts/external-runner-declaration.md:112-118`; `external_runner.rs:137-169`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub file: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub read: bool,
    pub cause: Option<String>,
}

/// The `describe` of `row` (`what` its place, for a lacking member's name): `None` when the row has
/// none.
pub(crate) fn described_of(row: &Value, what: &str) -> Result<Option<Described>, String> {
    let described = match row.get("describe") {
        None | Some(Value::Null) => return Ok(None),
        Some(described) if described.is_object() => described,
        Some(_) => return Err(lacks(&format!("{what}describe"))),
    };
    let what = format!("{what}describe.");
    Ok(Some(Described {
        file: text(described, "file", &what)?.to_owned(),
        name: maybe_text(described, "name", &what)?,
        version: maybe_text(described, "version", &what)?,
        read: flag(described, "read", &what)?,
        cause: described.get("cause").filter(|cause| !cause.is_null()).map(outcome_text),
    }))
}

/// One runner of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerListed {
    /// Its identifier in the configuration.
    pub runner: String,
    /// What the entry writes for a person (E3): its one-line name, and where the program's own name
    /// and version are read; `None` for an entry that writes none.
    pub label: Option<String>,
    pub describe: Option<Described>,
    pub in_effect: InEffect,
    pub program: String,
    pub program_sha256_written: bool,
    pub device_access: DeviceAccess,
    /// The longest one run of its program may take.
    pub max_ms: u64,
    /// How many entries `files` has, and how many of them write a SHA-256.
    pub files: u64,
    pub files_sha256_written: u64,
    pub last_run: Option<LastRun>,
    /// External runners L1: what a package's external step names it by; the program's own folder,
    /// the copy its application gets; and the alias of the application it is attached to, the only
    /// one that may use it. All three `None` from a Lab before L1; `home` and `instance` `None` for
    /// a runner attached to none.
    pub kind: Option<String>,
    pub home: Option<String>,
    pub instance: Option<String>,
}

/// External runners L1: a runner one application may use, and its kind (`instances[].runners`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindOf {
    pub runner: String,
    pub kind: String,
}

/// External runners L1: one application of the configuration and the runners attached to it, in
/// identifier order, none for one nothing is attached to (`instances`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationRunners {
    /// The application's alias.
    pub instance: String,
    pub runners: Vec<KindOf>,
}

/// How far the runs were read for `last_run` (`runs`; `runtime.rs:317-330`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunsLooked {
    pub since_unix_ms: u64,
    pub examined: u64,
    /// `false`: a runner without a run here may have an older one in the window.
    pub complete: bool,
}

/// What `external-runner` answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub config: ConfigSeen,
    pub runners: Vec<RunnerListed>,
    /// `None` when no runs were asked or they could not be read.
    pub runs: Option<RunsLooked>,
    /// Each warning's outcome on one line, as the Lab wrote it: what of the Runtime could not be
    /// read.
    pub warnings: Vec<String>,
    /// External runners L1: every application of the configuration, in its order, with the runners
    /// attached to it; `None` from a Lab before L1, which does not say.
    pub instances: Option<Vec<ApplicationRunners>>,
}

impl Listed {
    /// The runners attached to the application `alias`, in identifier order.
    pub fn attached_to(&self, alias: &str) -> Vec<&RunnerListed> {
        self.runners.iter().filter(|runner| runner.instance.as_deref() == Some(alias)).collect()
    }

    /// The runners attached to no application, which one may be given without another copy; none
    /// from a Lab before L1, which does not say where any belongs.
    pub fn unattached(&self) -> Vec<&RunnerListed> {
        if self.instances.is_none() {
            return Vec::new();
        }
        self.runners.iter().filter(|runner| runner.instance.is_none()).collect()
    }

    /// The aliases of the configuration's applications, in its order; none from a Lab before L1.
    pub fn applications(&self) -> Vec<&str> {
        self.instances.iter().flatten().map(|application| application.instance.as_str()).collect()
    }

    /// The runner `runner`, when the list has it.
    pub fn runner(&self, runner: &str) -> Option<&RunnerListed> {
        self.runners.iter().find(|row| row.runner == runner)
    }
}

/// A file's state now (`state`; `install-cli.md:2573-2575`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    Ok,
    Missing,
    Sha256Mismatch,
    /// The operating system's failure is the row's `cause`.
    Unreadable,
    /// A word this console does not know, as written.
    Other(String),
}

impl FileState {
    /// The Lab's word.
    pub fn of(word: &str) -> Self {
        match word {
            "ok" => Self::Ok,
            "missing" => Self::Missing,
            "sha256_mismatch" => Self::Sha256Mismatch,
            "unreadable" => Self::Unreadable,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// One file of a runner as the check found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChecked {
    /// Its place: 0 the program, n the n-th entry of `files`.
    pub file: u64,
    pub path: String,
    /// Whether the configuration writes its SHA-256: a file without one is only found, never
    /// compared (`install-cli.md:2577-2578`).
    pub sha256_written: bool,
    pub state: FileState,
    /// The operating system's failure behind one that cannot be read, on one line.
    pub cause: Option<String>,
}

/// One runner of the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerChecked {
    pub runner: String,
    pub in_effect: InEffect,
    pub ok: bool,
    /// Every file, in the order of their places.
    pub files: Vec<FileChecked>,
}

impl RunnerChecked {
    /// The first file by place that does not pass, the one the Runtime names when it sets the
    /// runner aside (its first file that does not pass, `install-cli.md:2576-2577`): this console
    /// ranks no file above another. `None` when every file passes.
    pub fn worst(&self) -> Option<&FileChecked> {
        self.files.iter().find(|file| file.state != FileState::Ok)
    }

    /// How many of its files do not pass.
    pub fn failing(&self) -> usize {
        self.files.iter().filter(|file| file.state != FileState::Ok).count()
    }
}

/// What `external-runner check` answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub config: ConfigSeen,
    pub ok: bool,
    pub runners: Vec<RunnerChecked>,
    pub warnings: Vec<String>,
    /// The top is `external_runner_unavailable`: a file of a runner does not pass.
    pub unavailable: bool,
}

/// A row's answer that is none to show: refused (its top code, else `install_refusal`; its
/// outcome on one line with every value and link; its `message`), or not known (why).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAnswered {
    Refused { code: String, outcome: String, message: Option<String> },
    Unknown(String),
}

/// One row as it ran: its command line, and what it answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowRun<T> {
    pub command: String,
    pub answer: Result<T, NotAnswered>,
}

/// What [`read_runners`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunnersRead {
    /// Not run: in root mode the Runtime the state root names is not the root's, or cannot be told
    /// to be (`crate::tool_may_connect`).
    NotThisRoot,
    /// Not run: an installer operation is under way at the root, or its writer lock could not be
    /// tried.
    NotRun(InstallState),
    /// Not run: the root has no Lab; or whether it has one cannot be told, and why.
    NoLab(Option<Said>),
    /// The root's Lab lacks these rows: its Runtime is a build before E2, and a newer one lists the
    /// runners. No error.
    Lacking(Vec<&'static str>),
    /// Whether the Lab has the rows cannot be told: why.
    HelpUnknown(Said),
    /// Both rows ran. `edits`: whether the Lab has `external-runner add` (E3), and with it update
    /// and remove; why that cannot be told otherwise. `attach` (L1): whether the Runtime declares
    /// `actingd-config` [`crate::runner_change::ATTACH_REVISION`], whose Lab attaches each runner to
    /// one application (`crate::actingd_config_revision`); why that cannot be told otherwise.
    Ran { list: RowRun<Listed>, check: RowRun<Checked>, edits: Result<bool, Said>, attach: Result<bool, String> },
}

/// What is lacking or not of the shape the contract gives, for [`NotAnswered::Unknown`].
fn lacks(what: &str) -> String {
    format!("the answer lacks {what}, or it is not of its shape")
}

fn text<'a>(value: &'a Value, member: &str, what: &str) -> Result<&'a str, String> {
    value.get(member).and_then(Value::as_str).ok_or_else(|| lacks(&format!("{what}{member}")))
}

fn flag(value: &Value, member: &str, what: &str) -> Result<bool, String> {
    value.get(member).and_then(Value::as_bool).ok_or_else(|| lacks(&format!("{what}{member}")))
}

fn count(value: &Value, member: &str, what: &str) -> Result<u64, String> {
    value.get(member).and_then(Value::as_u64).ok_or_else(|| lacks(&format!("{what}{member}")))
}

/// A member that is a text or `null`: `None` for `null` or absent.
fn maybe_text(value: &Value, member: &str, what: &str) -> Result<Option<String>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(lacks(&format!("{what}{member}"))),
    }
}

/// An id as the Lab wrote it: a text, else its JSON.
fn id_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// The answer's `warnings`, each `{outcome}` on one line; none when it has none.
fn warnings_of(line: &Value) -> Result<Vec<String>, String> {
    match line.get("warnings") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(warnings)) => Ok(warnings.iter().map(|warning| outcome_text(&warning["outcome"])).collect()),
        Some(_) => Err(lacks("warnings")),
    }
}

fn config_of(line: &Value) -> Result<ConfigSeen, String> {
    let config = line.get("config").filter(|config| config.is_object()).ok_or_else(|| lacks("config"))?;
    Ok(ConfigSeen {
        path: text(config, "path", "config.")?.to_owned(),
        sha256: text(config, "sha256", "config.")?.to_owned(),
        in_effect: InEffect::of(text(config, "in_effect", "config.")?),
    })
}

fn rows<'a>(line: &'a Value) -> Result<&'a Vec<Value>, String> {
    line.get("runners").and_then(Value::as_array).ok_or_else(|| lacks("runners"))
}

fn last_run_of(row: &Value, what: &str) -> Result<Option<LastRun>, String> {
    let run = match row.get("last_run") {
        None => return Err(lacks(&format!("{what}last_run"))),
        Some(Value::Null) => return Ok(None),
        Some(run) if run.is_object() => run,
        Some(_) => return Err(lacks(&format!("{what}last_run"))),
    };
    let what = format!("{what}last_run.");
    let terminal = match run.get("terminal_unix_ms") {
        None | Some(Value::Null) => None,
        Some(at) => Some(at.as_u64().ok_or_else(|| lacks(&format!("{what}terminal_unix_ms")))?),
    };
    Ok(Some(LastRun {
        request_id: run.get("request_id").and_then(id_text).ok_or_else(|| lacks(&format!("{what}request_id")))?,
        instance_id: run.get("instance_id").and_then(id_text),
        device_access: DeviceAccess::of(text(run, "device_access", &what)?),
        state: RunState::of(text(run, "state", &what)?),
        first_fact_unix_ms: count(run, "first_fact_unix_ms", &what)?,
        terminal_unix_ms: terminal,
        failure_code: maybe_text(run, "failure_code", &what)?,
    }))
}

/// A member that must be there, a text or `null`: `None` for `null`.
fn text_or_null(value: &Value, member: &str, what: &str) -> Result<Option<String>, String> {
    match value.get(member) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        _ => Err(lacks(&format!("{what}{member}"))),
    }
}

/// A row's `kind`, `home` and `instance`.
type Attachment = (Option<String>, Option<String>, Option<String>);

/// A row's `kind`, `home` and `instance`: with the answer's `instances` written (`attached`), each
/// must be there, `kind` a text; without, each is read where written.
fn attachment_of(row: &Value, what: &str, attached: bool) -> Result<Attachment, String> {
    if attached {
        Ok((
            Some(text(row, "kind", what)?.to_owned()),
            text_or_null(row, "home", what)?,
            text_or_null(row, "instance", what)?,
        ))
    } else {
        Ok((maybe_text(row, "kind", what)?, maybe_text(row, "home", what)?, maybe_text(row, "instance", what)?))
    }
}

fn listed_of(row: &Value, at: usize, attached: bool) -> Result<RunnerListed, String> {
    let what = format!("runners[{at}].");
    let (kind, home, instance) = attachment_of(row, &what, attached)?;
    Ok(RunnerListed {
        runner: text(row, "runner", &what)?.to_owned(),
        label: maybe_text(row, "label", &what)?,
        describe: described_of(row, &what)?,
        in_effect: InEffect::of(text(row, "in_effect", &what)?),
        program: text(row, "program", &what)?.to_owned(),
        program_sha256_written: flag(row, "program_sha256_written", &what)?,
        device_access: DeviceAccess::of(text(row, "device_access", &what)?),
        max_ms: count(row, "max_ms", &what)?,
        files: count(row, "files", &what)?,
        files_sha256_written: count(row, "files_sha256_written", &what)?,
        last_run: last_run_of(row, &what)?,
        kind,
        home,
        instance,
    })
}

/// The answer's `instances` (L1): `None` when it has none, as a Lab before L1 writes it.
fn instances_of(line: &Value) -> Result<Option<Vec<ApplicationRunners>>, String> {
    let rows = match line.get("instances") {
        None => return Ok(None),
        Some(Value::Array(rows)) => rows,
        Some(_) => return Err(lacks("instances")),
    };
    rows.iter()
        .enumerate()
        .map(|(at, row)| {
            let what = format!("instances[{at}].");
            let runners = row.get("runners").and_then(Value::as_array).ok_or_else(|| lacks(&format!("{what}runners")))?;
            let runners = runners
                .iter()
                .enumerate()
                .map(|(place, runner)| {
                    let what = format!("{what}runners[{place}].");
                    Ok(KindOf { runner: text(runner, "runner", &what)?.to_owned(), kind: text(runner, "kind", &what)?.to_owned() })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(ApplicationRunners { instance: text(row, "instance", &what)?.to_owned(), runners })
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

fn runs_of(line: &Value) -> Result<Option<RunsLooked>, String> {
    let runs = match line.get("runs") {
        None => return Err(lacks("runs")),
        Some(Value::Null) => return Ok(None),
        Some(runs) => runs,
    };
    Ok(Some(RunsLooked {
        since_unix_ms: count(runs, "since_unix_ms", "runs.")?,
        examined: count(runs, "examined", "runs.")?,
        complete: flag(runs, "complete", "runs.")?,
    }))
}

fn checked_of(row: &Value, at: usize) -> Result<RunnerChecked, String> {
    let what = format!("runners[{at}].");
    let files = row.get("files").and_then(Value::as_array).ok_or_else(|| lacks(&format!("{what}files")))?;
    let files = files
        .iter()
        .enumerate()
        .map(|(place, file)| {
            let what = format!("{what}files[{place}].");
            Ok(FileChecked {
                file: count(file, "file", &what)?,
                path: text(file, "path", &what)?.to_owned(),
                sha256_written: flag(file, "sha256_written", &what)?,
                state: FileState::of(text(file, "state", &what)?),
                cause: file.get("cause").filter(|cause| !cause.is_null()).map(outcome_text),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(RunnerChecked {
        runner: text(row, "runner", &what)?.to_owned(),
        in_effect: InEffect::of(text(row, "in_effect", &what)?),
        ok: flag(row, "ok", &what)?,
        files,
    })
}

/// The line of a row's answer, by its exit code: `Ok` with its top code when it answered at exit
/// 0 (success, info or warning, `crates/lab-ops/src/cli_line.rs`), the refusal when it refused, or
/// why it cannot be told.
fn answered(code: Option<i32>, line: Option<&Value>) -> Result<(&Value, String), NotAnswered> {
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return Err(NotAnswered::Unknown(format!("exit {exit}, no answer line")));
    };
    let outcome = &line["outcome"];
    let Some(top) = outcome["code"].as_str() else {
        return Err(NotAnswered::Unknown(format!("exit {exit}, a line with no outcome code: {line}")));
    };
    let category = outcome["category"].as_str();
    let passed = matches!(category, Some("success" | "info" | "warning"));
    match (code, passed) {
        (Some(0), true) => Ok((line, top.to_owned())),
        (Some(code), false) if code != 0 => Err(NotAnswered::Refused {
            code: outcome.pointer("/values/install_refusal").and_then(Value::as_str).unwrap_or(top).to_owned(),
            outcome: outcome_text(outcome),
            message: line.get("message").and_then(Value::as_str).map(str::to_owned),
        }),
        _ => Err(NotAnswered::Unknown(format!(
            "exit {exit} does not go with the outcome: {}",
            outcome_text(outcome)
        ))),
    }
}

/// Reads `external-runner`'s answer: its exit `code` and its result `line` (`None` when it wrote
/// no whole one). Done at exit 0 with every member the contract gives, a file that registers no
/// runner an empty list (`install-cli.md:2555-2556`); a refusal (`config_unreadable` among them)
/// in the Lab's own words; anything else not known.
pub fn read_list(code: Option<i32>, line: Option<&Value>) -> Result<Listed, NotAnswered> {
    let (line, top) = answered(code, line)?;
    if top != DONE {
        return Err(NotAnswered::Unknown(format!("exit 0 with {}", outcome_text(&line["outcome"]))));
    }
    let read = || -> Result<Listed, String> {
        let instances = instances_of(line)?;
        let attached = instances.is_some();
        Ok(Listed {
            config: config_of(line)?,
            runners: rows(line)?
                .iter()
                .enumerate()
                .map(|(at, row)| listed_of(row, at, attached))
                .collect::<Result<Vec<_>, String>>()?,
            runs: runs_of(line)?,
            warnings: warnings_of(line)?,
            instances,
        })
    };
    read().map_err(NotAnswered::Unknown)
}

/// Reads `external-runner check`'s answer: done, or `external_runner_unavailable` (a file of a
/// runner does not pass, a warning at exit 0), each with every member the contract gives; a
/// refusal (`runner_not_registered`, `config_unreadable`) in the Lab's own words; anything else not
/// known. An answer whose `ok` does not go with its top is not known either.
pub fn read_check(code: Option<i32>, line: Option<&Value>) -> Result<Checked, NotAnswered> {
    let (line, top) = answered(code, line)?;
    let unavailable = match top.as_str() {
        DONE => false,
        UNAVAILABLE => true,
        _ => return Err(NotAnswered::Unknown(format!("exit 0 with {}", outcome_text(&line["outcome"])))),
    };
    let read = || -> Result<Checked, String> {
        let ok = flag(line, "ok", "")?;
        if ok == unavailable {
            return Err(format!("ok {ok} does not go with the outcome: {}", outcome_text(&line["outcome"])));
        }
        Ok(Checked {
            config: config_of(line)?,
            ok,
            runners: rows(line)?.iter().enumerate().map(|(at, row)| checked_of(row, at)).collect::<Result<Vec<_>, String>>()?,
            warnings: warnings_of(line)?,
            unavailable,
        })
    };
    read().map_err(NotAnswered::Unknown)
}

/// How a run's longest time reads: whole minutes, else whole seconds, else milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxTime {
    Minutes(u64),
    Seconds(u64),
    Millis(u64),
}

/// `max_ms` as [`MaxTime`].
pub fn max_time(max_ms: u64) -> MaxTime {
    if max_ms > 0 && max_ms % 60_000 == 0 {
        MaxTime::Minutes(max_ms / 60_000)
    } else if max_ms > 0 && max_ms % 1_000 == 0 {
        MaxTime::Seconds(max_ms / 1_000)
    } else {
        MaxTime::Millis(max_ms)
    }
}

/// One row run through the root's Lab `program` and read by `read`: its command line, and what it
/// answered; its whole answer to `log`.
fn run_row<T>(
    program: &Path,
    root: &Path,
    row: &str,
    timeout: Duration,
    read: fn(Option<i32>, Option<&Value>) -> Result<T, NotAnswered>,
    log: &mut dyn FnMut(Said),
) -> RowRun<T> {
    let words: Vec<&str> = row.split(' ').collect();
    let doing = Said::new("用 Lab 读外部程序", "reading the external runners with the Lab").with(row);
    log(doing);
    match run_lab(program, root, &words, timeout) {
        Ok(answer) => {
            match answer.log_stdout() {
                Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
                None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
            }
            RowRun { answer: read(answer.code, answer.line.as_ref()), command: answer.command }
        }
        Err(why) => {
            log(Said::new("Lab 没有回答", "the Lab gave no answer").with_said(&why));
            RowRun { command: format!("{} --json {row}", program.display()), answer: Err(NotAnswered::Unknown(why.to_string())) }
        }
    }
}

/// Reads this machine's external runners from the root `root` whose Runtime's state root is
/// `state_root`: see the module's description. Every step goes to `log`: why it was not run, or
/// each command line and whole answer. It runs the Lab and waits for it, for minutes at most: call
/// it off the window's thread.
pub fn read_runners(root: &Path, state_root: &Path, log: &mut dyn FnMut(Said)) -> RunnersRead {
    if !crate::tool_may_connect(state_root) {
        log(Said::new(
            "状态根上的 Runtime 不是这个安装文件夹的，没有读外部程序",
            "the Runtime at the state root is not this installation folder's, so the external runners were not read",
        )
        .with(state_root.display()));
        return RunnersRead::NotThisRoot;
    }
    let state = install_guard::clear_to_run(root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        log(Said::new("安装器有操作在进行，没有读外部程序", "an installer operation is under way, so the external runners were not read")
            .with(state.describe()));
        return RunnersRead::NotRun(state);
    }
    let program = match look_for_lab(root) {
        Ok(Some(program)) => program,
        Ok(None) => {
            log(Said::new("安装文件夹里没有 Lab，没有读外部程序", "the installation folder has no Lab, so the external runners were not read")
                .with(root.display()));
            return RunnersRead::NoLab(None);
        }
        Err(why) => {
            log(why.clone());
            return RunnersRead::NoLab(Some(why));
        }
    };
    let mut lacking = Vec::new();
    for row in [LIST_ROW, CHECK_ROW] {
        let words: Vec<&str> = std::iter::once("help").chain(row.split(' ')).collect();
        match run_lab(&program, root, &words, HELP_TIMEOUT).and_then(|answer| help_row(&answer, row)) {
            Ok(Some(_)) => {}
            Ok(None) => lacking.push(row),
            Err(why) => {
                log(why.clone());
                return RunnersRead::HelpUnknown(why);
            }
        }
    }
    if !lacking.is_empty() {
        log(Said::new("这个安装的 Lab 没有列外部程序的命令", "this installation's Lab has no rows that list the external runners")
            .with(lacking.join(", ")));
        return RunnersRead::Lacking(lacking);
    }
    // E3: whether the page may change a runner, by the first of the three rows that came together.
    let add = crate::runner_change::ADD_ROW;
    let words: Vec<&str> = std::iter::once("help").chain(add.split(' ')).collect();
    let edits = run_lab(&program, root, &words, HELP_TIMEOUT)
        .and_then(|answer| help_row(&answer, add))
        .map(|params| params.is_some());
    if let Err(why) = &edits {
        log(why.clone());
    }
    // L1: whether the Lab attaches each runner to one application, by the revision the Runtime
    // declares, as the standby package's rows are offered (`crate::standby::offered`).
    let attach = crate::actingd_config_revision().map(|revision| crate::runner_change::attach_offered(Some(revision)));
    if let Err(why) = &attach {
        log(Said::new("读不出 Runtime 声明的 actingd-config 版本", "the actingd-config revision the Runtime declares cannot be read")
            .with(why));
    }
    let list = run_row(&program, root, LIST_ROW, LIST_TIMEOUT, read_list, log);
    let check = run_row(&program, root, CHECK_ROW, CHECK_TIMEOUT, read_check, log);
    RunnersRead::Ran { list, check, edits, attach }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The answers are of the shapes Runtime 519dd82b writes in `gate_external_e2.rs`, named at each,
    // with neutral runners and paths.

    const SOUND: &str = "engine_a";
    const BROKEN: &str = "engine_b";
    const HASH: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn envelope(code: &str, category: &str, values: Value) -> Value {
        json!({"schema_version": "actingcommand.outcome.v1", "code": code, "category": category, "values": values})
    }

    fn config(in_effect: &str) -> Value {
        json!({"path": "actingd.config.json", "sha256": HASH, "in_effect": in_effect})
    }

    /// l1: a running Runtime on the file, one runner with a run and one without.
    fn listed_line(in_effect: &str) -> Value {
        json!({
            "config": config(in_effect),
            "runners": [
                {
                    "runner": SOUND, "in_effect": in_effect, "program": "programs/sound.exe",
                    "program_sha256_written": true, "device_access": "proxy", "max_ms": 900_000,
                    "files": 2, "files_sha256_written": 1,
                    "last_run": {
                        "request_id": "req-1", "instance_id": null, "device_access": "proxy",
                        "state": "succeeded", "first_fact_unix_ms": 2_000,
                        "terminal_unix_ms": 3_000, "failure_code": null
                    }
                },
                {
                    "runner": BROKEN, "in_effect": in_effect, "program": "programs/sound.exe",
                    "program_sha256_written": false, "device_access": "lent", "max_ms": 60_000,
                    "files": 4, "files_sha256_written": 3, "last_run": null
                }
            ],
            "runs": {"since_unix_ms": 1_000, "examined": 500, "complete": false},
            "outcome": envelope("install_command_done", "success", json!({"operation": "install_external_runner", "path": "actingd.config.json"}))
        })
    }

    #[test]
    fn every_in_effect_word_is_read_and_one_not_known_is_kept_as_written() {
        for (word, wanted) in [
            ("yes", InEffect::Yes),
            ("no", InEffect::No),
            ("runtime_stopped", InEffect::RuntimeStopped),
            ("unknown", InEffect::Unknown),
            ("not_applicable", InEffect::NotApplicable),
            ("later", InEffect::Other("later".to_owned())),
        ] {
            assert_eq!(InEffect::of(word), wanted, "{word}");
            let listed = read_list(Some(0), Some(&listed_line(word))).expect("listed");
            assert_eq!(listed.config.in_effect, wanted, "{word}");
            assert!(listed.runners.iter().all(|runner| runner.in_effect == wanted), "{word}");
        }
        assert_eq!(DeviceAccess::of("lent"), DeviceAccess::Lent);
        assert_eq!(DeviceAccess::of("proxy"), DeviceAccess::Proxy);
        assert_eq!(DeviceAccess::of("shared"), DeviceAccess::Other("shared".to_owned()));
        for (word, wanted) in [
            ("not_found", RunState::NotFound),
            ("admitted", RunState::Admitted),
            ("running", RunState::Running),
            ("succeeded", RunState::Succeeded),
            ("failed", RunState::Failed),
            ("cancelled", RunState::Cancelled),
            ("interrupted_unterminated", RunState::InterruptedUnterminated),
            ("paused", RunState::Other("paused".to_owned())),
        ] {
            assert_eq!(RunState::of(word), wanted, "{word}");
        }
    }

    #[test]
    fn the_list_names_each_runner_its_newest_run_and_how_far_the_runs_were_read() {
        // gate_external_e2.rs, l1.
        let line = listed_line("yes");
        let listed = read_list(Some(0), Some(&line)).expect("listed");
        assert_eq!(listed.config, ConfigSeen { path: "actingd.config.json".to_owned(), sha256: HASH.to_owned(), in_effect: InEffect::Yes });
        assert_eq!(
            listed.runners[0],
            RunnerListed {
                runner: SOUND.to_owned(),
                label: None,
                describe: None,
                in_effect: InEffect::Yes,
                program: "programs/sound.exe".to_owned(),
                program_sha256_written: true,
                device_access: DeviceAccess::Proxy,
                max_ms: 900_000,
                files: 2,
                files_sha256_written: 1,
                last_run: Some(LastRun {
                    request_id: "req-1".to_owned(),
                    instance_id: None,
                    device_access: DeviceAccess::Proxy,
                    state: RunState::Succeeded,
                    first_fact_unix_ms: 2_000,
                    terminal_unix_ms: Some(3_000),
                    failure_code: None,
                }),
                kind: None,
                home: None,
                instance: None,
            }
        );
        // A Lab before L1: no application named, none of the three.
        assert_eq!(listed.instances, None);
        assert!(listed.unattached().is_empty() && listed.applications().is_empty());
        assert_eq!(listed.runners[1].device_access, DeviceAccess::Lent);
        assert_eq!(listed.runners[1].last_run, None);
        assert_eq!(listed.runs, Some(RunsLooked { since_unix_ms: 1_000, examined: 500, complete: false }));
        assert!(listed.warnings.is_empty());

        // A failed run names its code and its instance.
        let mut failed = line.clone();
        failed["runners"][0]["last_run"]["state"] = json!("failed");
        failed["runners"][0]["last_run"]["failure_code"] = json!("external_runner_exit_nonzero");
        failed["runners"][0]["last_run"]["instance_id"] = json!("instance_1");
        let run = read_list(Some(0), Some(&failed)).expect("listed").runners[0].last_run.clone().expect("a run");
        assert_eq!((run.state, run.failure_code.as_deref(), run.instance_id.as_deref()), (RunState::Failed, Some("external_runner_exit_nonzero"), Some("instance_1")));

        // l2: no Runtime: no runs asked, every row without one.
        let mut stopped = listed_line("runtime_stopped");
        stopped["runs"] = Value::Null;
        stopped["runners"][0]["last_run"] = Value::Null;
        let listed = read_list(Some(0), Some(&stopped)).expect("listed");
        assert_eq!(listed.runs, None);
        assert!(listed.runners.iter().all(|runner| runner.last_run.is_none()));

        // l3: its runs could not be read: a warning, the rest answered.
        let mut unread = listed_line("yes");
        unread["runs"] = Value::Null;
        unread["warnings"] = json!([{"outcome": envelope("shutdown_wait_timeout", "error", json!({"pid": 7000}))}]);
        let listed = read_list(Some(0), Some(&unread)).expect("listed");
        assert_eq!(listed.warnings.len(), 1);
        assert!(listed.warnings[0].contains("shutdown_wait_timeout"), "{:?}", listed.warnings);

        // c2: a file that registers none is an empty list, not an error.
        let mut none = listed_line("yes");
        none["runners"] = json!([]);
        assert_eq!(read_list(Some(0), Some(&none)).expect("listed").runners, Vec::new());
    }

    #[test]
    fn a_list_refused_or_of_another_shape_is_never_an_empty_list() {
        // c2: a section a start would refuse.
        let refused = json!({"outcome": {
            "code": "install_command_refused", "category": "error",
            "values": {"operation": "install_external_runner", "install_refusal": "config_unreadable", "config_key": "external_runners"},
            "causes": [{"code": "config_value_invalid", "category": "error", "relation": "caused_by"}]
        }});
        match read_list(Some(1), Some(&refused)) {
            Err(NotAnswered::Refused { code, outcome, .. }) => {
                assert_eq!(code, "config_unreadable");
                assert!(outcome.contains("config_value_invalid"), "{outcome}");
            }
            other => panic!("refused: {other:?}"),
        }
        // A member lacking, or of another shape: not known, naming it.
        for (pointer, value) in [("/runners", Value::Null), ("/runners/0/max_ms", json!("long")), ("/config/in_effect", Value::Null)] {
            let mut line = listed_line("yes");
            *line.pointer_mut(pointer).expect(pointer) = value;
            match read_list(Some(0), Some(&line)) {
                Err(NotAnswered::Unknown(why)) => assert!(why.contains("lacks"), "{pointer}: {why}"),
                other => panic!("{pointer}: {other:?}"),
            }
        }
        let mut no_runs = listed_line("yes");
        no_runs.as_object_mut().expect("an answer").remove("runs");
        assert!(matches!(read_list(Some(0), Some(&no_runs)), Err(NotAnswered::Unknown(_))));
        // No line, an exit that does not go with the outcome, another top code.
        assert!(matches!(read_list(Some(0), None), Err(NotAnswered::Unknown(_))));
        assert!(matches!(read_list(Some(1), Some(&listed_line("yes"))), Err(NotAnswered::Unknown(_))));
        assert!(matches!(read_list(Some(0), Some(&refused)), Err(NotAnswered::Unknown(_))));
        let mut other = listed_line("yes");
        other["outcome"] = envelope("install_caveat_noted", "info", json!({}));
        assert!(matches!(read_list(Some(0), Some(&other)), Err(NotAnswered::Unknown(_))));
    }

    /// c1: every file of both runners, each with its state.
    fn checked_line() -> Value {
        let file = |place: u64, path: &str, written: bool, state: &str| {
            json!({"file": place, "path": path, "sha256_written": written, "state": state})
        };
        let top = envelope(
            UNAVAILABLE,
            "warning",
            json!({"operation": "install_external_runner_check", "external_runner": BROKEN, "external_runner_file": 1, "state": "sha256_mismatch"}),
        );
        json!({
            "config": config("yes"),
            "ok": false,
            "runners": [
                {"runner": SOUND, "in_effect": "yes", "ok": true, "files": [
                    file(0, "programs/sound.exe", true, "ok"),
                    file(1, "programs/sound.bin", true, "ok"),
                    file(2, "programs/updated.bin", false, "ok")
                ]},
                {"runner": BROKEN, "in_effect": "yes", "ok": false, "files": [
                    file(0, "programs/sound.exe", false, "ok"),
                    file(1, "programs/updated.bin", true, "sha256_mismatch"),
                    file(2, "programs/gone.bin", true, "missing"),
                    file(3, "programs/sound.bin", true, "ok"),
                    {"file": 4, "path": "programs/folder.bin", "sha256_written": false, "state": "unreadable",
                     "cause": envelope("io_failed", "error", json!({"io_op": "open"}))}
                ]}
            ],
            "outcome": top
        })
    }

    #[test]
    fn the_check_lists_every_file_and_names_the_first_that_does_not_pass() {
        // gate_external_e2.rs, c1: a finding at exit 0.
        let checked = read_check(Some(0), Some(&checked_line())).expect("checked");
        assert!(checked.unavailable && !checked.ok);
        assert_eq!(checked.config.in_effect, InEffect::Yes);
        let sound = &checked.runners[0];
        assert!(sound.ok && sound.worst().is_none() && sound.failing() == 0);
        assert!(!sound.files[2].sha256_written && sound.files[2].state == FileState::Ok, "found, never compared");
        let broken = &checked.runners[1];
        assert!(!broken.ok);
        assert_eq!(broken.failing(), 3);
        assert_eq!(
            broken.files.iter().map(|file| file.state.clone()).collect::<Vec<_>>(),
            [FileState::Ok, FileState::Sha256Mismatch, FileState::Missing, FileState::Ok, FileState::Unreadable]
        );
        assert!(broken.files[4].cause.as_deref().is_some_and(|cause| cause.contains("io_failed")));
        // The one named: the first by place that does not pass, as the Runtime names it.
        let worst = broken.worst().expect("one does not pass");
        assert_eq!((worst.file, worst.state.clone()), (1, FileState::Sha256Mismatch));
        // Whatever its state, a word not known among them.
        let mut first = broken.clone();
        first.files[0].state = FileState::of("locked");
        assert_eq!(first.worst().map(|file| file.file), Some(0));

        // Every file passes: done, ok.
        let mut fine = checked_line();
        fine["runners"] = json!([checked_line()["runners"][0].clone()]);
        fine["ok"] = json!(true);
        fine["outcome"] = envelope("install_command_done", "success", json!({"operation": "install_external_runner_check"}));
        let checked = read_check(Some(0), Some(&fine)).expect("checked");
        assert!(checked.ok && !checked.unavailable && checked.runners.len() == 1);
        // An ok that does not go with the top is not known.
        let mut mismatched = fine.clone();
        mismatched["ok"] = json!(false);
        assert!(matches!(read_check(Some(0), Some(&mismatched)), Err(NotAnswered::Unknown(_))));
    }

    #[test]
    fn a_check_refused_is_said_by_its_refusal_and_a_lacking_member_is_not_known() {
        // c2: a runner the file does not register.
        let refused = json!({"outcome": envelope(
            "install_command_refused",
            "error",
            json!({"operation": "install_external_runner_check", "install_refusal": "runner_not_registered", "external_runner": "engine_z", "path": "actingd.config.json"})
        )});
        match read_check(Some(1), Some(&refused)) {
            Err(NotAnswered::Refused { code, outcome, .. }) => {
                assert_eq!(code, "runner_not_registered");
                assert!(outcome.contains("engine_z"), "{outcome}");
            }
            other => panic!("refused: {other:?}"),
        }
        let mut line = checked_line();
        line["runners"][1]["files"][1].as_object_mut().expect("a file").remove("state");
        match read_check(Some(0), Some(&line)) {
            Err(NotAnswered::Unknown(why)) => assert!(why.contains("runners[1].files[1].state"), "{why}"),
            other => panic!("not known: {other:?}"),
        }
        // A warning at exit 1, or another top code at exit 0: not known.
        assert!(matches!(read_check(Some(1), Some(&checked_line())), Err(NotAnswered::Unknown(_))));
        let mut other = checked_line();
        other["outcome"] = envelope("install_caveat_noted", "warning", json!({}));
        assert!(matches!(read_check(Some(0), Some(&other)), Err(NotAnswered::Unknown(_))));
    }

    #[test]
    fn a_longest_run_reads_in_whole_minutes_else_seconds_else_milliseconds() {
        assert_eq!(max_time(900_000), MaxTime::Minutes(15));
        assert_eq!(max_time(60_000), MaxTime::Minutes(1));
        assert_eq!(max_time(90_000), MaxTime::Seconds(90));
        assert_eq!(max_time(1_500), MaxTime::Millis(1_500));
        assert_eq!(max_time(0), MaxTime::Millis(0));
    }

    #[test]
    fn a_row_shows_the_label_and_the_programs_own_name_and_version_when_the_entry_writes_them() {
        // Runtime a7568f43 gate_external_e3.rs, d5: read, then a pointer that leads to no text, then
        // a file that is no JSON.
        let mut line = listed_line("yes");
        line["runners"][0]["label"] = json!("Neutral engine");
        line["runners"][0]["describe"] =
            json!({"file": "programs/about.json", "name": "Neutral engine", "version": "1.2.3", "read": true});
        let listed = read_list(Some(0), Some(&line)).expect("listed");
        assert_eq!(listed.runners[0].label.as_deref(), Some("Neutral engine"));
        assert_eq!(
            listed.runners[0].describe,
            Some(Described {
                file: "programs/about.json".to_owned(),
                name: Some("Neutral engine".to_owned()),
                version: Some("1.2.3".to_owned()),
                read: true,
                cause: None,
            })
        );
        assert_eq!((listed.runners[1].label.clone(), listed.runners[1].describe.clone()), (None, None));
        line["runners"][0]["describe"] = json!({"file": "programs/about.json", "name": "Neutral engine", "version": null, "read": false});
        let described = read_list(Some(0), Some(&line)).expect("listed").runners[0].describe.clone().expect("described");
        assert_eq!((described.version, described.read, described.cause), (None, false, None));
        line["runners"][0]["describe"] = json!({"file": "programs/about.json", "name": null, "version": null, "read": false,
            "cause": envelope("foreign_data_error", "error", json!({}))});
        let described = read_list(Some(0), Some(&line)).expect("listed").runners[0].describe.clone().expect("described");
        assert!(described.cause.is_some_and(|cause| cause.contains("foreign_data_error")));
        // Of another shape: not known.
        line["runners"][0]["describe"] = json!("about.json");
        assert!(matches!(read_list(Some(0), Some(&line)), Err(NotAnswered::Unknown(_))));
    }

    /// External runners L1 (Runtime 36e96c4a `external_runner.rs:113-128, 223-236, 391`): the first
    /// runner attached to one application, the second registered before 0.12.194 and attached to
    /// none; two applications, the second with nothing attached.
    fn attached_line() -> Value {
        let mut line = listed_line("yes");
        line["runners"][0]["kind"] = json!("engine");
        line["runners"][0]["home"] = json!("programs/engine-a");
        line["runners"][0]["instance"] = json!("neutral.a");
        line["runners"][1]["kind"] = json!("engine");
        line["runners"][1]["home"] = Value::Null;
        line["runners"][1]["instance"] = Value::Null;
        line["instances"] = json!([
            {"instance": "neutral.a", "runners": [{"runner": SOUND, "kind": "engine"}]},
            {"instance": "neutral.b", "runners": []}
        ]);
        line
    }

    #[test]
    fn each_runner_says_the_application_it_is_attached_to_and_the_list_names_every_application() {
        let listed = read_list(Some(0), Some(&attached_line())).expect("listed");
        let sound = &listed.runners[0];
        assert_eq!(
            (sound.kind.as_deref(), sound.home.as_deref(), sound.instance.as_deref()),
            (Some("engine"), Some("programs/engine-a"), Some("neutral.a"))
        );
        let broken = &listed.runners[1];
        assert_eq!((broken.kind.as_deref(), broken.home.as_deref(), broken.instance.as_deref()), (Some("engine"), None, None));
        assert_eq!(
            listed.instances,
            Some(vec![
                ApplicationRunners {
                    instance: "neutral.a".to_owned(),
                    runners: vec![KindOf { runner: SOUND.to_owned(), kind: "engine".to_owned() }],
                },
                ApplicationRunners { instance: "neutral.b".to_owned(), runners: Vec::new() },
            ])
        );
        assert_eq!(listed.applications(), ["neutral.a", "neutral.b"]);
        assert_eq!(listed.attached_to("neutral.a").iter().map(|runner| runner.runner.as_str()).collect::<Vec<_>>(), [SOUND]);
        assert!(listed.attached_to("neutral.b").is_empty());
        assert_eq!(listed.unattached().iter().map(|runner| runner.runner.as_str()).collect::<Vec<_>>(), [BROKEN]);
        assert_eq!(listed.runner(BROKEN).map(|runner| runner.runner.as_str()), Some(BROKEN));
        assert!(listed.runner("engine_z").is_none());
    }

    #[test]
    fn with_the_applications_written_a_row_that_lacks_where_it_belongs_is_not_known() {
        // Each of the three left out, or of another shape; `null` is only for home and instance.
        for (pointer, value) in [("/runners/0/kind", Value::Null), ("/runners/0/home", json!(7)), ("/runners/1/instance", json!(["neutral.a"]))] {
            let mut line = attached_line();
            *line.pointer_mut(pointer).expect(pointer) = value;
            match read_list(Some(0), Some(&line)) {
                Err(NotAnswered::Unknown(why)) => assert!(why.contains("lacks"), "{pointer}: {why}"),
                other => panic!("{pointer}: {other:?}"),
            }
        }
        for member in ["kind", "home", "instance"] {
            let mut line = attached_line();
            line["runners"][1].as_object_mut().expect("a row").remove(member);
            match read_list(Some(0), Some(&line)) {
                Err(NotAnswered::Unknown(why)) => assert!(why.contains(&format!("runners[1].{member}")), "{member}: {why}"),
                other => panic!("{member}: {other:?}"),
            }
        }
        // The applications themselves: of another shape, or a runner without its kind.
        for (pointer, value) in [("/instances", json!({})), ("/instances/1/runners", Value::Null), ("/instances/0/runners/0/kind", Value::Null)] {
            let mut line = attached_line();
            *line.pointer_mut(pointer).expect(pointer) = value;
            assert!(matches!(read_list(Some(0), Some(&line)), Err(NotAnswered::Unknown(_))), "{pointer}");
        }
        // Without `instances`, the three are read where written: a Lab between the two.
        let mut between = attached_line();
        between.as_object_mut().expect("an answer").remove("instances");
        between["runners"][1].as_object_mut().expect("a row").remove("home");
        let listed = read_list(Some(0), Some(&between)).expect("listed");
        assert_eq!(listed.runners[0].instance.as_deref(), Some("neutral.a"));
        assert_eq!(listed.runners[1].home, None);
        assert!(listed.unattached().is_empty(), "nothing said of where each belongs");
    }
}
