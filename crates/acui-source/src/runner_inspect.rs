// SPDX-License-Identifier: GPL-3.0-only
//! The add panel's optional step once an application is added (`crate::add_instance`): one external
//! runner attached to it from the program's own folder alone. The owner's direction: an external
//! runner (MAA first) is only ever attached to an application; a person gives the program's own
//! folder and nothing else, everything else is found; one copy (one folder) serves one application,
//! and a person whose copy is taken is told to name another, from what the Runtime's refusal carries.
//! Runtime 75bcaa34 (v0.12.198) for every Runtime line of this module:
//! `contracts/lab-operations.json:4483-4504`, the row `external-runner inspect`, and `4506-4530`,
//! `external-runner add`; `contracts/install-cli.md:2817-2854`, "Knowing a program by its folder",
//! and `2897-3006`, "Changing one external runner"; the gate
//! `crates/lab-rescue/src/install/gate_external_l2.rs`, whose answers the tests here copy.
//!
//! - **The gate** ([`offered`], [`read_gate`]): the step is offered only while the root's Lab lists
//!   `external-runner inspect` (its `help`, as `crate::external_runners` asks of its rows) and the
//!   Runtime's manifest declares `actingd-config` [`INSPECT_REVISION`] or later (as
//!   `crate::runner_change::attach_offered` and `crate::standby::offered` read it); below either,
//!   nothing of it is offered.
//! - **The look** ([`inspect_words`], [`read_inspect`]): `external-runner inspect <folder> --instance
//!   <alias>`, which writes nothing and runs no program (`lab-operations.json:4503`). It answers the
//!   kind it knows the folder for, its label, the version found against the range its host serves,
//!   the declaration's answer about the adb server, shown as written, whose copy the folder is already
//!   (`in_use`, beside a refusal too), `registration`, what an `add --plan` of the same words answers
//!   of the entry, and `add_refused`, what that add would be refused with (`install-cli.md:2840-2854`;
//!   `lab-operations.json:4494`). It is always asked with the application: without it a `null`
//!   `add_refused` does not say that the add would pass (`install-cli.md:2851-2854`).
//! - **What the look hands to the add**: its words, nothing else. An `add --instance <alias> --home
//!   <folder>` without `--declaration` takes the one declaration that knows the program, looked for as
//!   the look of those words looked (`install-cli.md:2956-2958`), and with the application the look's
//!   `registration.entry_sha256` is the digest that add's `--expect` takes (`lab-operations.json:4487`;
//!   `install-cli.md:2849-2851`). The console still asks the add's own `--plan` and confirms with that
//!   plan's digest (`crate::runner_change::Change::AddFromHome`; `install-cli.md:2982, 2999-3004`),
//!   so that what is written is what was shown just before.
//! - **The verdict** ([`verdict`], [`told`]): whether the add may be planned, and otherwise which
//!   sentence says why: the copy taken (`runner_home_in_use`, from `add_refused`, or from `in_use`
//!   should the look name no refusal), the kind the application has already, a folder no declaration
//!   knows or two do, the host's own folder, a folder the declaration leaves to the caller, any other
//!   by its code (`install-cli.md:2835-2842, 2922-2933, 2956-2963, 4220-4225`).
//! - **The run** ([`run_inspect`]): as the Settings page's reads of the external runners, only while
//!   the Runtime the state root names is the root's (`crate::tool_may_connect`) and no installer
//!   operation is under way (`install_guard`), the root's Lab as `Lab-救急`, ended at its bound: it
//!   only reads.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use acui_host::child::{outcome_text, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_host::Said;
use serde_json::Value;

use crate::add_instance::{help_row, look_for_lab, not_whole, run_lab};
use crate::external_runners::ConfigSeen;
use crate::install_guard::{self, InstallState};
use crate::runner_change::{
    config_of, flag, lacks, maybe_text, refusal_of, rows, shown_of, text, word_ok, ChangeShown, PlaceRefusal, Refusal,
};

/// The row (`lab-operations.json:4483`).
pub const INSPECT_ROW: &str = "external-runner inspect";

/// The first `actingd-config` revision whose Runtime the step is offered with: 0.12.196's
/// (`contracts/component-interfaces.md:176`), which brought the row (`install-cli.md:2817`) and an
/// `external-runner add` that finds the declaration itself when given only the program's folder.
pub const INSPECT_REVISION: u64 = 75;

/// The bound at which `help` is ended: it reads only the table its build embeds.
const HELP_TIMEOUT: Duration = Duration::from_secs(120);
/// The bound at which the look is ended: the configuration and the declarations read, a version's
/// file of at most 64 MiB, and at most `Status` and the fact snapshot of a running Runtime
/// (`lab-operations.json:4499`); it writes nothing.
pub const INSPECT_TIMEOUT: Duration = Duration::from_secs(180);
/// How far apart `install_guard::clear_to_run`'s two looks are, as the list's.
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

/// The answer's top code when it found the program.
const DONE: &str = "install_command_done";

/// Whether the step is offered by a Runtime whose manifest declares `declared` at most (`None` when it
/// does not read) and a Lab whose `help` lists the row (`listed`): both, [`INSPECT_REVISION`] or later.
pub fn offered(declared: Option<u64>, listed: bool) -> bool {
    listed && declared.is_some_and(|revision| revision >= INSPECT_REVISION)
}

