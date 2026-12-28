// SPDX-License-Identifier: GPL-3.0-only
//! The external programs an install gives its applications (External runners L1 to L3): MAA first,
//! a program the person placed on this machine (nothing is downloaded), one copy, one folder, for
//! one application. The person gives only the program's own folder; the install set carries the
//! host that knows it, which the game's resource bundle build makes (`set::HostEntry`). The root's
//! own Lab, `<root>\tools\actinglab.exe`, places the host and registers each folder into the
//! configuration before the first start. The lines named here are those of Runtime b550c845
//! (0.12.199): `contracts/install-cli.md:2817-2854`, "Knowing a program by its folder";
//! `2855-2896`, "The hosts placed in the root"; `2897-3089`, "Changing one external runner"
//! (`--config <file>` at 3074-3089); `contracts/lab-operations.json:4497-4545` and `4591-4610`.
//!
//! - **What the Lab can do** ([`ask`]): `actinglab --json help <row>` answers the row of the
//!   operation table its build embeds, as `devices::ask` asks; an install needs [`NEEDED`] of the
//!   three rows, the window `inspect`'s alone ([`WINDOW_NEEDS`]).
//! - **The host** ([`host_place`], [`judge_host_place`]): `external-runner host place <zip> --sums
//!   <file>` unpacks one version of it into `<root>\runner-hosts\<kind>\<version>` of the root the
//!   Lab runs from, in one journalled operation, and changes no registration. It takes no
//!   `--config`, and it runs only in a root the Lab can locate, one whose `actingd.config.json`
//!   names its state root (Runtime `crates/lab-rescue/src/rescue.rs:4701-4725`, `answer_here`;
//!   `crates/lab-ops/src/locate.rs:118-133, 331-338`): the install places it once the
//!   configuration is in place, before it is handed over and before any start.
//! - **What a folder holds** ([`inspect`], [`read_inspect`]): `external-runner inspect <folder>
//!   [--instance <alias>] [--declaration <file>] --config <candidate>` names the program's kind, its
//!   version as read from its files, whose copy the folder is already (`in_use`), the declaration's
//!   word on the adb server, and with `--instance` the entry an add would write and its digest. It
//!   writes nothing and runs no program. A candidate is read in place of a root's configuration,
//!   so no Runtime is asked; the placed hosts of the root the Lab runs from are asked all the same
//!   (`rescue.rs:4710-4720`).
//! - **The registration** ([`plan`], [`add`]): `external-runner add --instance <alias> --home
//!   <folder> --config <candidate> --plan` writes nothing and answers the entry's digest; the same
//!   with `--expect <digest>` writes the candidate, the version before kept beside it as
//!   `<candidate>.prev-<ms>` (`backup`). With `--config` no Runtime is asked, no operation
//!   journalled and no lock taken; the root's own configuration is no candidate, a copy beside it
//!   is (`install-cli.md:3074-3089`).
//! - **What is read** ([`read_plan`], [`judge_add`]): the plan's runner, digest, label, files and
//!   what a link led out of its folder (`outside`); the change's `backup`; a refusal in a person's
//!   words by its `install_refusal`, its values after them ([`refused`]).
//! - **What leads out of a folder** is not registered here: the console asks a person to say they
//!   read it before the change (`outside`, `external-runner-declaration.md:61-66`), and an install
//!   has no one to ask, so the step stops, naming it, before anything is written.
//! - **One copy, one application**: two applications naming one folder are refused before
//!   anything is written (`plan::runner_problems`); a copy another runner of the configuration has
//!   is `in_use`, which the install refuses before its add, in the Runtime's words
//!   ([`copy_in_use`]).

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::archive::Archive;
use crate::child::{outcome_of, outcome_text, NoOutput, OnHeld, OnTimeout};
use crate::devices;
use crate::runtime::{self, Answer};
use crate::set::HOST_DECLARATION;
use crate::text::Said;

pub use acui_host::external_runner::{
    attach_words, host_place_words, inspect_words, Attach, Step, ADD_ROW, HOST_PLACE_ROW, INSPECT_ROW,
};

/// The parameters an install needs of each row: the host placed from its zip and sums, the folder
/// looked at for an application against a candidate, and the add from the folder alone against it,
/// in two steps.
pub const NEEDED: [(&str, &[&str]); 3] = [
    (HOST_PLACE_ROW, &["zip", "sums"]),
    (INSPECT_ROW, &["home", "instance", "config"]),
    (ADD_ROW, &["instance", "home", "plan", "expect", "config"]),
];
/// What the window's look at a folder needs: `inspect` with a declaration and a candidate.
pub const WINDOW_NEEDS: [(&str, &[&str]); 1] = [(INSPECT_ROW, &["home", "declaration", "config"])];
/// A host is unpacked, read again and renamed in: never ended.
pub const PLACE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// A look at a folder reads its files and writes nothing: ended at this.
pub const INSPECT_TIMEOUT: Duration = Duration::from_secs(2 * 60);
/// A plan reads the program's files and hashes the host's, and writes nothing: ended at this.
pub const PLAN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// The change hashes them again and writes the candidate: never ended.
pub const ADD_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Every answer's success.
pub const DONE: &str = "install_command_done";