/// The Lab's words after `--json` for a look at the folder `home` for the application `instance`
/// (`lab-operations.json:4483-4492`): the row, the folder, `--instance <alias>`. A value that cannot
/// be a word (empty, or begun with `-`) is refused: nothing runs.
pub fn inspect_words(home: &Path, instance: &str) -> Result<Vec<OsString>, Said> {
    word_ok("<home>", &home.to_string_lossy())?;
    word_ok("--instance", instance)?;
    let mut words: Vec<OsString> = INSPECT_ROW.split(' ').map(OsString::from).collect();
    words.push(home.as_os_str().to_owned());
    words.push("--instance".into());
    words.push(instance.into());
    Ok(words)
}

/// Whose copy a folder is already (`in_use`): the folder, the runner that has it, and the application
/// it is attached to, `None` for one attached to none (`install-cli.md:2840-2842`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse {
    pub path: String,
    pub runner: String,
    pub alias: Option<String>,
}

/// How a declaration was found (`source`): placed in the root with a host (`installed`, External
/// runners L3, asked first), beside the program's folder, or named by the caller, which the console
/// never does; another word as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Installed,
    BesideProgram,
    Given,
    Other(String),
}

impl Source {
    pub fn of(word: &str) -> Self {
        match word {
            "installed" => Self::Installed,
            "beside_program" => Self::BesideProgram,
            "given" => Self::Given,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// What a declaration looked at came to (`state`, `install-cli.md:2829-2832`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookedState {
    /// It knows the program.
    Recognised,
    /// A file of its `detect` is not in the folder: that file.
    FileMissing(Option<String>),
    /// One of the first version, which does not say how to know its program.
    NoDetect,
    /// It does not read: why, on one line.
    Unread(Option<String>),
    /// A word this console does not know, as written.
    Other(String),
}

/// One declaration looked at: its path, how it was found, its identifier, what it came to, and
/// whether it knows the program and was not asked (a placed one went first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looked {
    pub path: String,
    pub source: Source,
    pub id: Option<String>,
    pub state: LookedState,
    pub skipped: bool,
}

/// The version found (`version`, `install-cli.md:2843-2847`): the range the host serves, the file it
/// is read from, the version read, whether it was, whether it is in the range (`None` when that
/// cannot be told; outside it refuses nothing), and why it was not read, on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub min: Option<String>,
    pub max: Option<String>,
    pub file: Option<String>,
    pub version: Option<String>,
    pub read: bool,
    pub in_range: Option<bool>,
    pub cause: Option<String>,
}

/// One more folder the declaration uses (`folders`): its name, whom it is from (`declaration`, the
/// folder the declaration is in; `caller`, one given by `--dir`, which the console never gives),
/// whether it may be left out, and its path, `None` for one not given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRow {
    pub name: String,
    pub from: String,
    pub optional: bool,
    pub path: Option<String>,
}

/// A look that found the program (`lab-operations.json:4494`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspected {
    pub home: String,
    pub in_use: Option<InUse>,
    pub looked: Vec<Looked>,
    pub config: ConfigSeen,
    /// What of the Runtime could not be read, each on one line.
    pub warnings: Vec<String>,
    pub kind: String,
    pub label: Option<String>,
    /// The declaration taken: its path and how it was found.
    pub declaration: Option<(String, Source)>,
    pub version: Option<Version>,
    /// The declaration's answer about this computer's adb server, as written: shown to the person.
    pub adb_server: Option<String>,
    pub folders: Vec<FolderRow>,
    /// What the add's plan would answer of the entry; `None` when none could be composed.
    pub registration: Option<ChangeShown>,
    /// What the add would be refused with; `None` when nothing the look judges refuses it.
    pub add_refused: Option<Refusal>,
}

/// What a look answered ([`read_inspect`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectAnswer {
    /// It found the program.
    Found(Inspected),
    /// It was refused: no declaration knows the folder, two do, the application is not in the
    /// configuration, the words were refused, the configuration did not read. Whose copy the folder is
    /// and what was looked at, when the answer says them beside the refusal.
    Refused { refusal: Refusal, in_use: Option<InUse>, looked: Vec<Looked> },
    /// Not known: why.
    Unknown(String),
}

fn in_use_of(line: &Value) -> Result<Option<InUse>, String> {
    match line.get("in_use") {
        None | Some(Value::Null) => Ok(None),
        Some(in_use) => Ok(Some(InUse {
            path: text(in_use, "path")?.to_owned(),
            runner: text(in_use, "external_runner")?.to_owned(),
            alias: maybe_text(in_use, "alias")?,
        })),
    }
}

/// An outcome on one line, `None` for none.
fn cause_of(row: &Value) -> Option<String> {
    row.get("cause").filter(|cause| !cause.is_null()).map(outcome_text)
}