/// Each parameter of `needed` not among those each row's `help` answered (`given`, in `needed`'s
/// order; `None` for a row that answered none), each named with its row.
pub fn missing_params(needed: &[(&str, &[&str])], given: &[Option<Vec<String>>]) -> Vec<String> {
    let mut missing = Vec::new();
    for (at, (row, wanted)) in needed.iter().enumerate() {
        let names = given.get(at).and_then(Option::as_deref);
        for name in *wanted {
            if !names.is_some_and(|names| names.iter().any(|have| have.as_str() == *name)) {
                missing.push(format!("{row} {name}"));
            }
        }
    }
    missing
}

/// What [`ask`] found: what the Lab lacks (empty: it does what is asked of it), and its answers,
/// for the log.
#[derive(Debug, Clone)]
pub struct Asked {
    pub missing: Vec<String>,
    pub answers: Vec<Answer>,
}

/// The root's Lab asked for each row of `needed` (see the module's description). An answer that is
/// no success, or names no parameters of that row (a Lab without it answers another entry or a
/// refusal), counts as a row that takes none.
pub fn ask(root: &Path, needed: &[(&str, &[&str])]) -> Result<Asked, Said> {
    let mut answers = Vec::new();
    let mut given = Vec::new();
    for (row, _) in needed {
        let words: Vec<OsString> = std::iter::once("help").chain(row.split(' ')).map(OsString::from).collect();
        let answer = runtime::lab(root, &words, devices::HELP_TIMEOUT, OnTimeout::End)?;
        given.push(if answer.ok() { answer.line.as_ref().and_then(|line| devices::param_names(line, row)) } else { None });
        answers.push(answer);
    }
    Ok(Asked { missing: missing_params(needed, &given), answers })
}

/// `actinglab --json external-runner host place <zip> --sums <sums>`: it writes the root, so one
/// past its time is left running, and says so ([`NoOutput::left_running`]).
pub fn host_place(root: &Path, zip: &Path, sums: &Path) -> Result<Answer, NoOutput> {
    let words = host_place_words(zip, sums, false)?;
    runtime::lab_or_left(root, &words, PLACE_TIMEOUT, OnTimeout::Leave, OnHeld::Fail)
}

/// `actinglab --json external-runner inspect <home> [--instance <alias>] [--declaration <file>]
/// --config <candidate>`: it writes nothing, so it is ended at its bound.
pub fn inspect(root: &Path, home: &Path, instance: Option<&str>, declaration: Option<&Path>, candidate: &Path) -> Result<Answer, Said> {
    let words = inspect_words(home, instance, declaration, Some(candidate))?;
    runtime::lab(root, &words, INSPECT_TIMEOUT, OnTimeout::End)
}

/// `actinglab --json external-runner add --instance <alias> --home <folder> --config <candidate>
/// --plan`: writes nothing, so it is ended at its bound.
pub fn plan(root: &Path, attach: &Attach, candidate: &Path) -> Result<Answer, Said> {
    let words = attach_words(attach, &Step::Plan, Some(candidate))?;
    runtime::lab(root, &words, PLAN_TIMEOUT, OnTimeout::End)
}

/// The same with `--expect <digest>`: it writes the candidate, so a change past its time is left
/// running, and says so ([`NoOutput::left_running`]).
pub fn add(root: &Path, attach: &Attach, expect: &str, candidate: &Path) -> Result<Answer, NoOutput> {
    let words = attach_words(attach, &Step::Confirm { expect: Some(expect.to_owned()) }, Some(candidate))?;
    runtime::lab_or_left(root, &words, ADD_TIMEOUT, OnTimeout::Leave, OnHeld::Fail)
}

fn exit_text(code: Option<i32>) -> String {
    format!("exit {}", code.map_or_else(|| "(none)".to_owned(), |code| code.to_string()))
}

fn lacks(member: &str, line: &Value) -> Said {
    Said::new(format!("Lab 的答复缺 {member}，或不是它该有的样子"), format!("the Lab's answer lacks {member}, or it is not of its shape"))
        .with(outcome_text(&line["outcome"]))
}

/// What a copy another application has already is refused with, in the Runtime's words
/// (`runner_home_in_use`: "put a copy of the program in another folder and name that one",
/// `lab-operations.json:4524`).
pub fn copy_in_use(alias: Option<&str>) -> Said {
    match alias {
        Some(alias) => Said::new(
            format!("这份 MAA 已经给了应用「{alias}」：一份只能给一个应用用。另放一份 MAA 到别的文件夹，再选那个文件夹。"),
            format!("this copy of MAA is the application \"{alias}\"'s already: one copy serves one application. Put another copy of MAA in another folder and name that one."),
        ),
        None => Said::new(
            "这份 MAA 已经登记过（还没接给任何应用）：一份只能给一个应用用。另放一份 MAA 到别的文件夹，再选那个文件夹。",
            "this copy of MAA is registered already (attached to no application): one copy serves one application. Put another copy of MAA in another folder and name that one.",
        ),
    }
}

/// A refusal of any of the rows in a person's words, by its `install_refusal` (else its top code),
/// then its exit code and outcome with every value and link: the path, the member at fault, the
/// counts, the digests ([`outcome_text`]).
pub fn refused(code: Option<i32>, line: &Value) -> Said {
    let outcome = &line["outcome"];
    let values = &outcome["values"];
    let reason = values["install_refusal"].as_str().or_else(|| outcome["code"].as_str());
    let said = match reason {
        Some("runner_not_recognised") => Said::new(
            "认不出这个文件夹里是哪个外部程序：选的应当是 MAA 自己的文件夹（里面有 MAA 的程序文件），而且安装集带的宿主要认得它",
            "the program in this folder is not recognised: the folder is to be MAA's own (holding MAA's program files), and a host the install set carries is to know it",
        ),
        Some("runner_kind_ambiguous") => Said::new(
            "不止一个宿主认得这个文件夹里的程序，向导不替人挑",
            "more than one host knows the program in this folder, and the wizard does not pick one",
        ),
        Some("runner_home_in_use") => copy_in_use(values["alias"].as_str()),
        Some("runner_kind_in_use") => Said::new("这个应用已经接了一个同类的外部程序", "the application has an external program of that kind already"),
        Some("runner_home_unrelated") => Said::new(
            "外部程序不在这个文件夹里，它的参数也没有用到这个文件夹",
            "the program is not in this folder, and none of its arguments names it",
        ),
        Some("runner_home_of_host") => Said::new(
            "选的是宿主自己的文件夹，不是 MAA 的文件夹",
            "the folder chosen is the host's own, not MAA's",
        ),
        Some("instance_invalid") => Said::new("设置里没有这个应用", "the configuration has no such application"),
        Some("interface_edge") => Said::new(
            "安装集里的 Runtime 不认接给应用的外部程序（它的 actingd-config 太旧）",
            "the install set's Runtime does not read an external program attached to an application (its actingd-config is too old)",
        ),
        Some("runner_host_attachment_invalid") => Said::new("外部程序宿主的附件不对", "the external program host's attachment is not right"),
        Some("runner_host_version_exists") => Said::new(
            "这个版本的外部程序宿主已经在安装位置里了，向导不替换",
            "this version of the external program host is in the install folder already, and the wizard replaces nothing",
        ),
        Some("runner_exists") => Said::new("设置里已经登记了一个同名的外部程序", "the configuration registers an external runner of that identifier already"),
        Some("runner_declaration_invalid") => Said::new(
            "外部程序的声明读不出，或者不是外部程序声明的格式",
            "the external program's declaration does not read, or is not of a declaration's format",
        ),
        Some("runner_file_unmatched") => Said::new(
            "声明写到的程序或文件，在文件夹里找不到",
            "a program or file the declaration names is not in the folders",
        ),
        Some("runner_files_too_many") => Said::new("声明列出的文件超过 512 个", "the declaration lists more than 512 files"),
        Some("runner_entry_changed") => Said::new(
            "看过要登记什么之后、登记之前，外部程序的文件变了",
            "the external program's files changed between the look at what would be registered and the registration",
        ),
        Some("config_unreadable") => Said::new("配置候选读不出", "the configuration candidate cannot be read"),
        Some("owner_lock_held") => Said::new(
            "配置候选所在的安装位置正有 Runtime 在用",
            "a Runtime runs on the install folder the configuration candidate is in",
        ),
        Some("install_root_unresolved") | Some("install_state_root_unresolved") => Said::new(
            "Lab 找不到它所在的安装位置，或者那里的设置还没有就位",
            "the Lab cannot locate the install folder it is in, or that folder's configuration is not in place yet",
        ),
        Some("actingctl_usage_invalid") => Said::new("Lab 不接受这行命令", "the Lab does not take the command line"),
        _ => Said::new("Lab 拒绝了这一步", "the Lab refused this step"),
    };
    said.with(format!("{}; {}", exit_text(code), outcome_text(outcome)))
}

/// Whether an answer is the row's success: exit 0 and `install_command_done`.
fn succeeded(code: Option<i32>, line: &Value) -> bool {
    code == Some(0) && outcome_of(line).code.as_deref() == Some(DONE)
}

/// What a placement of a host says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPlaced {
    /// Its kind (the declaration's identifier) and its version, as the host says them.
    pub kind: String,
    pub version: String,
    pub label: Option<String>,
    /// The folder it is in: `<root>\runner-hosts\<kind>\<version>`.
    pub folder: String,
    /// Whether it is the newest of its kind in the root, the one inspect and add ask.
    pub newest: bool,
}

/// `host place`'s answer judged: exit 0, `install_command_done`, no plan, with its kind, version
/// and folder; else why not, a refusal in a person's words ([`refused`]), the attachment's problem
/// (`runner_host_problem`) among the values.
pub fn judge_host_place(code: Option<i32>, line: Option<&Value>) -> Result<HostPlaced, Said> {
    let Some(line) = line else {
        return Err(Said::new("放外部程序宿主没有答复结果行", "the placement of the external program host has no result line").with(exit_text(code)));
    };
    if !succeeded(code, line) {
        return Err(refused(code, line));
    }
    if line["plan"].as_bool() == Some(true) {
        return Err(Said::new("放宿主答复的是预演，什么都没放", "the placement answered a plan and placed nothing").with(outcome_text(&line["outcome"])));
    }
    let text = |member: &str| line[member].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    Ok(HostPlaced {
        kind: text("kind").ok_or_else(|| lacks("kind", line))?,
        version: text("version").ok_or_else(|| lacks("version", line))?,
        label: text("label"),
        folder: text("folder").ok_or_else(|| lacks("folder", line))?,
        newest: line["newest"].as_bool().unwrap_or(false),
    })
}

/// The program's version as `inspect` read it from its files (`version`; nothing is run).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionSeen {
    /// The version read, `None` when it was not (`read` false).
    pub version: Option<String>,
    /// Whether it lies in the range the host serves; `None` when that cannot be told. One outside
    /// it is shown and refuses nothing.
    pub in_range: Option<bool>,
    pub min: Option<String>,
    pub max: Option<String>,
}