fn looked_of(row: &Value) -> Result<Looked, String> {
    let state = match text(row, "state")? {
        "recognised" => LookedState::Recognised,
        "file_missing" => LookedState::FileMissing(maybe_text(row, "missing")?),
        "no_detect" => LookedState::NoDetect,
        "unread" => LookedState::Unread(cause_of(row)),
        other => LookedState::Other(other.to_owned()),
    };
    Ok(Looked {
        path: text(row, "path")?.to_owned(),
        source: Source::of(text(row, "source")?),
        id: maybe_text(row, "id")?,
        state,
        skipped: row.get("skipped").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// A text, or another value as its JSON; `None` for `null` or none.
fn loose_text(value: &Value, member: &str) -> Option<String> {
    match value.get(member) {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(other) => Some(other.to_string()),
    }
}

fn version_of(row: &Value) -> Result<Version, String> {
    let in_range = match row.get("in_range") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(in_range)) => Some(*in_range),
        Some(_) => return Err(lacks("version.in_range")),
    };
    Ok(Version {
        min: loose_text(row, "min"),
        max: loose_text(row, "max"),
        file: maybe_text(row, "file")?,
        version: loose_text(row, "version"),
        read: flag(row, "read")?,
        in_range,
        cause: cause_of(row),
    })
}

fn folder_of(row: &Value) -> Result<FolderRow, String> {
    Ok(FolderRow {
        name: text(row, "name")?.to_owned(),
        from: text(row, "from")?.to_owned(),
        optional: flag(row, "optional")?,
        path: maybe_text(row, "path")?,
    })
}

/// A look that found the program, with every member the contract gives it (`lab-operations.json:
/// 4494`): `registration` and `add_refused` present, each `null` or of its shape.
fn found_of(line: &Value) -> Result<Inspected, String> {
    let registration = match line.get("registration") {
        None => return Err(lacks("registration")),
        Some(Value::Null) => None,
        Some(registration) => Some(shown_of(registration).map_err(|why| format!("registration: {why}"))?),
    };
    let add_refused = match line.get("add_refused") {
        None => return Err(lacks("add_refused")),
        Some(Value::Null) => None,
        Some(outcome) => Some(refusal_of(outcome, outcome).ok_or_else(|| lacks("add_refused"))?),
    };
    let version = match line.get("version") {
        None | Some(Value::Null) => None,
        Some(row) => Some(version_of(row)?),
    };
    let declaration = match line.get("declaration") {
        None | Some(Value::Null) => None,
        Some(row) => Some((text(row, "path")?.to_owned(), Source::of(text(row, "source")?))),
    };
    Ok(Inspected {
        home: text(line, "home")?.to_owned(),
        in_use: in_use_of(line)?,
        looked: rows(line, "declarations", looked_of)?,
        config: config_of(line)?,
        warnings: rows(line, "warnings", |warning| Ok(outcome_text(&warning["outcome"])))?,
        kind: text(line, "kind")?.to_owned(),
        label: maybe_text(line, "label")?,
        declaration,
        version,
        adb_server: maybe_text(line, "adb_server")?,
        folders: rows(line, "folders", folder_of)?,
        registration,
        add_refused,
    })
}

/// Reads a look's answer: its exit `code` and its result `line` (`None` when it wrote no whole one).
/// Exit 0 with `install_command_done`: the program found, with every member the contract gives it,
/// else not known. Exit not 0, refused: the refusal, with `in_use` and the declarations looked at
/// when the answer says them (`lab-operations.json:4503`). Anything else is not known.
pub fn read_inspect(code: Option<i32>, line: Option<&Value>) -> InspectAnswer {
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return InspectAnswer::Unknown(format!("exit {exit}, no answer line"));
    };
    let outcome = &line["outcome"];
    let Some(top) = outcome["code"].as_str() else {
        return InspectAnswer::Unknown(format!("exit {exit}, a line with no outcome code: {line}"));
    };
    let words = outcome_text(outcome);
    let passed = matches!(outcome["category"].as_str(), Some("success" | "info" | "warning"));
    if passed && code == Some(0) {
        if top != DONE {
            return InspectAnswer::Unknown(format!("exit 0 with {words}"));
        }
        return found_of(line).map_or_else(|why| InspectAnswer::Unknown(format!("{why}: {words}")), InspectAnswer::Found);
    }
    if passed || code == Some(0) || code.is_none() {
        return InspectAnswer::Unknown(format!("exit {exit} does not go with the outcome: {words}"));
    }
    let beside = || -> Result<(Option<InUse>, Vec<Looked>), String> { Ok((in_use_of(line)?, rows(line, "declarations", looked_of)?)) };
    match (refusal_of(outcome, line), beside()) {
        (Some(refusal), Ok((in_use, looked))) => InspectAnswer::Refused { refusal, in_use, looked },
        (_, Err(why)) => InspectAnswer::Unknown(format!("{why}: {words}")),
        (None, Ok(_)) => InspectAnswer::Unknown(format!("exit {exit}, a refusal with no code: {words}")),
    }
}

/// Which sentence a refusal of the look, or of the add it foretells, is said in, by its code and its
/// values; values the Lab left out are `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// Where a runner belongs, as a change's refusal says it (`Refusal::place`): above all the copy
    /// taken, `runner_home_in_use` at `/home`, whose application tells the person to name another
    /// copy in another folder (`install-cli.md:2922-2933`).
    Place(PlaceRefusal),
    /// `runner_not_recognised`: no declaration looked at (`count`) knows a program in `path`.
    NotRecognised { path: Option<String>, count: Option<u64> },
    /// `runner_kind_ambiguous`: `count` of those asked know it, and none is guessed.
    Ambiguous { path: Option<String>, count: Option<u64> },
    /// `runner_home_of_host`: `path` is the folder the declaration is in, in it or around it, the
    /// host's and never the program's (`install-cli.md:2959-2961`).
    HostFolder { path: Option<String> },
    /// The declaration leaves the folder `name` to the caller and it may not be left out, which the
    /// console never gives (`--dir <name>`, `required`; `lab-operations.json:4512`).
    FolderAsked { name: String },
    /// Any other, by its code.
    Other { code: String },
}

/// The [`Told`] of `refusal`.
pub fn told(refusal: &Refusal) -> Told {
    if let Some(place) = refusal.place() {
        return Told::Place(place);
    }
    let (path, count) = (refusal.path.clone(), refusal.count);
    match refusal.code.as_str() {
        "runner_not_recognised" => Told::NotRecognised { path, count },
        "runner_kind_ambiguous" => Told::Ambiguous { path, count },
        "runner_home_of_host" => Told::HostFolder { path },
        code => {
            let named = refusal.argument.as_deref().and_then(|argument| argument.strip_prefix("--dir "));
            match (named, refusal.argument_problem.as_deref()) {
                (Some(name), Some("required")) => Told::FolderAsked { name: name.trim().to_owned() },
                _ => Told::Other { code: code.to_owned() },
            }
        }
    }
}

/// What a look says of the add of the folder it looked at for the application `alias`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing the look judges refuses it: its plan may be asked. The identifier it would be
    /// registered by and the entry's digest.
    Free { runner: String, entry_sha256: String },
    /// The add would be refused: the sentence that says why.
    Refused(Told),
    /// Not known: why.
    Unknown(String),
}

/// The [`Verdict`] of `inspected` for the application `alias`: `add_refused` first; else a copy
/// another runner has (`in_use`), the copy taken all the same; else the entry composed for `alias`,
/// with its digest, may be planned. An entry not composed with nothing said of why, one without a
/// digest, or one for another application, is not known.
pub fn verdict(inspected: &Inspected, alias: &str) -> Verdict {
    if let Some(refusal) = &inspected.add_refused {
        return Verdict::Refused(told(refusal));
    }
    if let Some(in_use) = &inspected.in_use {
        return Verdict::Refused(Told::Place(PlaceRefusal::CopyTaken {
            alias: in_use.alias.clone(),
            runner: Some(in_use.runner.clone()),
            path: Some(in_use.path.clone()),
        }));
    }
    let Some(shown) = &inspected.registration else {
        return Verdict::Unknown("the look composed no entry and named no refusal".to_owned());
    };
    if shown.instance.as_deref() != Some(alias) {
        let other = shown.instance.as_deref().unwrap_or("(none)");
        return Verdict::Unknown(format!("the look composed the entry for the application {other}, not {alias}"));
    }
    match &shown.entry_sha256 {
        Some(digest) => Verdict::Free { runner: shown.runner.clone(), entry_sha256: digest.clone() },
        None => Verdict::Unknown("the entry the look composed has no digest".to_owned()),
    }
}

/// Whether the step is offered at the root `root` (see the module's description): the revision the
/// Runtime declares first, then the Lab's `help` of the row. `Ok(false)` below either; why it cannot
/// be told otherwise, which the panel says. Every step goes to `log`. It runs the Lab and waits for
/// it: call it off the window's thread.
pub fn read_gate(root: &Path, log: &mut dyn FnMut(Said)) -> Result<bool, Said> {
    let declared = match crate::actingd_config_revision() {
        Ok(revision) => revision,
        Err(why) => {
            let said = Said::new("读不出 Runtime 声明的 actingd-config 版本", "the actingd-config revision the Runtime declares cannot be read")
                .with(why);
            log(said.clone());
            return Err(said);
        }
    };
    if !offered(Some(declared), true) {
        log(Said::new(
            format!("Runtime 声明的 actingd-config 是 {declared}，低于 {INSPECT_REVISION}：不提供挂外部程序"),
            format!("the Runtime declares actingd-config {declared}, below {INSPECT_REVISION}: attaching an external runner is not offered"),
        ));
        return Ok(false);
    }
    let program = match look_for_lab(root) {
        Ok(Some(program)) => program,
        Ok(None) => {
            let said = Said::new("安装文件夹里没有 Lab", "the installation folder has no Lab").with(root.display());
            log(said.clone());
            return Err(said);
        }
        Err(why) => {
            log(why.clone());
            return Err(why);
        }
    };
    let words: Vec<&str> = std::iter::once("help").chain(INSPECT_ROW.split(' ')).collect();
    match run_lab(&program, root, &words, HELP_TIMEOUT).and_then(|answer| help_row(&answer, INSPECT_ROW)) {
        Ok(Some(_)) => Ok(offered(Some(declared), true)),
        Ok(None) => {
            log(Said::new(
                format!("这个安装的 Lab 没有 {INSPECT_ROW}：不提供挂外部程序"),
                format!("this installation's Lab has no {INSPECT_ROW}: attaching an external runner is not offered"),
            ));
            Ok(false)
        }
        Err(why) => {
            log(why.clone());
            Err(why)
        }
    }
}