/// Whose copy the folder is already (`in_use`): the runner, and the application it is attached to
/// (`None` for one attached to none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse {
    pub path: String,
    pub runner: String,
    pub alias: Option<String>,
}

/// What `inspect` says of a folder whose program it knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspected {
    pub kind: String,
    pub label: Option<String>,
    /// `None` for a declaration that says no versions.
    pub version: Option<VersionSeen>,
    /// The declaration's word on this computer's adb server, as it is written, to be shown.
    pub adb_server: Option<String>,
    pub in_use: Option<InUse>,
    /// With `--instance`: the digest of the entry an add would write.
    pub entry_sha256: Option<String>,
    /// The outcome an add would be refused with over the entry, in a person's words.
    pub add_refused: Option<Said>,
}

fn in_use_of(line: &Value) -> Option<InUse> {
    let in_use = &line["in_use"];
    Some(InUse {
        path: in_use["path"].as_str()?.to_owned(),
        runner: in_use["external_runner"].as_str()?.to_owned(),
        alias: in_use["alias"].as_str().map(str::to_owned),
    })
}

/// `inspect`'s answer read: exit 0, `install_command_done`, with its `kind`; else why not, a
/// refusal in a person's words ([`refused`]), whose copy the folder is said after it when the
/// answer says so (`in_use` is beside a refusal too).
pub fn read_inspect(code: Option<i32>, line: Option<&Value>) -> Result<Inspected, Said> {
    let Some(line) = line else {
        return Err(Said::new("查看外部程序的文件夹没有答复结果行", "the look at the external program's folder has no result line").with(exit_text(code)));
    };
    if !succeeded(code, line) {
        let mut said = refused(code, line);
        if let Some(in_use) = in_use_of(line) {
            said = said.with_said(&copy_in_use(in_use.alias.as_deref()));
        }
        return Err(said);
    }
    let kind = line["kind"].as_str().filter(|kind| !kind.is_empty()).ok_or_else(|| lacks("kind", line))?;
    let version = match &line["version"] {
        Value::Null => None,
        Value::Object(_) => {
            let seen = &line["version"];
            Some(VersionSeen {
                version: seen["version"].as_str().filter(|_| seen["read"].as_bool() == Some(true)).map(str::to_owned),
                in_range: seen["in_range"].as_bool(),
                min: seen["min"].as_str().map(str::to_owned),
                max: seen["max"].as_str().map(str::to_owned),
            })
        }
        _ => return Err(lacks("version", line)),
    };
    let add_refused = match &line["add_refused"] {
        Value::Null => None,
        refusal @ Value::Object(_) => Some(refused(Some(1), &serde_json::json!({ "outcome": refusal }))),
        _ => return Err(lacks("add_refused", line)),
    };
    Ok(Inspected {
        kind: kind.to_owned(),
        label: line["label"].as_str().map(str::to_owned),
        version,
        adb_server: line["adb_server"].as_str().map(str::to_owned),
        in_use: in_use_of(line),
        entry_sha256: line["registration"]["entry_sha256"].as_str().map(str::to_owned),
        add_refused,
    })
}

/// What a plan says of the entry an add would register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The identifier it would be registered by.
    pub runner: String,
    /// The entry's digest, which the change carries back (`--expect`).
    pub entry_sha256: String,
    pub label: Option<String>,
    /// How many files it registers, the program not counted.
    pub files: u64,
    /// What a link led out of its folder, each `<item> <place> → <path>`.
    pub outside: Vec<String>,
}

/// `--plan`'s answer read: exit 0, `install_command_done`, `plan` true and `unchanged` false (an
/// add always changes the entry), with its `runner`, `entry_sha256` and `files`; else why not, a
/// refusal in a person's words ([`refused`]).
pub fn read_plan(code: Option<i32>, line: Option<&Value>) -> Result<Planned, Said> {
    let Some(line) = line else {
        return Err(Said::new("外部程序的预演没有答复结果行", "the external runner's plan has no result line").with(exit_text(code)));
    };
    if !succeeded(code, line) {
        return Err(refused(code, line));
    }
    if line["plan"].as_bool() != Some(true) {
        return Err(lacks("plan", line));
    }
    if line["unchanged"].as_bool() != Some(false) {
        return Err(Said::new("预演说这次登记什么都不会改", "the plan says the registration would change nothing").with(outcome_text(&line["outcome"])));
    }
    let text = |member: &str| line[member].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    let runner = text("runner").ok_or_else(|| lacks("runner", line))?;
    let entry_sha256 = text("entry_sha256").ok_or_else(|| lacks("entry_sha256", line))?;
    let files = line["files"].as_u64().ok_or_else(|| lacks("files", line))?;
    let outside = match &line["outside"] {
        Value::Null => Vec::new(),
        Value::Array(rows) => rows
            .iter()
            .map(|row| match (row["item"].as_str(), row["place"].as_str(), row["path"].as_str()) {
                (Some(item), Some(place), Some(path)) => Ok(format!("{item} {place} → {path}")),
                _ => Err(lacks("outside", line)),
            })
            .collect::<Result<Vec<String>, Said>>()?,
        _ => return Err(lacks("outside", line)),
    };
    Ok(Planned { runner, entry_sha256, label: text("label"), files, outside })
}

/// What the change wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub runner: String,
    /// Where the candidate as it was before is kept (`<candidate>.prev-<ms>`).
    pub backup: String,
}