/// What [`run_inspect`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectRun {
    /// Not run: the Runtime the state root names is not the root's.
    NotThisRoot,
    /// Not run: an installer operation is under way at the root, or its writer lock could not be
    /// tried.
    NotRun(InstallState),
    /// Not run: the root has no Lab; or whether it has one cannot be told, and why.
    NoLab(Option<Said>),
    /// Not run: the words could not be put together ([`inspect_words`]).
    Refused(Said),
    /// The look ran: its command line, and what it answered.
    Ran { command: String, answer: InspectAnswer },
}

/// A look at the folder `home` for the application `instance`, in the root `root` whose Runtime's
/// state root is `state_root`: see the module's description. Every step goes to `log`: why it was
/// not run, or its command line and whole answer. It runs the Lab and waits for it, for minutes at
/// most: call it off the window's thread.
pub fn run_inspect(root: &Path, state_root: &Path, home: &Path, instance: &str, log: &mut dyn FnMut(Said)) -> InspectRun {
    let words = match inspect_words(home, instance) {
        Ok(words) => words,
        Err(why) => {
            log(Said::new("没有认这个文件夹", "the folder was not looked at").with_said(&why));
            return InspectRun::Refused(why);
        }
    };
    if !crate::tool_may_connect(state_root) {
        log(Said::new(
            "状态根上的 Runtime 不是这个安装文件夹的，没有认这个文件夹",
            "the Runtime at the state root is not this installation folder's, so the folder was not looked at",
        )
        .with(state_root.display()));
        return InspectRun::NotThisRoot;
    }
    let state = install_guard::clear_to_run(root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        log(Said::new("安装器有操作在进行，没有认这个文件夹", "an installer operation is under way, so the folder was not looked at")
            .with(state.describe()));
        return InspectRun::NotRun(state);
    }
    let program = match look_for_lab(root) {
        Ok(Some(program)) => program,
        Ok(None) => {
            log(Said::new("安装文件夹里没有 Lab，没有认这个文件夹", "the installation folder has no Lab, so the folder was not looked at")
                .with(root.display()));
            return InspectRun::NoLab(None);
        }
        Err(why) => {
            log(why.clone());
            return InspectRun::NoLab(Some(why));
        }
    };
    let mut spec = Spec::new(&program).arg("--json").env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(root);
    for word in words {
        spec = spec.arg(word);
    }
    let command = spec.text();
    log(Said::new("用 Lab 认程序的文件夹", "looking at a program's folder with the Lab").with(&command));
    let answer = match lab::answer_or_left(&spec, INSPECT_TIMEOUT, OnTimeout::End, OnHeld::Take) {
        Ok(answer) => answer,
        Err(failed) => {
            log(Said::new("Lab 没有回答", "the Lab gave no answer").with_said(&failed.reason));
            return InspectRun::Ran { command, answer: InspectAnswer::Unknown(failed.reason.to_string()) };
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    if answer.held && line.is_none() {
        return InspectRun::Ran { command, answer: InspectAnswer::Unknown(not_whole(&answer).to_string()) };
    }
    InspectRun::Ran { command, answer: read_inspect(answer.code, line.as_ref()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external_runners::InEffect;
    use crate::runner_change::EntryPart;
    use serde_json::json;

    // The answers are of the shapes Runtime 75bcaa34 writes in `gate_external_l2.rs`, named at each
    // (its tests i1 to i4, v1 and h2), with neutral runners, applications and folders.

    const ENGINE: &str = "engine_a";
    const EMULATOR: &str = "neutral.a";
    const PHONE: &str = "neutral.phone";
    const HOME: &str = "/programs/engine";
    const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const CONFIG_DIGEST: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    /// The bench's declaration's answer about the adb server, in two lines.
    const ADB_SERVER: &str = "It stops the server at its end when told to.\nIts host never tells it to.";

    fn envelope(code: &str, category: &str, values: Value) -> Value {
        json!({"schema_version": "actingcommand.outcome.v1", "code": code, "category": category, "values": values})
    }

    fn refused(refusal: &str, more: Value) -> Value {
        let mut values = json!({"operation": "install_external_runner_inspect", "install_refusal": refusal});
        for (name, value) in more.as_object().expect("an object") {
            values[name.as_str()] = value.clone();
        }
        envelope("install_command_refused", "error", values)
    }

    /// What the add's plan answers of the entry the bench's host composes for `alias`: `composed` and
    /// `entry_members` of the gate, no overlay given.
    fn registration(alias: &str) -> Value {
        json!({
            "action": "add", "runner": ENGINE, "entry_sha256": DIGEST,
            "program": "/programs/runner-hosts/neutral/runner.exe", "program_sha256_written": true,
            "args": ["--engine={home}", "--quiet"],
            "files": 2, "files_sha256_written": 1, "bytes": 1234, "file_list": "listed",
            "device_access": "lent", "max_ms": 900_000_u64,
            "kind": ENGINE, "home": HOME, "instance": alias, "label": "Neutral engine",
            "declared_id": ENGINE,
            "matched": {"files": [{"item": "host:jobs/*.txt", "count": 1}, {"item": "engine:lib/One.bin", "count": 1}], "exclude": []},
        })
    }

    /// i1: the engine's folder looked at for the emulator's application, which nothing refuses.
    fn found() -> Value {
        json!({
            "home": HOME,
            "in_use": null,
            "declarations": [{"path": "/programs/runner-hosts/neutral/external-runner.json", "source": "beside_program",
                "id": ENGINE, "state": "recognised"}],
            "searched": ["/root/runner-hosts", "/programs/runner-hosts"],
            "config": {"path": "actingd.config.json", "sha256": CONFIG_DIGEST, "in_effect": "yes"},
            "kind": ENGINE,
            "label": "Neutral engine",
            "declaration": {"path": "/programs/runner-hosts/neutral/external-runner.json", "source": "beside_program"},
            "version": {"min": "1.2", "max": "1.4", "file": "about.json", "version": "1.2.3", "read": true, "in_range": true},
            "adb_server": ADB_SERVER,
            "folders": [
                {"name": "host", "from": "declaration", "optional": false, "path": "/programs/runner-hosts/neutral"},
                {"name": "overlay", "from": "caller", "optional": true, "path": null},
            ],
            "registration": registration(EMULATOR),
            "add_refused": null,
            "outcome": envelope(DONE, "success", json!({"operation": "install_external_runner_inspect", "installation_changed": false})),
        })
    }

    fn inspected(line: &Value) -> Inspected {
        match read_inspect(Some(0), Some(line)) {
            InspectAnswer::Found(inspected) => inspected,
            other => panic!("found: {other:?}"),
        }
    }

    fn refusal_of_line(code: Option<i32>, line: &Value) -> (Refusal, Option<InUse>, Vec<Looked>) {
        match read_inspect(code, Some(line)) {
            InspectAnswer::Refused { refusal, in_use, looked } => (refusal, in_use, looked),
            other => panic!("refused: {other:?}"),
        }
    }

    #[test]
    fn the_step_is_offered_from_revision_75_and_only_with_the_row_listed() {
        assert!(!offered(Some(74), true), "0.12.195 has no inspect and wants a declaration");
        assert!(offered(Some(INSPECT_REVISION), true) && offered(Some(77), true));
        assert!(!offered(Some(77), false), "a Lab without the row");
        assert!(!offered(None, true), "a revision not read");
    }

    #[test]
    fn the_look_is_asked_with_the_folder_and_the_application_and_nothing_else() {
        let words = |home: &str, instance: &str| {
            inspect_words(Path::new(home), instance)
                .map(|words| words.into_iter().map(|word| word.to_string_lossy().into_owned()).collect::<Vec<_>>())
        };
        assert_eq!(words(HOME, EMULATOR).expect("the words"), ["external-runner", "inspect", HOME, "--instance", EMULATOR]);
        // A folder or an application the Lab would read as an option or as none: nothing runs.
        for (home, instance) in [("", EMULATOR), ("-x", EMULATOR), (HOME, ""), (HOME, "--plan")] {
            assert!(words(home, instance).is_err(), "{home:?} {instance:?}");
        }
    }

    #[test]
    fn a_look_that_knows_the_folder_says_its_kind_version_adb_answer_and_the_entry() {
        let seen = inspected(&found());
        assert_eq!((seen.kind.as_str(), seen.label.as_deref()), (ENGINE, Some("Neutral engine")));
        assert_eq!(seen.home, HOME);
        assert_eq!(seen.in_use, None);
        assert_eq!(seen.adb_server.as_deref(), Some(ADB_SERVER));
        assert_eq!(
            seen.declaration,
            Some(("/programs/runner-hosts/neutral/external-runner.json".to_owned(), Source::BesideProgram))
        );
        let version = seen.version.as_ref().expect("a version");
        assert_eq!((version.version.as_deref(), version.read, version.in_range), (Some("1.2.3"), true, Some(true)));
        assert_eq!((version.min.as_deref(), version.max.as_deref()), (Some("1.2"), Some("1.4")));
        assert_eq!(seen.folders[1], FolderRow { name: "overlay".to_owned(), from: "caller".to_owned(), optional: true, path: None });
        assert_eq!(seen.looked[0].state, LookedState::Recognised);
        assert_eq!(seen.config.in_effect, InEffect::Yes);
        let shown = seen.registration.as_ref().expect("the entry");
        assert_eq!((shown.instance.as_deref(), shown.home.as_deref()), (Some(EMULATOR), Some(HOME)));
        assert_eq!(shown.entry.as_ref().map(|entry| entry.args[0].as_str()), Some("--engine={home}"));
        assert_eq!(seen.add_refused, None);
        // Nothing refuses it: its plan may be asked, the look's digest the one an add takes.
        assert_eq!(verdict(&seen, EMULATOR), Verdict::Free { runner: ENGINE.to_owned(), entry_sha256: DIGEST.to_owned() });
        // An entry composed for another application is not taken for this one's.
        assert!(matches!(verdict(&seen, PHONE), Verdict::Unknown(_)));
    }

    #[test]
    fn a_version_outside_the_range_or_not_read_is_shown_and_refuses_nothing() {
        // v1: outside the range; nothing written there; a file too large.
        for (row, read, in_range) in [
            (json!({"min": "1.2", "max": "1.4", "file": "about.json", "version": "1.5", "read": true, "in_range": false}), true, Some(false)),
            (json!({"min": null, "max": "4", "file": null, "version": null, "read": false, "in_range": null}), false, None),
            (
                json!({"min": "1.2", "max": "1.4", "file": "about.json", "version": null, "read": false, "in_range": null,
                    "cause": envelope("mcp_file_too_large", "error", json!({"limit_bytes": 67_108_864_u64}))}),
                false,
                None,
            ),
        ] {
            let mut line = found();
            line["version"] = row;
            let seen = inspected(&line);
            let version = seen.version.as_ref().expect("a version");
            assert_eq!((version.read, version.in_range), (read, in_range), "{version:?}");
            assert!(matches!(verdict(&seen, EMULATOR), Verdict::Free { .. }));
        }
        let mut line = found();
        line["version"]["cause"] = envelope("mcp_file_too_large", "error", json!({"limit_bytes": 67_108_864_u64}));
        assert!(inspected(&line).version.and_then(|version| version.cause).is_some_and(|cause| cause.contains("mcp_file_too_large")));
        // A declaration without versions.
        line["version"] = Value::Null;
        assert_eq!(inspected(&line).version, None);
    }

    #[test]
    fn a_copy_another_application_has_is_told_to_be_named_in_another_folder() {
        // i4: the folder the emulator's application has, looked at for the phone's.
        let mut line = found();
        line["in_use"] = json!({"path": HOME, "external_runner": ENGINE, "alias": EMULATOR});
        line["registration"] = registration(PHONE);
        line["add_refused"] = refused(
            "runner_home_in_use",
            json!({"path": HOME, "external_runner": ENGINE, "alias": EMULATOR, "json_pointer": "/home"}),
        );
        let seen = inspected(&line);
        assert_eq!(seen.in_use, Some(InUse { path: HOME.to_owned(), runner: ENGINE.to_owned(), alias: Some(EMULATOR.to_owned()) }));
        let taken = PlaceRefusal::CopyTaken { alias: Some(EMULATOR.to_owned()), runner: Some(ENGINE.to_owned()), path: Some(HOME.to_owned()) };
        assert_eq!(verdict(&seen, PHONE), Verdict::Refused(Told::Place(taken)));
        let refusal = seen.add_refused.as_ref().expect("the add's refusal");
        assert!(refusal.outcome.contains("runner_home_in_use"), "{}", refusal.outcome);

        // A registration of before has that copy, attached to none, and the look names no refusal:
        // the copy is taken all the same.
        let mut line = found();
        line["in_use"] = json!({"path": HOME, "external_runner": "engine_old", "alias": null});
        let unattached = PlaceRefusal::CopyTaken { alias: None, runner: Some("engine_old".to_owned()), path: Some(HOME.to_owned()) };
        assert_eq!(verdict(&inspected(&line), EMULATOR), Verdict::Refused(Told::Place(unattached)));

        // The kind the application has already, and another folder that still names the copy.
        let mut line = found();
        line["add_refused"] = refused("runner_kind_in_use", json!({"alias": EMULATOR, "external_runner": ENGINE}));
        assert_eq!(
            verdict(&inspected(&line), EMULATOR),
            Verdict::Refused(Told::Place(PlaceRefusal::KindTaken { alias: Some(EMULATOR.to_owned()), runner: Some(ENGINE.to_owned()) }))
        );
        line["add_refused"] = refused(
            "runner_home_in_use",
            json!({"path": HOME, "external_runner": ENGINE, "alias": EMULATOR, "json_pointer": "/args/0"}),
        );
        assert!(matches!(
            verdict(&inspected(&line), EMULATOR),
            Verdict::Refused(Told::Place(PlaceRefusal::CopyNamed { part: EntryPart::Arg(0), .. }))
        ));
    }

    #[test]
    fn a_folder_no_declaration_knows_or_two_do_is_not_guessed_at() {
        // i2: three declarations looked at, none knows it.
        let line = json!({
            "home": "/programs/data",
            "in_use": null,
            "declarations": [
                {"path": "/programs/runner-hosts/broken/external-runner.json", "source": "beside_program", "id": null, "state": "unread",
                    "cause": refused("runner_declaration_invalid", json!({"path": "/programs/runner-hosts/broken/external-runner.json"}))},
                {"path": "/programs/runner-hosts/neutral/external-runner.json", "source": "beside_program", "id": ENGINE,
                    "state": "file_missing", "missing": "lib/One.bin"},
                {"path": "/programs/runner-hosts/older/external-runner.json", "source": "beside_program", "id": "engine_b", "state": "no_detect"},
            ],
            "searched": ["/root/runner-hosts", "/programs/runner-hosts"],
            "config": {"path": "actingd.config.json", "sha256": CONFIG_DIGEST, "in_effect": "yes"},
            "outcome": refused("runner_not_recognised", json!({"path": "/programs/data", "count": 3})),
        });
        let (refusal, in_use, looked) = refusal_of_line(Some(1), &line);
        assert_eq!(told(&refusal), Told::NotRecognised { path: Some("/programs/data".to_owned()), count: Some(3) });
        assert_eq!(in_use, None);
        let states: Vec<LookedState> = looked.iter().map(|looked| looked.state.clone()).collect();
        assert!(matches!(&states[0], LookedState::Unread(Some(cause)) if cause.contains("runner_declaration_invalid")), "{states:?}");
        assert_eq!(states[1], LookedState::FileMissing(Some("lib/One.bin".to_owned())));
        assert_eq!(states[2], LookedState::NoDetect);
        assert_eq!(looked[0].id, None);

        // i4: a folder in a copy another runner has is no program, and that copy all the same.
        let mut inside = line.clone();
        inside["in_use"] = json!({"path": HOME, "external_runner": ENGINE, "alias": EMULATOR});
        let (_, in_use, _) = refusal_of_line(Some(1), &inside);
        assert_eq!(in_use.and_then(|in_use| in_use.alias), Some(EMULATOR.to_owned()));

        // i3: two know it.
        let mut two = line;
        two["outcome"] = refused("runner_kind_ambiguous", json!({"path": HOME, "count": 2}));
        let (refusal, _, _) = refusal_of_line(Some(1), &two);
        assert_eq!(told(&refusal), Told::Ambiguous { path: Some(HOME.to_owned()), count: Some(2) });
    }

    #[test]
    fn the_hosts_own_folder_and_a_folder_left_to_the_caller_refuse_the_add_by_name() {
        // h2: the folder the declaration is in, looked at: no entry composed, the add's refusal named.
        let mut line = found();
        line["registration"] = Value::Null;
        line["add_refused"] = refused(
            "runner_home_of_host",
            json!({"path": "/programs/runner-hosts/neutral", "json_pointer": "/home"}),
        );
        assert_eq!(
            verdict(&inspected(&line), EMULATOR),
            Verdict::Refused(Told::HostFolder { path: Some("/programs/runner-hosts/neutral".to_owned()) })
        );
        // A folder the declaration leaves to the caller, required: the Lab's words of `--dir <name>`.
        line["add_refused"] = envelope("actingctl_usage_invalid", "error", json!({"argument": "--dir overlay", "argument_problem": "required"}));
        assert_eq!(verdict(&inspected(&line), EMULATOR), Verdict::Refused(Told::FolderAsked { name: "overlay".to_owned() }));
        // Any other, by its code.
        line["add_refused"] = refused("runner_home_unrelated", json!({"path": HOME, "external_runner": ENGINE}));
        assert!(matches!(verdict(&inspected(&line), EMULATOR), Verdict::Refused(Told::Place(PlaceRefusal::Unrelated { .. }))));
        line["add_refused"] = refused("runner_files_too_many", json!({"count": 513, "limit_count": 512}));
        assert_eq!(verdict(&inspected(&line), EMULATOR), Verdict::Refused(Told::Other { code: "runner_files_too_many".to_owned() }));
        // No entry and nothing said of why: not known.
        line["add_refused"] = Value::Null;
        assert!(matches!(verdict(&inspected(&line), EMULATOR), Verdict::Unknown(_)));
    }

    #[test]
    fn a_look_refused_or_of_another_shape_is_said_so_never_guessed() {
        // i1: an application the configuration does not have.
        let gone = json!({"outcome": refused("instance_invalid", json!({"alias": "neutral.gone"}))});
        let (refusal, _, _) = refusal_of_line(Some(1), &gone);
        assert_eq!(told(&refusal), Told::Place(PlaceRefusal::NoApplication { alias: Some("neutral.gone".to_owned()) }));
        // i1: a folder that is not absolute.
        let usage = json!({"outcome": envelope("actingctl_usage_invalid", "error", json!({"argument": "<home>", "argument_problem": "not_absolute"}))});
        let (refusal, _, _) = refusal_of_line(Some(2), &usage);
        assert_eq!(told(&refusal), Told::Other { code: "actingctl_usage_invalid".to_owned() });
        assert_eq!(refusal.argument.as_deref(), Some("<home>"));
        // A found answer that lacks a member the contract gives it, or whose exit does not go with it.
        for member in ["registration", "add_refused", "kind", "config", "home"] {
            let mut lacking = found();
            lacking.as_object_mut().expect("an answer").remove(member);
            assert!(matches!(read_inspect(Some(0), Some(&lacking)), InspectAnswer::Unknown(_)), "{member}");
        }
        let mut odd = found();
        odd["add_refused"] = json!({"values": {}});
        assert!(matches!(read_inspect(Some(0), Some(&odd)), InspectAnswer::Unknown(_)));
        assert!(matches!(read_inspect(Some(1), Some(&found())), InspectAnswer::Unknown(_)));
        assert!(matches!(read_inspect(Some(0), Some(&gone)), InspectAnswer::Unknown(_)));
        assert!(matches!(read_inspect(Some(0), None), InspectAnswer::Unknown(_)));
    }
}