/// The change's answer judged: exit 0, `install_command_done`, no plan, the entry registered the one
/// the plan answered (`expected`, its `entry_sha256`), and where the candidate before is kept
/// (`backup`); else why not, a refusal in a person's words ([`refused`]).
pub fn judge_add(code: Option<i32>, line: Option<&Value>, expected: &str) -> Result<Added, Said> {
    let Some(line) = line else {
        return Err(Said::new("外部程序的登记没有答复结果行", "the external runner's registration has no result line").with(exit_text(code)));
    };
    if !succeeded(code, line) {
        return Err(refused(code, line));
    }
    if line["plan"].as_bool() == Some(true) || line["unchanged"].as_bool() == Some(true) {
        return Err(Said::new("登记答复了成功，却什么都没写", "the registration answered success, yet wrote nothing").with(outcome_text(&line["outcome"])));
    }
    let runner = line["runner"].as_str().filter(|runner| !runner.is_empty()).ok_or_else(|| lacks("runner", line))?;
    let written = line["entry_sha256"].as_str().ok_or_else(|| lacks("entry_sha256", line))?;
    if written != expected {
        return Err(Said::new("登记下的不是预演看过的那一份", "what was registered is not what the plan looked at")
            .with(format!("{runner}: expected {expected}, registered {written}")));
    }
    let backup = line["backup"].as_str().filter(|backup| !backup.is_empty()).ok_or_else(|| lacks("backup", line))?;
    Ok(Added { runner: runner.to_owned(), backup: backup.to_owned() })
}

/// Whether the configuration `document` registers `runner` attached to the application `alias`
/// (`external_runners` is an object keyed by identifier, its entry's `instance` the application:
/// Runtime `contracts/runtime-config.md`, "External runners", "One copy, one application").
pub fn registered(document: &Value, runner: &str, alias: &str) -> bool {
    document["external_runners"].get(runner).is_some_and(|entry| entry.is_object() && entry["instance"].as_str() == Some(alias))
}

/// An external program the install registered for an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    /// The application's alias.
    pub alias: String,
    /// The identifier it is registered by.
    pub runner: String,
    /// The program's own folder, as given.
    pub home: String,
    /// Its kind and its version as read, when they were.
    pub kind: String,
    pub version: Option<String>,
}

/// The declaration at the root of a host's attachment, its bytes as they are packed: what the
/// window's look at a folder is told the program by, before the host is placed anywhere.
pub fn host_declaration(zip: &Path) -> Result<Vec<u8>, Said> {
    Archive::open(zip)?.read_small(HOST_DECLARATION)
}

/// The two files the window's look at a folder reads, in `scratch`, a folder of its own under the
/// system's temporary folder, written once each and never replaced: an empty candidate
/// configuration, `candidate.json` (`{}`: no application and no runner, so that no Runtime and no
/// root's configuration is read), and, with a host, its declaration as packed in
/// `<scratch>\<game>-<12 hex of the zip's SHA-256>\external-runner.json`. A file there already is
/// taken when it holds the same bytes, and refused when it holds others. Nothing is deleted.
pub fn lay_inspect_scratch(scratch: &Path, host: Option<(&str, &str, &[u8])>) -> Result<(PathBuf, Option<PathBuf>), Said> {
    let candidate = scratch.join("candidate.json");
    write_once(&candidate, b"{}\n")?;
    let declaration = match host {
        None => None,
        Some((game, zip_sha256, bytes)) => {
            let short: String = zip_sha256.chars().take(12).collect::<String>().to_ascii_lowercase();
            let path = scratch.join(format!("{game}-{short}")).join(HOST_DECLARATION);
            write_once(&path, bytes)?;
            Some(path)
        }
    };
    Ok((candidate, declaration))
}

/// `bytes` written to `path` as a new file (its folders made), or the file there taken when it holds
/// those bytes.
fn write_once(path: &Path, bytes: &[u8]) -> Result<(), Said> {
    let failed = |zh: &str, en: &str, error: &dyn std::fmt::Display| Said::new(zh, en).with(format!("{}: {error}", path.display()));
    if let Ok(there) = fs::read(path) {
        if there == bytes {
            return Ok(());
        }
        return Err(failed("临时文件夹里已有一个内容不同的同名文件", "a file of that name with other contents is in the temporary folder already", &"kept"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| failed("建不了临时文件夹", "the temporary folder cannot be created", &error))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| failed("新建不了临时文件", "the temporary file cannot be created", &error))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| failed("写不进临时文件", "the temporary file cannot be written", &error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The answers are of the shapes Runtime b550c845 writes (`crates/lab-rescue/src/install/
    // runner_host.rs`, `runner_inspect.rs`, `runner_edit.rs`; its gates `gate_external_l2.rs` and
    // `gate_external_l3.rs`), with a neutral kind and paths of no one's machine.

    const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const CANDIDATE: &str = "X:\\Root\\actingd.config.json.part";

    /// A `help <row>` answer for the row `row` with the parameters `names` (as `devices`' tests).
    fn help(row: &str, names: &[&str]) -> Value {
        let params: Vec<Value> = names.iter().map(|name| json!({"name": name, "form": "option"})).collect();
        json!({"command": {"name": row, "params": params}, "outcome": {"code": "x", "category": "success"}})
    }

    fn done(operation: &str, more: Value) -> Value {
        let mut values = json!({"operation": operation, "path": CANDIDATE});
        for (name, value) in more.as_object().expect("an object") {
            values[name.as_str()] = value.clone();
        }
        json!({"schema_version": "actingcommand.outcome.v1", "code": DONE, "category": "success", "values": values})
    }

    fn refusal(code: &str, values: Value) -> Value {
        let mut all = json!({"operation": "install_external_runner_add", "install_refusal": code});
        for (name, value) in values.as_object().expect("an object") {
            all[name.as_str()] = value.clone();
        }
        json!({"code": "install_command_refused", "category": "error", "values": all})
    }

    fn placed() -> Value {
        json!({
            "kind": "engine_a", "label": "Neutral engine", "name": "Neutral host", "version": "0.2.1",
            "folder": "X:\\Root\\runner-hosts\\engine_a\\0.2.1",
            "declaration": "X:\\Root\\runner-hosts\\engine_a\\0.2.1\\external-runner.json",
            "program": "X:\\Root\\runner-hosts\\engine_a\\0.2.1\\runner.exe",
            "files": 9, "bytes": 1234, "unnamed": [], "beside": [], "newest": true,
            "zip": "X:\\Set\\engine_a-0.2.1.zip", "zip_sha256": DIGEST, "operation_id": "op-1",
            "next": {"undo": ["undo", "op-1"]},
            "outcome": done("install_external_runner_host_place", json!({"installation_changed": true}))
        })
    }

    fn inspected() -> Value {
        json!({
            "home": "X:\\Programs\\MAA", "in_use": null,
            "declarations": [{"path": "X:\\Root\\runner-hosts\\engine_a\\0.2.1\\external-runner.json", "source": "installed", "id": "engine_a", "state": "recognised"}],
            "searched": ["X:\\Root\\runner-hosts", "X:\\Programs\\runner-hosts"],
            "config": {"path": CANDIDATE, "sha256": OTHER, "in_effect": "not_applicable"},
            "kind": "engine_a", "label": "Neutral engine",
            "declaration": {"path": "X:\\Root\\runner-hosts\\engine_a\\0.2.1\\external-runner.json", "source": "installed"},
            "version": {"min": "5.0", "max": "5.9", "file": "MAA.exe", "version": "5.4.2", "read": true, "in_range": true},
            "adb_server": "It has no such switch.",
            "folders": [{"name": "host", "from": "declaration", "optional": false, "path": "X:\\Root\\runner-hosts\\engine_a\\0.2.1"}],
            "registration": {"runner": "engine_a", "entry_sha256": DIGEST, "instance": "neutral-a"},
            "add_refused": null,
            "outcome": done("install_external_runner_inspect", json!({"installation_changed": false}))
        })
    }

    fn planned() -> Value {
        json!({
            "action": "add", "runner": "engine_a", "entry_sha256": DIGEST,
            "program": "X:\\Root\\runner-hosts\\engine_a\\0.2.1\\runner.exe", "program_sha256_written": true,
            "args": ["--engine={home}"], "files": 4, "files_sha256_written": 4, "bytes": 1234, "file_list": "listed",
            "device_access": "lent", "max_ms": 900_000, "kind": "engine_a", "home": "X:\\Programs\\MAA",
            "instance": "neutral-a", "label": "Neutral engine", "declared_id": "engine_a",
            "matched": {"files": [{"item": "host:_internal/**/*", "count": 3}], "exclude": []},
            "also_takes_effect": null, "plan": true, "unchanged": false,
            "config": {"path": CANDIDATE, "sha256": OTHER, "in_effect": "not_applicable"},
            "outcome": done("install_external_runner_add", json!({"installation_changed": false, "external_runner": "engine_a"}))
        })
    }

    fn added() -> Value {
        let mut line = planned();
        let members = line.as_object_mut().expect("an answer");
        members.remove("plan");
        members.remove("unchanged");
        members.insert("backup".to_owned(), json!("X:\\Root\\actingd.config.json.part.prev-1"));
        members.insert("outcome".to_owned(), done("install_external_runner_add", json!({"installation_changed": true})));
        line
    }

    #[test]
    fn a_lab_places_and_registers_only_with_every_parameter_of_its_rows() {
        // The rows of Runtime b550c845 (`contracts/lab-operations.json:4497-4545, 4591-4610`).
        let rows = [
            help(HOST_PLACE_ROW, &["zip", "sums", "plan"]),
            help(INSPECT_ROW, &["home", "instance", "declaration", "dir", "kind", "config"]),
            help(ADD_ROW, &["instance", "home", "declaration", "dir", "kind", "id", "plan", "expect", "config"]),
        ];
        let names = |rows: &[Value]| -> Vec<Option<Vec<String>>> {
            rows.iter().zip(NEEDED).map(|(line, (row, _))| devices::param_names(line, row)).collect()
        };
        assert!(missing_params(&NEEDED, &names(&rows)).is_empty());
        // A Lab of before L3 has no `host place`: it answers the group for those words, and lacks
        // that row's every parameter; one of before L1 lacks `--instance` of the add.
        let older = [
            help("external-runner", &["config"]),
            help(INSPECT_ROW, &["home", "declaration", "config"]),
            help(ADD_ROW, &["declaration", "dir", "id", "plan", "expect", "config"]),
        ];
        assert_eq!(
            missing_params(&NEEDED, &names(&older)),
            [
                "external-runner host place zip", "external-runner host place sums", "external-runner inspect instance",
                "external-runner add instance", "external-runner add home",
            ]
        );
        assert_eq!(missing_params(&NEEDED, &[]).len(), 10);
        // The window asks inspect alone.
        assert!(missing_params(&WINDOW_NEEDS, &[devices::param_names(&rows[1], INSPECT_ROW)]).is_empty());
    }

    #[test]
    fn a_host_placed_names_its_kind_version_and_folder() {
        assert_eq!(
            judge_host_place(Some(0), Some(&placed())),
            Ok(HostPlaced {
                kind: "engine_a".to_owned(),
                version: "0.2.1".to_owned(),
                label: Some("Neutral engine".to_owned()),
                folder: "X:\\Root\\runner-hosts\\engine_a\\0.2.1".to_owned(),
                newest: true,
            })
        );
        // A plan, a placement without its folder, no line, an exit that does not go with it.
        let mut plan_only = placed();
        plan_only["plan"] = json!(true);
        assert!(judge_host_place(Some(0), Some(&plan_only)).is_err());
        let mut lacking = placed();
        lacking.as_object_mut().expect("an answer").remove("folder");
        assert!(judge_host_place(Some(0), Some(&lacking)).unwrap_err().en.contains("folder"));
        assert!(judge_host_place(Some(0), None).is_err());
        assert!(judge_host_place(Some(1), Some(&placed())).is_err());
        // An attachment refused: by its problem, with the path in it.
        let invalid = json!({"outcome": refusal("runner_host_attachment_invalid", json!({"runner_host_problem": "sums_mismatch", "path": "X:\\Set\\engine_a-0.2.1.zip"}))});
        let said = judge_host_place(Some(1), Some(&invalid)).unwrap_err();
        assert!(said.en.starts_with("the external program host's attachment is not right") && said.en.contains("sums_mismatch"), "{said}");
        // A root the Lab cannot locate (no configuration in place yet).
        let unlocated = json!({"outcome": {"code": "install_state_root_unresolved", "category": "error", "values": {"config_path": "X:\\Root\\actingd.config.json"}}});
        let said = judge_host_place(Some(1), Some(&unlocated)).unwrap_err();
        assert!(said.en.contains("configuration is not in place yet"), "{said}");
    }

    #[test]
    fn a_folder_inspected_names_its_kind_version_and_whose_copy_it_is() {
        let read = read_inspect(Some(0), Some(&inspected())).expect("a look");
        assert_eq!(read.kind, "engine_a");
        assert_eq!(
            read.version,
            Some(VersionSeen { version: Some("5.4.2".to_owned()), in_range: Some(true), min: Some("5.0".to_owned()), max: Some("5.9".to_owned()) })
        );
        assert_eq!(read.in_use, None);
        assert_eq!(read.entry_sha256.as_deref(), Some(DIGEST));
        assert_eq!(read.add_refused, None);
        assert_eq!(read.adb_server.as_deref(), Some("It has no such switch."));
        // A version not read, a declaration without versions, a copy another application has, an add that would be refused.
        let mut other = inspected();
        other["version"] = json!({"min": null, "max": "5.9", "file": "MAA.exe", "version": null, "read": false, "in_range": null});
        other["in_use"] = json!({"path": "X:\\Programs\\MAA", "external_runner": "engine_a", "alias": "neutral-b"});
        other["add_refused"] = refusal("runner_kind_in_use", json!({"alias": "neutral-a", "external_runner": "engine_a"}));
        let read = read_inspect(Some(0), Some(&other)).expect("a look");
        assert_eq!(read.version.as_ref().map(|seen| seen.version.clone()), Some(None));
        assert_eq!(read.in_use, Some(InUse { path: "X:\\Programs\\MAA".to_owned(), runner: "engine_a".to_owned(), alias: Some("neutral-b".to_owned()) }));
        assert!(read.add_refused.expect("refused").en.starts_with("the application has an external program of that kind already"));
        let mut none = inspected();
        none["version"] = Value::Null;
        assert_eq!(read_inspect(Some(0), Some(&none)).expect("a look").version, None);
        // Not recognised: said so, whose copy beside it; a look without its kind; no line.
        let mut unknown = json!({"in_use": {"path": "X:\\Programs\\MAA", "external_runner": "engine_a", "alias": null}});
        unknown["outcome"] = refusal("runner_not_recognised", json!({"path": "X:\\Programs\\MAA", "count": 1}));
        let said = read_inspect(Some(1), Some(&unknown)).unwrap_err();
        assert!(said.en.starts_with("the program in this folder is not recognised") && said.en.contains("count"), "{said}");
        assert!(said.en.contains("registered already (attached to no application)"), "{said}");
        let mut kindless = inspected();
        kindless.as_object_mut().expect("an answer").remove("kind");
        assert!(read_inspect(Some(0), Some(&kindless)).unwrap_err().en.contains("kind"));
        assert!(read_inspect(None, None).is_err());
    }

    #[test]
    fn a_copy_another_application_has_is_refused_in_the_runtimes_words() {
        let line = json!({"outcome": refusal("runner_home_in_use", json!({"path": "X:\\Programs\\MAA", "external_runner": "engine_a", "alias": "neutral-b", "json_pointer": "/home"}))});
        let said = read_plan(Some(1), Some(&line)).unwrap_err();
        assert!(said.en.starts_with("this copy of MAA is the application \"neutral-b\"'s already"), "{said}");
        assert!(said.en.contains("Put another copy of MAA in another folder and name that one"), "{said}");
        assert!(said.zh.contains("另放一份 MAA 到别的文件夹") && said.en.contains("/home"), "{said}");
        assert!(copy_in_use(None).en.contains("attached to no application"));
    }

    #[test]
    fn the_words_against_the_candidate_are_the_rows_with_the_application_and_the_folder() {
        let attach = Attach { instance: "neutral-a".to_owned(), home: PathBuf::from(r"X:\Programs\MAA") };
        let spelled: Vec<String> = attach_words(&attach, &Step::Plan, Some(Path::new(CANDIDATE)))
            .expect("the words")
            .into_iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            spelled,
            ["external-runner", "add", "--instance", "neutral-a", "--home", r"X:\Programs\MAA", "--config", CANDIDATE, "--plan"]
        );
    }

    #[test]
    fn a_plan_names_the_runner_its_digest_and_what_leads_out_of_a_folder() {
        let read = read_plan(Some(0), Some(&planned())).expect("a plan");
        assert_eq!(
            read,
            Planned { runner: "engine_a".to_owned(), entry_sha256: DIGEST.to_owned(), label: Some("Neutral engine".to_owned()), files: 4, outside: Vec::new() }
        );
        let mut linked = planned();
        linked["outside"] = json!([{"item": "/files/2", "place": "host:linked/extra.bin", "path": "X:\\Elsewhere\\extra.bin"}]);
        assert_eq!(read_plan(Some(0), Some(&linked)).expect("a plan").outside, [r"/files/2 host:linked/extra.bin → X:\Elsewhere\extra.bin"]);
        // A plan that would change nothing, one without its digest, a change's answer: none is a plan.
        let mut unchanged = planned();
        unchanged["unchanged"] = json!(true);
        assert!(read_plan(Some(0), Some(&unchanged)).is_err());
        let mut lacking = planned();
        lacking.as_object_mut().expect("an answer").remove("entry_sha256");
        assert!(read_plan(Some(0), Some(&lacking)).unwrap_err().en.contains("entry_sha256"));
        assert!(read_plan(Some(0), Some(&added())).is_err());
        assert!(read_plan(Some(0), None).is_err());
        assert!(read_plan(Some(1), Some(&planned())).is_err());
    }

    #[test]
    fn a_refusal_is_said_by_its_code_with_the_values_that_say_where() {
        let line = |name: &str, values: Value| json!({"outcome": refusal(name, values)});
        let unrelated = read_plan(Some(1), Some(&line("runner_home_unrelated", json!({"path": "X:\\Programs\\Other", "external_runner": "engine_a"})))).unwrap_err();
        assert!(unrelated.en.starts_with("the program is not in this folder") && unrelated.en.contains("Other"), "{unrelated}");
        let application = judge_add(Some(1), Some(&line("instance_invalid", json!({"alias": "neutral-z"}))), DIGEST).unwrap_err();
        assert!(application.zh.starts_with("设置里没有这个应用") && application.en.contains("neutral-z"), "{application}");
        let changed = judge_add(Some(1), Some(&line("runner_entry_changed", json!({"expected_sha256": DIGEST, "actual_sha256": OTHER}))), DIGEST).unwrap_err();
        assert!(changed.en.contains("changed between") && changed.en.contains(OTHER), "{changed}");
        let edge = read_plan(Some(1), Some(&line("interface_edge", json!({"count": 1})))).unwrap_err();
        assert!(edge.en.contains("actingd-config is too old"), "{edge}");
        // A line the Lab could not use, and a code a later Lab adds: said as they are.
        let usage = json!({"outcome": {"code": "actingctl_usage_invalid", "category": "error", "values": {"argument": "--home", "argument_problem": "required"}}});
        assert!(read_plan(Some(1), Some(&usage)).unwrap_err().en.contains("--home"));
        let later = read_plan(Some(1), Some(&line("a_later_refusal", json!({})))).unwrap_err();
        assert!(later.en.starts_with("the Lab refused this step") && later.en.contains("a_later_refusal"), "{later}");
    }

    #[test]
    fn a_registration_counts_only_as_the_entry_the_plan_looked_at_with_its_backup() {
        assert_eq!(
            judge_add(Some(0), Some(&added()), DIGEST),
            Ok(Added { runner: "engine_a".to_owned(), backup: r"X:\Root\actingd.config.json.part.prev-1".to_owned() })
        );
        // Another entry than the plan's, no backup, a plan's answer, no line, an exit that does not go with it.
        assert!(judge_add(Some(0), Some(&added()), OTHER).unwrap_err().en.contains("not what the plan looked at"));
        let mut unkept = added();
        unkept.as_object_mut().expect("an answer").remove("backup");
        assert!(judge_add(Some(0), Some(&unkept), DIGEST).unwrap_err().en.contains("backup"));
        assert!(judge_add(Some(0), Some(&planned()), DIGEST).is_err());
        assert!(judge_add(Some(0), None, DIGEST).is_err());
        assert!(judge_add(Some(2), Some(&added()), DIGEST).is_err());
    }

    #[test]
    fn a_candidate_registers_a_runner_attached_to_its_application() {
        let document = json!({"external_runners": {"engine_a": {"program": "X:\\Root\\runner-hosts\\engine_a\\0.2.1\\runner.exe", "instance": "neutral-a", "home": "X:\\Programs\\MAA"}}});
        assert!(registered(&document, "engine_a", "neutral-a"));
        assert!(!registered(&document, "engine_a", "neutral-b"));
        assert!(!registered(&document, "engine_b", "neutral-a"));
        assert!(!registered(&json!({}), "engine_a", "neutral-a"));
        assert!(!registered(&json!({"external_runners": {"engine_a": true}}), "engine_a", "neutral-a"));
    }
}
