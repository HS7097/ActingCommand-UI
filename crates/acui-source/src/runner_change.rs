// SPDX-License-Identifier: GPL-3.0-only
//! The Settings page's changes of one external runner (External runners E3): add one from its
//! declaration and the folders it is in, update one (its files hashed again, or from its declaration
//! again with new folders), remove one, each through the root's own Lab as `Lab-救急`, off the
//! window's thread, as the list reads (`crate::external_runners`). Runtime a7568f43 (since 0.12.191)
//! for every Runtime line of this module: `contracts/install-cli.md:2588-2688`, "Changing one external
//! runner"; `contracts/external-runner-declaration.md`; `contracts/lab-operations.json:4411-4475`;
//! the gate `crates/lab-rescue/src/install/gate_external_e3.rs`, whose answers the tests here copy.
//!
//! - **The declaration** ([`read_declaration`]): the console reads only which folders it names, so
//!   that a person picks one for each (`--dir <name>=<path>`): a place is `<folder>:<relative path>`,
//!   in `program`, `files`, `exclude` and `describe.file`, and an argument names a folder in
//!   `{dir:<name>}`, `{dir:<name>:…}` and `{file:<name>:…}`; with one folder alone the name may be
//!   left out (`external-runner-declaration.md:50-58, 98-110`). Whether the declaration is right is
//!   the Lab's to say, with its code and the member at fault.
//! - **Two steps, one press each** ([`Step`]): `--plan` writes nothing, runs no program and asks the
//!   Runtime no change, and answers what the entry would be with its digest `entry_sha256`; the
//!   change itself carries that digest back as `--expect` (an add, and an update that changes the
//!   entry; a removal takes none), so that what is registered is what was looked at; a digest that
//!   is not the entry composed now is `runner_entry_changed` (`install-cli.md:2604-2625`).
//! - **What it never does**: restart a Runtime. What only a restart takes stops the row with nothing
//!   swapped and `next` naming `config replace` of the candidate, for a person to run
//!   ([`ChangeAnswer::NeedsRestart`]; `install-cli.md:2639-2644`); nothing here runs it, nor `undo`,
//!   nor `op resume`.
//! - **The answers** ([`read_change`]): the plan; the finished change (`backup`, `runtime_running`,
//!   `applied`, `also_takes_effect`, its steps); a runner in use, the runs' instances named
//!   (`config_refused_by_target` caused by `external_runner_in_use`, `install-cli.md:2645-2649`);
//!   checks after the apply that did not pass; an operation stopped half-way; every other refusal by
//!   its code with the values that say where (`install-cli.md:3737-3747`;
//!   `external-runner-declaration.md:120-131`).
//! - **The run** ([`run_change`]): only while the Runtime the state root names is the root's
//!   (`crate::tool_may_connect`) and no installer operation is under way (`install_guard`), the root's
//!   Lab found as the list finds it. A plan is ended at its bound: it writes nothing. A change is
//!   never ended: past its bound it is left running and said so.
//!
//! **External runners L1** (Runtime 36e96c4a, since 0.12.194; the owner's direction of 2026-12-27:
//! one copy of a program, one folder, serves one application, and a second application takes a copy
//! in another folder). Runtime lines: `contracts/install-cli.md:2657-2705`, "Attached to an
//! application"; `contracts/lab-operations.json:4470-4539`, the three rows' `instance` and `home`
//! (4473-4474, 4520-4521) and their answers (4484, 4504, 4529).
//!
//! - **The gate** ([`attach_offered`]): the rows take `--instance` and `--home` from a Runtime whose
//!   manifest declares `actingd-config` [`ATTACH_REVISION`]; one below it refuses them
//!   (`interface_edge`, `install-cli.md:2697-2700`), so nothing of them is asked of it.
//! - **The words**: `add` needs both ([`Attach`]); `update <runner>` gives the runner to another
//!   application with `--instance` and follows its program to another folder with `--home`, what is
//!   not given staying; an entry attached to none (one registered before 0.12.194) is attached by both
//!   at once, one alone refused, the other `required` (`install-cli.md:2683-2694`), so
//!   [`Change::attach`] names the folder whenever the entry has none or another; `remove <runner>`
//!   takes the entry and its application together (`install-cli.md:2695-2696`).
//! - **The refusals** ([`Refusal::place`]): `runner_home_in_use` (`path`, `external_runner`, `alias`
//!   left out for a copy attached to none, `json_pointer` `/home` for the folder given itself, else
//!   the `/program`, `/files/<n>` or `/args/<n>` that still names the other copy, each list counted
//!   from 0), `runner_kind_in_use` (`alias`, `external_runner`), `runner_home_unrelated` (`path`,
//!   `external_runner`, `json_pointer` when an argument names another folder), `runner_file_changed`
//!   (`path`, `external_runner`, `expected_sha256`, `actual_sha256`), `runner_home_left_named`
//!   (`path`, `external_runner`, `json_pointer`), and `instance_invalid` (`alias`)
//!   (`install-cli.md:3880-3886`; lab-rescue `install/runner_edit.rs:711-836`).
//! - **Tasks still paused** (External runners E4, since 0.12.192): a finished change names each task
//!   its own rule keeps paused over a runner, `paused_tasks` `[{instance_alias, task_id,
//!   external_runner}]`, only when there are any, which a person lifts with `task lift`
//!   (`install-cli.md:2756-2763`; [`Changed::paused_tasks`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_host::child::{outcome_text, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use serde_json::Value;

use crate::add_instance::{look_for_lab, not_whole};
use crate::external_runners::{described_of, ConfigSeen, DeviceAccess, Described, InEffect};
use crate::install_guard::{self, InstallState};

pub use acui_host::{Lang, Said};

/// The three rows (`lab-operations.json:4412, 4435, 4455`).
pub const ADD_ROW: &str = "external-runner add";
pub const UPDATE_ROW: &str = "external-runner update";
pub const REMOVE_ROW: &str = "external-runner remove";

/// The name given the one folder of a declaration whose places name none: with one folder alone the
/// name may be left out, and the Lab takes that folder whatever it is named
/// (`external-runner-declaration.md:52-53`).
pub const ONLY_FOLDER: &str = "folder";
/// The most bytes of a declaration the console reads: a declaration is a small JSON file.
const DECLARATION_BYTES: u64 = 1024 * 1024;
/// The bound at which a plan is ended: it reads the declaration's folders and hashes every file, and
/// writes nothing.
pub const PLAN_TIMEOUT: Duration = Duration::from_secs(300);
/// How long the console waits for a change, which is never ended: check-config, the dry run, the
/// swap and the apply, each with its bound.
pub const CHANGE_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// How far apart `install_guard::clear_to_run`'s two looks are, as the list's.
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

/// An answer's top codes.
const DONE: &str = "install_command_done";
const INTERRUPTED: &str = "install_operation_interrupted";
/// The problem of the Runtime's refusal of a change whose runner a registered run uses
/// (`install-cli.md:2645-2649`).
pub const IN_USE: &str = "external_runner_in_use";

/// External runners L1: the first `actingd-config` revision whose Runtime reads a runner's `kind`,
/// `home` and `instance`, and whose Lab's rows take `--instance` and `--home` (0.12.194,
/// `install-cli.md:2697-2700`).
pub const ATTACH_REVISION: u64 = 71;

/// Whether a Runtime whose manifest declares `declared` at most (`None` when it does not read)
/// attaches each runner to one application: [`ATTACH_REVISION`] or later.
pub fn attach_offered(declared: Option<u64>) -> bool {
    declared.is_some_and(|revision| revision >= ATTACH_REVISION)
}

/// Which folders a declaration names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Its identifier and its one-line name, as it writes them, when it does.
    pub id: Option<String>,
    pub label: Option<String>,
    /// The folders its places and its arguments name, in the order they first appear;
    /// [`ONLY_FOLDER`] alone when it writes its places without a folder's name.
    pub folders: Vec<String>,
}

/// Whether `name` has an identifier's form: 1 to 32 bytes of `a-z`, `0-9` and `_`, as a folder's
/// name and a runner's identifier take (`external-runner-declaration.md:38, 52`).
pub fn identifier(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The folders the text of a declaration names: see the module's description. A text that is no
/// JSON object is refused, why; members of another shape are passed over, for the Lab to refuse.
pub fn declaration_of(text: &str) -> Result<Declaration, String> {
    let document: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
    let members = document.as_object().ok_or_else(|| "not a JSON object".to_owned())?;
    let mut folders: Vec<String> = Vec::new();
    let mut unnamed = false;
    let mut name = |found: Option<&str>| match found {
        Some(found) if identifier(found) => {
            if !folders.iter().any(|known| known == found) {
                folders.push(found.to_owned());
            }
        }
        Some(_) => {}
        None => unnamed = true,
    };
    let mut places: Vec<&str> = Vec::new();
    places.extend(members.get("program").and_then(Value::as_str));
    for list in ["files", "exclude"] {
        places.extend(members.get(list).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str));
    }
    places.extend(members.get("describe").and_then(|describe| describe.get("file")).and_then(Value::as_str));
    for place in places {
        name(place.split_once(':').map(|(folder, _)| folder));
    }
    for argument in members.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        let mut rest = argument;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else {
                break;
            };
            let body = &after[..close];
            if let Some(named) = body.strip_prefix("dir:") {
                name(Some(named.split_once(':').map_or(named, |(folder, _)| folder)));
            } else if let Some(named) = body.strip_prefix("file:") {
                name(named.split_once(':').map(|(folder, _)| folder));
            }
            rest = &after[close + 1..];
        }
    }
    if folders.is_empty() && unnamed {
        folders.push(ONLY_FOLDER.to_owned());
    }
    let text_of = |member: &str| members.get(member).and_then(Value::as_str).map(str::to_owned);
    Ok(Declaration { id: text_of("id"), label: text_of("label"), folders })
}

/// The declaration at `path`, read whole (at most [`DECLARATION_BYTES`]), a byte-order mark taken
/// off: which folders it names; why not, when it does not read.
pub fn read_declaration(path: &Path) -> Result<Declaration, Said> {
    let unread = |why: String| Said::new("读不出这份声明", "this declaration cannot be read").with(format!("{}: {why}", path.display()));
    let size = std::fs::metadata(path).map_err(|error| unread(error.to_string()))?.len();
    if size > DECLARATION_BYTES {
        return Err(unread(format!("{size} bytes, more than {DECLARATION_BYTES}")));
    }
    let bytes = std::fs::read(path).map_err(|error| unread(error.to_string()))?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|error| unread(format!("not UTF-8: {error}")))?;
    declaration_of(text).map_err(unread)
}

/// External runners L1: the application an added runner is attached to, by its alias, and the
/// program's own folder, the copy that application gets (`--instance`, `--home`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attach {
    pub instance: String,
    pub home: PathBuf,
}

/// One change of a runner, as the console asks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `external-runner add [--instance <alias> --home <folder>] --declaration <file> --dir
    /// <name>=<path>… [--id <id>]`: `id` the identifier to register it by in place of the
    /// declaration's own (`install-cli.md:2591-2596`; `lab-operations.json:4417`), whose form the Lab
    /// judges (`--id`, `not_recognised`, `runner_edit.rs:135-142`); `attach` the application and the
    /// folder, which a Lab of [`ATTACH_REVISION`] needs and one before it refuses.
    Add { declaration: PathBuf, folders: Vec<(String, PathBuf)>, id: Option<String>, attach: Option<Attach> },
    /// `external-runner update <runner> [--instance <alias>] [--home <folder>]`: with its declaration
    /// and folders again; L1: given to another application (`instance`), its program followed to
    /// another folder (`home`), what is not given staying.
    Update {
        runner: String,
        declaration: Option<(PathBuf, Vec<(String, PathBuf)>)>,
        instance: Option<String>,
        home: Option<PathBuf>,
    },
    /// `external-runner remove <runner>`: L1, the entry and the application it is attached to go
    /// together.
    Remove { runner: String },
    /// External runners L2 (Runtime 75bcaa34, since 0.12.196): `external-runner add --instance
    /// <alias> --home <folder>`, the program's own folder alone. The declaration that knows the
    /// program is the Lab's to find, the newest placed in the root first, as `external-runner
    /// inspect` of the same words found it (`contracts/install-cli.md:2956-2963`;
    /// `contracts/lab-operations.json:4511`); nothing else is given, so the entry's digest is the
    /// one that inspect answered (`crate::runner_inspect`).
    AddFromHome { attach: Attach },
}

impl Change {
    /// L1: the runner `runner`, attached to none, given to the application `alias`, its program in
    /// the folder `folder` (spaces before and after taken off; empty: the one the entry has,
    /// `registered`). The folder is named whenever the entry has none or another, since an entry
    /// attached to none takes both at once (`install-cli.md:2691-2694`); `None` when neither names
    /// one.
    pub fn attach(runner: &str, alias: &str, registered: Option<&str>, folder: &str) -> Option<Self> {
        let folder = folder.trim();
        let home = match (registered, folder) {
            (None, "") => return None,
            (Some(_), "") => None,
            (Some(registered), folder) if registered == folder => None,
            (_, folder) => Some(PathBuf::from(folder)),
        };
        Some(Self::Update { runner: runner.to_owned(), declaration: None, instance: Some(alias.to_owned()), home })
    }

    /// L1: the program of `runner` followed to the folder `folder` (spaces before and after taken
    /// off), its application and files as registered; `None` for no folder.
    pub fn moved(runner: &str, folder: &str) -> Option<Self> {
        let folder = folder.trim();
        (!folder.is_empty()).then(|| Self::Update {
            runner: runner.to_owned(),
            declaration: None,
            instance: None,
            home: Some(PathBuf::from(folder)),
        })
    }
}

/// Which of the two steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// `--plan`.
    Plan,
    /// The change, `--expect` the plan's `entry_sha256` (none for a removal).
    Confirm { expect: Option<String> },
}

/// Refuses a word that cannot be one of the Lab's line: empty, or begun with `-`.
pub(crate) fn word_ok(name: &str, value: &str) -> Result<(), Said> {
    if value.is_empty() || value.starts_with('-') {
        return Err(Said::new(
            format!("{name} 的值「{value}」不能作为 Lab 命令里的一个词（空的，或以 - 开头）"),
            format!("the value \"{value}\" of {name} cannot be a word of the Lab's command line (empty, or beginning with -)"),
        ));
    }
    Ok(())
}

/// `--declaration <file>` and a `--dir <name>=<path>` for each folder, each path as given.
fn declared(words: &mut Vec<OsString>, declaration: &Path, folders: &[(String, PathBuf)]) -> Result<(), Said> {
    word_ok("--declaration", &declaration.to_string_lossy())?;
    words.push("--declaration".into());
    words.push(declaration.as_os_str().to_owned());
    for (name, path) in folders {
        if path.as_os_str().is_empty() {
            return Err(Said::new(format!("文件夹「{name}」还没选"), format!("no folder is chosen for \"{name}\"")));
        }
        word_ok("--dir", name)?;
        let mut given = OsString::from(format!("{name}="));
        given.push(path.as_os_str());
        words.push("--dir".into());
        words.push(given);
    }
    Ok(())
}

/// L1: `--instance <alias>` and `--home <folder>`, each when given, the folder as given.
fn placed(words: &mut Vec<OsString>, instance: Option<&str>, home: Option<&Path>) -> Result<(), Said> {
    if let Some(instance) = instance {
        word_ok("--instance", instance)?;
        words.push("--instance".into());
        words.push(instance.into());
    }
    if let Some(home) = home {
        word_ok("--home", &home.to_string_lossy())?;
        words.push("--home".into());
        words.push(home.as_os_str().to_owned());
    }
    Ok(())
}

/// The Lab's words after `--json` for `change` at `step` (`lab-operations.json:4411-4540`): the row,
/// its runner, L1's `--instance` and `--home` when given, the declaration and its folders, an add's
/// `--id` when it has one, then `--plan`, or `--expect <digest>` for an add or an update. A value
/// that cannot be a word, a folder not chosen, and a change without the digest its plan answered are
/// refused: nothing runs.
pub fn change_words(change: &Change, step: &Step) -> Result<Vec<OsString>, Said> {
    let mut words: Vec<OsString> = Vec::new();
    let row = match change {
        Change::Add { .. } | Change::AddFromHome { .. } => ADD_ROW,
        Change::Update { .. } => UPDATE_ROW,
        Change::Remove { .. } => REMOVE_ROW,
    };
    words.extend(row.split(' ').map(OsString::from));
    match change {
        Change::Add { declaration, folders, id, attach } => {
            if let Some(Attach { instance, home }) = attach {
                placed(&mut words, Some(instance.as_str()), Some(home.as_path()))?;
            }
            declared(&mut words, declaration, folders)?;
            if let Some(id) = id {
                word_ok("--id", id)?;
                words.push("--id".into());
                words.push(id.into());
            }
        }
        Change::Update { runner, declaration, instance, home } => {
            word_ok("<runner>", runner)?;
            words.push(runner.into());
            placed(&mut words, instance.as_deref(), home.as_deref())?;
            if let Some((declaration, folders)) = declaration {
                declared(&mut words, declaration, folders)?;
            }
        }
        Change::Remove { runner } => {
            word_ok("<runner>", runner)?;
            words.push(runner.into());
        }
        Change::AddFromHome { attach: Attach { instance, home } } => {
            placed(&mut words, Some(instance.as_str()), Some(home.as_path()))?;
        }
    }
    match (step, change) {
        (Step::Plan, _) => words.push("--plan".into()),
        (Step::Confirm { .. }, Change::Remove { .. }) => {}
        (Step::Confirm { expect: Some(expect) }, _) => {
            word_ok("--expect", expect)?;
            words.push("--expect".into());
            words.push(expect.into());
        }
        (Step::Confirm { expect: None }, _) => {
            return Err(Said::new(
                "没有看过要写什么，不能写：先「看一下要写什么」",
                "what it would write was not looked at, so nothing is written: see what it would write first",
            ))
        }
    }
    Ok(words)
}

/// How many files an item of the declaration matches, or takes out (`matched`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    pub item: String,
    pub count: u64,
}

/// What a link led out of its folder (`outside`): the declaration's item, its place, where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outside {
    pub item: String,
    pub place: String,
    pub path: String,
}

/// What `**` passed over (`passed_over`): its place, and why (`link`, `name_not_utf8`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    pub place: String,
    pub why: String,
}

/// Another runner whose change takes effect with this one (`also_takes_effect`): `change` `add`,
/// `remove` or `update` as the running Runtime sees it; an undo never takes it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsoTakesEffect {
    pub runner: String,
    pub change: String,
}

/// What else takes effect with the change (`install-cli.md:2611-2619`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Also {
    /// The answer has no such member (a change that leaves the entry as it is).
    NotAsked,
    /// `null`: no Runtime answered, so whether any does is not known; the next start reads the
    /// whole file.
    NotRead,
    /// These, none at all included.
    Rows(Vec<AlsoTakesEffect>),
}

/// The files an update changes (`changes`), by path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    pub changed: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

/// The folder a removal leaves (`work_dir`), and whether it is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkDir {
    pub path: String,
    pub exists: bool,
}

/// The installed packages with an external step of the runner (`named_by`), each `(game,
/// package_id)`, and what could not be read: a hint that refuses nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedBy {
    pub packages: Vec<(String, String)>,
    pub unread: Vec<String>,
}

/// The entry as the change leaves it (none for a removal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub program: String,
    pub program_sha256_written: bool,
    /// Its arguments, the placeholders filled in.
    pub args: Vec<String>,
    pub files: u64,
    pub files_sha256_written: u64,
    /// The bytes of its files and its program; `None` where the Lab gives `null` or none, as
    /// External runners' Lab of 0.12.194 does of a change made without a declaration (Runtime
    /// PR 2406, whose update without one no longer reads the files).
    pub bytes: Option<u64>,
    /// `listed` by the declaration, or `kept` as the configuration had it.
    pub file_list: String,
    pub device_access: DeviceAccess,
    pub max_ms: u64,
}

/// What both the plan and the finished change say of it (`runner_edit.rs:305-393`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeShown {
    /// `add`, `update` or `remove`.
    pub action: String,
    pub runner: String,
    /// The entry's digest as the change leaves it; `None` for a removal.
    pub entry_sha256: Option<String>,
    pub entry: Option<Entry>,
    pub label: Option<String>,
    pub describe: Option<Described>,
    /// From a declaration: its own identifier, what each item matched, what an `exclude` took
    /// nothing out of, what `**` passed over, and what a link led out of its folder.
    pub declared_id: Option<String>,
    pub matched_files: Vec<Matched>,
    pub matched_exclude: Vec<Matched>,
    pub exclude_unmatched: Vec<String>,
    pub passed_over: Vec<PassedOver>,
    pub outside: Vec<Outside>,
    /// An update's changes of the files.
    pub changes: Option<Changes>,
    /// A removal's folder left, and the packages that name the runner.
    pub work_dir: Option<WorkDir>,
    pub named_by: Option<NamedBy>,
    pub also_takes_effect: Also,
    /// What of the Runtime could not be read, each outcome on one line.
    pub warnings: Vec<String>,
    /// L1: the entry's kind, its program's folder and its application as the change leaves them (a
    /// removal's as they were); `None` where the Lab writes none or `null`.
    pub kind: Option<String>,
    pub home: Option<String>,
    pub instance: Option<String>,
}

/// A task its own rule keeps paused over a runner, as a finished change names it (`paused_tasks`):
/// the application's alias, the task, and the runner it waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PausedTask {
    pub instance_alias: String,
    pub task_id: String,
    pub external_runner: String,
}

/// `--plan`'s answer, or a change that leaves the entry as it is: whether it would (`unchanged`),
/// and the file read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub shown: ChangeShown,
    pub unchanged: bool,
    pub config: ConfigSeen,
}

/// The finished change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub shown: ChangeShown,
    pub operation_id: Option<String>,
    /// Where the file from before is kept.
    pub backup: Option<String>,
    /// Whether a Runtime ran and whether it took the change (`false` with one running: the file
    /// alone was swapped, the Runtime had the change already).
    pub runtime_running: bool,
    /// `None` where the Lab answers `null`: whether the Runtime used the change at the time is not
    /// known (an undo asked again, Runtime main ahead of 0.12.195).
    pub applied: Option<bool>,
    /// The names of its steps: `check_config`, `dry_run`, `apply`, or `check_config`, `swap`.
    pub steps: Vec<String>,
    /// The tasks their own rule keeps paused over a runner, which the Runtime did not release; none
    /// when the answer names none, as a Runtime before `runtime-client` 40 never does; `None` where
    /// the Lab answers `null`, which tasks are still paused not known.
    pub paused_tasks: Option<Vec<PausedTask>>,
}

/// A refusal, by its code and the values that say where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Its `install_refusal`, else its top code.
    pub code: String,
    pub path: Option<String>,
    pub json_pointer: Option<String>,
    pub count: Option<u64>,
    pub limit_count: Option<u64>,
    pub runner: Option<String>,
    pub expected_sha256: Option<String>,
    pub actual_sha256: Option<String>,
    /// For a line the Lab could not use: the word at fault and what is wrong with it.
    pub argument: Option<String>,
    pub argument_problem: Option<String>,
    /// The Runtime's `config_value_problem` of a refusal of the configuration, its own or a link's
    /// at any depth: since 0.12.194 (External runners R1, Runtime 36e96c4a runtime-config
    /// `codes.rs:175-181`, `external_runners.rs:1095-1128`) `runner_home_shared`, two runners that
    /// are one copy of a program, and `runner_kind_repeated`, two of one kind on one application.
    pub problem: Option<String>,
    /// L1: the application a refusal names: the one the copy in use or the kind is attached to, or
    /// one the configuration does not have.
    pub alias: Option<String>,
    /// Its outcome on one line, every value and link, and its `message`.
    pub outcome: String,
    pub message: Option<String>,
}

/// L1: what of an entry a refusal's `json_pointer` names (`RunnerPart::json_pointer`, runtime-config
/// `external_runners.rs:938-961` at 36e96c4a): its folder, its program, the n-th of its `files` or
/// of its `args`, each counted from 0 as the pointer counts them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryPart {
    Home,
    Program,
    File(u64),
    Arg(u64),
    /// A pointer of another form, as written.
    Other(String),
}

impl EntryPart {
    pub fn of(pointer: &str) -> Self {
        let counted = |rest: &str| rest.parse::<u64>().ok().filter(|_| rest.bytes().all(|byte| byte.is_ascii_digit()));
        match pointer {
            "/home" => Self::Home,
            "/program" => Self::Program,
            _ => match (pointer.strip_prefix("/files/").and_then(counted), pointer.strip_prefix("/args/").and_then(counted)) {
                (Some(n), _) => Self::File(n),
                (_, Some(n)) => Self::Arg(n),
                _ => Self::Other(pointer.to_owned()),
            },
        }
    }
}

/// L1: a refusal of where a runner belongs or of the copy it is, by its members: which sentence says
/// it and what fills it. Values the Lab left out are `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceRefusal {
    /// `runner_home_in_use` at `/home`: the folder given is the copy `runner` has, attached to
    /// `alias` (`None`: to none); another application takes a copy in another folder.
    CopyTaken { alias: Option<String>, runner: Option<String>, path: Option<String> },
    /// `runner_home_in_use` elsewhere: the folder given is another, and `part` of the entry still
    /// names the copy `runner` has, attached to `alias`.
    CopyNamed { part: EntryPart, alias: Option<String>, runner: Option<String>, path: Option<String> },
    /// `runner_kind_in_use`: the application `alias` has `runner` of that kind already.
    KindTaken { alias: Option<String>, runner: Option<String> },
    /// `runner_home_unrelated`: the folder `path` is not the one the program of `runner` uses: it
    /// does not lie there and no argument names it (`part` `None`), or it lies there and `part`, an
    /// argument, names another folder and none this one.
    Unrelated { part: Option<EntryPart>, runner: Option<String>, path: Option<String> },
    /// `runner_file_changed`: the file at `path` of the new folder is not the one registered: the
    /// first 12 characters of each digest ([`digest_head`]).
    FileChanged { runner: Option<String>, path: Option<String>, expected: Option<String>, actual: Option<String> },
    /// `runner_home_left_named`: after the move `part` still names the folder it had, `path`.
    LeftNamed { part: Option<EntryPart>, runner: Option<String>, path: Option<String> },
    /// `instance_invalid`: the configuration has no application `alias`.
    NoApplication { alias: Option<String> },
}

/// The first 12 characters of a digest's hex, its `sha256:` taken off.
pub fn digest_head(digest: &str) -> String {
    digest.strip_prefix("sha256:").unwrap_or(digest).chars().take(12).collect()
}

impl Refusal {
    /// L1: the refusal as [`PlaceRefusal`], `json_pointer` deciding the sentence; `None` for any
    /// other code.
    pub fn place(&self) -> Option<PlaceRefusal> {
        let part = self.json_pointer.as_deref().map(EntryPart::of);
        let (alias, runner, path) = (self.alias.clone(), self.runner.clone(), self.path.clone());
        Some(match self.code.as_str() {
            "runner_home_in_use" => match part {
                Some(EntryPart::Home) | None => PlaceRefusal::CopyTaken { alias, runner, path },
                Some(part) => PlaceRefusal::CopyNamed { part, alias, runner, path },
            },
            "runner_kind_in_use" => PlaceRefusal::KindTaken { alias, runner },
            "runner_home_unrelated" => PlaceRefusal::Unrelated { part, runner, path },
            "runner_file_changed" => PlaceRefusal::FileChanged {
                runner,
                path,
                expected: self.expected_sha256.as_deref().map(digest_head),
                actual: self.actual_sha256.as_deref().map(digest_head),
            },
            "runner_home_left_named" => PlaceRefusal::LeftNamed { part, runner, path },
            "instance_invalid" => PlaceRefusal::NoApplication { alias },
            _ => return None,
        })
    }
}

/// What a row answered ([`read_change`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeAnswer {
    /// `--plan`.
    Planned(Planned),
    /// A change that leaves the entry as it is: nothing written.
    Unchanged(Planned),
    /// Done.
    Changed(Changed),
    /// Stopped with nothing swapped: only a restart would take it. `code` `interface_edge` or
    /// `config_refused_by_target`, `problem` the Runtime's when it gave one, `next` the words of
    /// `config replace` of the candidate, for a person to run.
    NeedsRestart { code: String, problem: Option<String>, next: Vec<String>, outcome: String },
    /// A runner a registered run uses, at the dry run (nothing swapped) or the apply (the file put
    /// back); nothing waited for. `aliases` the runs' instances; `runners` the runners in use, when
    /// the answer names them. The coordinator's ruling: refused, naming which instances, and no more;
    /// a `next` naming `config replace` (the dry run's stop, `rescue.rs:2761-2765`) is not read, since
    /// what is to be done is to wait for those runs, not to restart.
    InUse { aliases: Vec<String>, runners: Vec<String>, outcome: String },
    /// `post_check_failed`: the Runtime took the file, which is kept, and a check after did not pass.
    Unchecked { failed_checks: Vec<String>, outcome: String },
    /// `install_operation_interrupted`: the Lab's next forms by name (`resume`, `undo`), as words.
    Interrupted { operation_id: Option<String>, next: Vec<(String, Vec<String>)>, outcome: String },
    Refused(Refusal),
    /// Not known: why.
    Unknown(String),
}

impl ChangeAnswer {
    /// The plan's answer, when it is one that can be confirmed: planned and changing the entry.
    pub fn confirmable(&self) -> Option<&Planned> {
        match self {
            Self::Planned(planned) if !planned.unchanged => Some(planned),
            _ => None,
        }
    }
}

pub(crate) fn lacks(what: &str) -> String {
    format!("the answer lacks {what}, or it is not of its shape")
}

pub(crate) fn text<'a>(value: &'a Value, member: &str) -> Result<&'a str, String> {
    value.get(member).and_then(Value::as_str).ok_or_else(|| lacks(member))
}

pub(crate) fn flag(value: &Value, member: &str) -> Result<bool, String> {
    value.get(member).and_then(Value::as_bool).ok_or_else(|| lacks(member))
}

fn count(value: &Value, member: &str) -> Result<u64, String> {
    value.get(member).and_then(Value::as_u64).ok_or_else(|| lacks(member))
}

/// A count or `null` (or absent): `None` for either.
pub(crate) fn maybe_count(value: &Value, member: &str) -> Result<Option<u64>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(None),
        Some(found) => found.as_u64().map(Some).ok_or_else(|| lacks(member)),
    }
}

/// A text or `null` (or absent): `None` for either.
pub(crate) fn maybe_text(value: &Value, member: &str) -> Result<Option<String>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(lacks(member)),
    }
}

/// A list of texts, none when absent.
pub(crate) fn texts(value: &Value, member: &str) -> Result<Vec<String>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned).ok_or_else(|| lacks(member)))
            .collect(),
        Some(_) => Err(lacks(member)),
    }
}

/// Each row of the list `member` read by `read`, none when absent.
pub(crate) fn rows<T>(value: &Value, member: &str, read: impl Fn(&Value) -> Result<T, String>) -> Result<Vec<T>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items.iter().map(read).collect(),
        Some(_) => Err(lacks(member)),
    }
}

fn matched(row: &Value) -> Result<Matched, String> {
    Ok(Matched { item: text(row, "item")?.to_owned(), count: count(row, "count")? })
}

fn entry_of(line: &Value) -> Result<Option<Entry>, String> {
    if line.get("program").is_none() {
        return Ok(None);
    }
    Ok(Some(Entry {
        program: text(line, "program")?.to_owned(),
        program_sha256_written: flag(line, "program_sha256_written")?,
        args: texts(line, "args")?,
        files: count(line, "files")?,
        files_sha256_written: count(line, "files_sha256_written")?,
        bytes: maybe_count(line, "bytes")?,
        file_list: text(line, "file_list")?.to_owned(),
        device_access: DeviceAccess::of(text(line, "device_access")?),
        max_ms: count(line, "max_ms")?,
    }))
}

pub(crate) fn shown_of(line: &Value) -> Result<ChangeShown, String> {
    let action = text(line, "action")?.to_owned();
    let entry_sha256 = match line.get("entry_sha256") {
        Some(Value::Null) => None,
        Some(Value::String(digest)) => Some(digest.clone()),
        _ => return Err(lacks("entry_sha256")),
    };
    let entry = entry_of(line)?;
    if action != "remove" && (entry.is_none() || entry_sha256.is_none()) {
        return Err(lacks("the entry of an add or an update"));
    }
    let (matched_files, matched_exclude) = match line.get("matched") {
        None | Some(Value::Null) => (Vec::new(), Vec::new()),
        Some(matched_rows) => (rows(matched_rows, "files", matched)?, rows(matched_rows, "exclude", matched)?),
    };
    let changes = match line.get("changes") {
        None | Some(Value::Null) => None,
        Some(changes) => Some(Changes {
            changed: texts(changes, "changed")?,
            added: texts(changes, "added")?,
            removed: texts(changes, "removed")?,
        }),
    };
    let work_dir = match line.get("work_dir") {
        None | Some(Value::Null) => None,
        Some(work_dir) => Some(WorkDir { path: text(work_dir, "path")?.to_owned(), exists: flag(work_dir, "exists")? }),
    };
    let named_by = match line.get("named_by") {
        None | Some(Value::Null) => None,
        Some(named_by) => Some(NamedBy {
            packages: rows(named_by, "packages", |package| {
                Ok((text(package, "game")?.to_owned(), text(package, "package_id")?.to_owned()))
            })?,
            unread: texts(named_by, "unread")?,
        }),
    };
    let also_takes_effect = match line.get("also_takes_effect") {
        None => Also::NotAsked,
        Some(Value::Null) => Also::NotRead,
        Some(Value::Array(items)) => Also::Rows(
            items
                .iter()
                .map(|row| Ok(AlsoTakesEffect { runner: text(row, "runner")?.to_owned(), change: text(row, "change")?.to_owned() }))
                .collect::<Result<Vec<_>, String>>()?,
        ),
        Some(_) => return Err(lacks("also_takes_effect")),
    };
    let warnings = rows(line, "warnings", |warning| Ok(outcome_text(&warning["outcome"])))?;
    Ok(ChangeShown {
        runner: text(line, "runner")?.to_owned(),
        action,
        entry_sha256,
        entry,
        label: maybe_text(line, "label")?,
        describe: described_of(line, "")?,
        declared_id: maybe_text(line, "declared_id")?,
        matched_files,
        matched_exclude,
        exclude_unmatched: texts(line, "exclude_unmatched")?,
        passed_over: rows(line, "passed_over", |row| {
            Ok(PassedOver { place: text(row, "place")?.to_owned(), why: text(row, "why")?.to_owned() })
        })?,
        outside: rows(line, "outside", |row| {
            Ok(Outside {
                item: text(row, "item")?.to_owned(),
                place: text(row, "place")?.to_owned(),
                path: text(row, "path")?.to_owned(),
            })
        })?,
        changes,
        work_dir,
        named_by,
        also_takes_effect,
        warnings,
        kind: maybe_text(line, "kind")?,
        home: maybe_text(line, "home")?,
        instance: maybe_text(line, "instance")?,
    })
}

/// A finished change's `paused_tasks`: none when it names none, not known (`None`) when it is
/// `null`.
fn paused_tasks_of(line: &Value) -> Result<Option<Vec<PausedTask>>, String> {
    if line.get("paused_tasks").is_some_and(Value::is_null) {
        return Ok(None);
    }
    rows(line, "paused_tasks", |row| {
        Ok(PausedTask {
            instance_alias: text(row, "instance_alias")?.to_owned(),
            task_id: text(row, "task_id")?.to_owned(),
            external_runner: text(row, "external_runner")?.to_owned(),
        })
    })
    .map(Some)
}

/// A flag or `null`: `None` for `null`; absent or of another shape, not known.
fn flag_or_null(value: &Value, member: &str) -> Result<Option<bool>, String> {
    match value.get(member) {
        Some(Value::Null) => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        _ => Err(lacks(member)),
    }
}

pub(crate) fn config_of(line: &Value) -> Result<ConfigSeen, String> {
    let config = line.get("config").filter(|config| config.is_object()).ok_or_else(|| lacks("config"))?;
    Ok(ConfigSeen {
        path: text(config, "path")?.to_owned(),
        sha256: text(config, "sha256")?.to_owned(),
        in_effect: InEffect::of(text(config, "in_effect")?),
    })
}

/// The first value `name` of `outcome` or of a link of it, at any depth.
fn any_value<'a>(outcome: &'a Value, name: &str) -> Option<&'a Value> {
    outcome["values"].get(name).or_else(|| {
        outcome
            .get("causes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|link| any_value(link, name))
    })
}

/// Whether `outcome` or a link of it, at any depth, has the code `code` or that problem of the
/// Runtime's refusal of a change.
fn names(outcome: &Value, code: &str) -> bool {
    outcome["code"].as_str() == Some(code)
        || outcome.pointer("/values/instance_change_problem").and_then(Value::as_str) == Some(code)
        || outcome
            .get("causes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|link| names(link, code))
}

/// A list of texts at the value `name` of `outcome` or a link of it.
fn value_texts(outcome: &Value, name: &str) -> Vec<String> {
    any_value(outcome, name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The words of the form `form`, when it is a list of texts.
fn form_words(form: &Value) -> Option<Vec<String>> {
    form.as_array()?.iter().map(|word| word.as_str().map(str::to_owned)).collect()
}

/// Reads a row's answer: its exit `code` and its result `line` (`None` when it wrote no whole one).
///
/// - Exit 0 with `install_command_done`: with `plan`, the plan; with `unchanged` and no plan, a
///   change that leaves the entry as it is; else the finished change. Each with every member the
///   contract gives (`lab-operations.json:4419, 4442, 4462`), else not known.
/// - Exit not 0, refused or failed: `install_operation_interrupted` stopped half-way;
///   `post_check_failed` not checked; a runner in use; a stop that names `config replace`; else the
///   refusal by its code.
/// - Anything else (no line, an exit that does not go with the outcome): not known.
pub fn read_change(code: Option<i32>, line: Option<&Value>) -> ChangeAnswer {
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return ChangeAnswer::Unknown(format!("exit {exit}, no answer line"));
    };
    let outcome = &line["outcome"];
    let Some(top) = outcome["code"].as_str() else {
        return ChangeAnswer::Unknown(format!("exit {exit}, a line with no outcome code: {line}"));
    };
    let words = outcome_text(outcome);
    let passed = matches!(outcome["category"].as_str(), Some("success" | "info" | "warning"));
    if passed && code == Some(0) {
        if top != DONE {
            return ChangeAnswer::Unknown(format!("exit 0 with {words}"));
        }
        let read = || -> Result<ChangeAnswer, String> {
            let shown = shown_of(line)?;
            if line.get("plan").and_then(Value::as_bool) == Some(true) {
                return Ok(ChangeAnswer::Planned(Planned { shown, unchanged: flag(line, "unchanged")?, config: config_of(line)? }));
            }
            if line.get("unchanged").and_then(Value::as_bool) == Some(true) {
                return Ok(ChangeAnswer::Unchanged(Planned { shown, unchanged: true, config: config_of(line)? }));
            }
            let steps = line
                .get("steps")
                .and_then(Value::as_array)
                .ok_or_else(|| lacks("steps"))?
                .iter()
                .filter_map(|step| step["step"].as_str().map(str::to_owned))
                .collect();
            Ok(ChangeAnswer::Changed(Changed {
                operation_id: outcome.pointer("/values/install_operation_id").and_then(Value::as_str).map(str::to_owned),
                backup: maybe_text(line, "backup")?,
                runtime_running: flag(line, "runtime_running")?,
                applied: flag_or_null(line, "applied")?,
                steps,
                paused_tasks: paused_tasks_of(line)?,
                shown,
            }))
        };
        return read().unwrap_or_else(|why| ChangeAnswer::Unknown(format!("{why}: {words}")));
    }
    if passed || code == Some(0) || code.is_none() {
        return ChangeAnswer::Unknown(format!("exit {exit} does not go with the outcome: {words}"));
    }
    if top == INTERRUPTED {
        let next = line
            .get("next")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(key, form)| Some((key.clone(), form_words(form)?)))
            .collect();
        return ChangeAnswer::Interrupted {
            operation_id: outcome.pointer("/values/install_operation_id").and_then(Value::as_str).map(str::to_owned),
            next,
            outcome: words,
        };
    }
    let refusal = outcome.pointer("/values/install_refusal").and_then(Value::as_str);
    if refusal == Some("post_check_failed") {
        let failed_checks = line
            .get("failed_checks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        return ChangeAnswer::Unchecked { failed_checks, outcome: words };
    }
    if names(outcome, IN_USE) {
        return ChangeAnswer::InUse { aliases: value_texts(outcome, "aliases"), runners: value_texts(outcome, "keys"), outcome: words };
    }
    if let Some(next) = line.pointer("/next/config_replace").and_then(form_words) {
        return ChangeAnswer::NeedsRestart {
            code: refusal.unwrap_or(top).to_owned(),
            problem: any_value(outcome, "instance_change_problem").and_then(Value::as_str).map(str::to_owned),
            next,
            outcome: words,
        };
    }
    match refusal_of(outcome, line) {
        Some(refusal) => ChangeAnswer::Refused(refusal),
        None => ChangeAnswer::Unknown(format!("exit {exit}, a line with no outcome code: {line}")),
    }
}

/// The refusal `outcome` says, by its `install_refusal`, else its top code, and the values that say
/// where: the outcome's, else the `details` of `line`, its `message` the line's. An outcome alone, as
/// an inspect's `add_refused` (`crate::runner_inspect`), is its own `line`. `None` for an outcome with
/// no code.
pub(crate) fn refusal_of(outcome: &Value, line: &Value) -> Option<Refusal> {
    let top = outcome["code"].as_str()?;
    let refusal = outcome.pointer("/values/install_refusal").and_then(Value::as_str);
    let value = |name: &str| {
        outcome["values"]
            .get(name)
            .or_else(|| line.pointer(&format!("/details/{name}")))
            .and_then(|value| match value {
                Value::String(text) => Some(text.clone()),
                Value::Null => None,
                other => Some(other.to_string()),
            })
    };
    let number = |name: &str| outcome["values"].get(name).and_then(Value::as_u64);
    Some(Refusal {
        code: refusal.unwrap_or(top).to_owned(),
        path: value("path"),
        json_pointer: value("json_pointer"),
        count: number("count"),
        limit_count: number("limit_count"),
        runner: value("external_runner"),
        expected_sha256: value("expected_sha256"),
        actual_sha256: value("actual_sha256"),
        argument: value("argument"),
        argument_problem: value("argument_problem"),
        problem: any_value(outcome, "config_value_problem").and_then(Value::as_str).map(str::to_owned),
        alias: value("alias"),
        outcome: outcome_text(outcome),
        message: line.get("message").and_then(Value::as_str).map(str::to_owned),
    })
}

/// What [`run_change`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeRun {
    /// Not run: in root mode the Runtime the state root names is not the root's
    /// (`crate::tool_may_connect`).
    NotThisRoot,
    /// Not run: an installer operation is under way at the root, or its writer lock could not be
    /// tried.
    NotRun(InstallState),
    /// Not run: the root has no Lab; or whether it has one cannot be told, and why.
    NoLab(Option<Said>),
    /// Not run: the words could not be put together ([`change_words`]).
    Refused(Said),
    /// The row ran: the Lab that ran it, its command line, and what it answered.
    Ran { program: PathBuf, command: String, answer: ChangeAnswer },
    /// A change still ran at [`CHANGE_TIMEOUT`] and was left running: it may still be writing.
    LeftRunning { command: String, why: Said },
}

/// Runs `change` at `step` in the root `root` whose Runtime's state root is `state_root`: see the
/// module's description. Every step goes to `log`: why it was not run, or its command line and whole
/// answer. It runs the Lab and waits for it, a change for as long as an hour: call it off the
/// window's thread, one at a time.
pub fn run_change(root: &Path, state_root: &Path, change: &Change, step: &Step, log: &mut dyn FnMut(Said)) -> ChangeRun {
    let words = match change_words(change, step) {
        Ok(words) => words,
        Err(why) => {
            log(Said::new("外部程序的改动没有跑", "the change of an external runner was not run").with_said(&why));
            return ChangeRun::Refused(why);
        }
    };
    if !crate::tool_may_connect(state_root) {
        log(Said::new(
            "状态根上的 Runtime 不是这个安装文件夹的，外部程序的改动没有跑",
            "the Runtime at the state root is not this installation folder's, so the change was not run",
        )
        .with(state_root.display()));
        return ChangeRun::NotThisRoot;
    }
    let state = install_guard::clear_to_run(root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        log(Said::new("安装器有操作在进行，外部程序的改动没有跑", "an installer operation is under way, so the change was not run")
            .with(state.describe()));
        return ChangeRun::NotRun(state);
    }
    let program = match look_for_lab(root) {
        Ok(Some(program)) => program,
        Ok(None) => {
            log(Said::new("安装文件夹里没有 Lab，外部程序的改动没有跑", "the installation folder has no Lab, so the change was not run")
                .with(root.display()));
            return ChangeRun::NoLab(None);
        }
        Err(why) => {
            log(why.clone());
            return ChangeRun::NoLab(Some(why));
        }
    };
    let mut spec = Spec::new(&program).arg("--json").env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(root);
    for word in words {
        spec = spec.arg(word);
    }
    let command = spec.text();
    let planning = *step == Step::Plan;
    log(Said::new("用 Lab 改外部程序", "changing an external runner with the Lab").with(&command));
    let answered = if planning {
        lab::answer_or_left(&spec, PLAN_TIMEOUT, OnTimeout::End, OnHeld::Take)
    } else {
        lab::answer_or_left(&spec, CHANGE_TIMEOUT, OnTimeout::Leave, OnHeld::Take)
    };
    let answer = match answered {
        Ok(answer) => answer,
        Err(failed) if failed.left_running => {
            log(Said::new("Lab 超过了监控台等的时间，还在运行，没有结束它", "the Lab outlasted the console's wait and still runs; it was not ended")
                .with_said(&failed.reason));
            return ChangeRun::LeftRunning { command, why: failed.reason };
        }
        Err(failed) => {
            log(Said::new("Lab 没有回答", "the Lab gave no answer").with_said(&failed.reason));
            return ChangeRun::Ran { program, command, answer: ChangeAnswer::Unknown(failed.reason.to_string()) };
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    if answer.held && line.is_none() {
        return ChangeRun::Ran { program, command, answer: ChangeAnswer::Unknown(not_whole(&answer).to_string()) };
    }
    ChangeRun::Ran { program, command, answer: read_change(answer.code, line.as_ref()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The answers are of the shapes Runtime a7568f43 writes in `gate_external_e3.rs`, named at each,
    // with neutral runners, folders and paths.

    const ENGINE: &str = "engine_a";
    const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER_DIGEST: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn envelope(code: &str, category: &str, values: Value) -> Value {
        json!({"schema_version": "actingcommand.outcome.v1", "code": code, "category": category, "values": values})
    }

    fn refused(refusal: &str, more: Value) -> Value {
        let mut values = json!({"operation": "install_external_runner_add", "install_refusal": refusal});
        for (name, value) in more.as_object().expect("an object") {
            values[name.as_str()] = value.clone();
        }
        envelope("install_command_refused", "error", values)
    }

    fn done(more: Value) -> Value {
        let mut values = json!({"operation": "install_external_runner_add", "external_runner": ENGINE});
        for (name, value) in more.as_object().expect("an object") {
            values[name.as_str()] = value.clone();
        }
        envelope("install_command_done", "success", values)
    }

    /// The members an add or an update says of its entry (`runner_edit.rs:496-519`), from the
    /// declaration of `external-runner-declaration.md:15-29`.
    fn entry_members(line: &mut Value) {
        for (name, value) in [
            ("program", json!("programs/host/runner.exe")),
            ("program_sha256_written", json!(true)),
            ("args", json!(["--start", "programs/adapter/start.txt", "--engine", "programs/engine"])),
            ("files", json!(4)),
            ("files_sha256_written", json!(4)),
            ("bytes", json!(1234)),
            ("file_list", json!("listed")),
            ("device_access", json!("lent")),
            ("max_ms", json!(900_000)),
            ("label", json!("Engine A")),
            ("describe", json!({"file": "programs/engine/about.json", "name": "Engine A", "version": "1.2.3", "read": true})),
        ] {
            line[name] = value;
        }
    }

    /// p1: `--plan` of an add.
    fn planned_add() -> Value {
        let mut line = json!({
            "action": "add", "runner": ENGINE, "entry_sha256": DIGEST,
            "declared_id": ENGINE,
            "matched": {"files": [{"item": "adapter:start.txt", "count": 1}, {"item": "engine:LIB/**/*.bin", "count": 3}],
                        "exclude": [{"item": "engine:lib/samples/**/*", "count": 0}]},
            "exclude_unmatched": ["engine:lib/samples/**/*"],
            "plan": true, "unchanged": false,
            "also_takes_effect": [],
            "config": {"path": "actingd.config.json", "sha256": OTHER_DIGEST, "in_effect": "yes"},
            "outcome": done(json!({"installation_changed": false}))
        });
        entry_members(&mut line);
        line
    }

    #[test]
    fn a_declaration_names_its_folders_in_the_order_they_first_appear() {
        // external-runner-declaration.md:15-29, the example, and a fourth folder only an argument names (gate d4).
        let text = r#"{
          "schema_version": "actingcommand.external-runner-declaration.v1",
          "id": "engine_a", "label": "Engine A",
          "program": "host:runner.exe",
          "files": ["adapter:start.txt", "adapter:parts/*.txt", "engine:lib/**/*.bin", "engine:about.json"],
          "exclude": ["engine:lib/samples/**/*"],
          "args": ["--start", "{file:adapter:start.txt}", "--engine", "{dir:engine}", "{dir:data:sub}"],
          "max_ms": 900000, "device_access": "lent",
          "describe": {"file": "engine:about.json", "name": "/name", "version": "/version"}
        }"#;
        assert_eq!(
            declaration_of(text),
            Ok(Declaration {
                id: Some(ENGINE.to_owned()),
                label: Some("Engine A".to_owned()),
                folders: vec!["host".to_owned(), "adapter".to_owned(), "engine".to_owned(), "data".to_owned()],
            })
        );
        // One folder alone, its name left out: one folder asked for, by the console's own name.
        let one = r#"{"id": "engine_a", "program": "runner.exe", "files": ["lib/*.bin"], "args": ["{file:lib/one.bin}"]}"#;
        assert_eq!(declaration_of(one).expect("read").folders, [ONLY_FOLDER]);
        // A name of another form is the Lab's to refuse; no place at all asks for no folder.
        let odd = r#"{"program": "Host Folder:runner.exe", "args": ["{weird}", "{dir:"]}"#;
        assert_eq!(declaration_of(odd).expect("read").folders, Vec::<String>::new());
        assert!(declaration_of("[1, 2]").is_err());
        assert!(declaration_of("no json").is_err());
        assert!(identifier("engine_a") && !identifier("Engine") && !identifier("") && !identifier(&"a".repeat(33)));
    }

    #[test]
    fn the_words_are_the_rows_with_the_plan_or_the_digest_and_nothing_else() {
        let folders = vec![("host".to_owned(), PathBuf::from("/programs/host")), ("engine".to_owned(), PathBuf::from("/programs/engine"))];
        let add = Change::Add { declaration: PathBuf::from("/programs/declaration.json"), folders: folders.clone(), id: None, attach: None };
        let words = |change: &Change, step: &Step| {
            change_words(change, step).expect("the words").into_iter().map(|word| word.to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        assert_eq!(
            words(&add, &Step::Plan),
            ["external-runner", "add", "--declaration", "/programs/declaration.json", "--dir", "host=/programs/host", "--dir", "engine=/programs/engine", "--plan"]
        );
        assert_eq!(words(&add, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[8..], ["--expect", DIGEST]);
        assert!(change_words(&add, &Step::Confirm { expect: None }).is_err(), "never without the plan's digest");
        // Another identifier: `--id` to the plan and to the change alike, after the folders.
        let named = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: folders.clone(),
            id: Some("engine_b".to_owned()),
            attach: None,
        };
        assert_eq!(words(&named, &Step::Plan)[8..], ["--id", "engine_b", "--plan"]);
        assert_eq!(words(&named, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[8..], ["--id", "engine_b", "--expect", DIGEST]);
        // Its form is the Lab's to judge; a value the Lab would read as an option or as none runs nothing.
        let odd = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: folders.clone(),
            id: Some("Engine B".to_owned()),
            attach: None,
        };
        assert_eq!(words(&odd, &Step::Plan)[8..10], ["--id", "Engine B"]);
        for bad in ["--plan", ""] {
            let bad = Change::Add {
                declaration: PathBuf::from("/programs/declaration.json"),
                folders: folders.clone(),
                id: Some(bad.to_owned()),
                attach: None,
            };
            assert!(change_words(&bad, &Step::Plan).is_err());
        }
        let kept = Change::Update { runner: ENGINE.to_owned(), declaration: None, instance: None, home: None };
        assert_eq!(words(&kept, &Step::Plan), ["external-runner", "update", ENGINE, "--plan"]);
        let again = Change::Update {
            runner: ENGINE.to_owned(),
            declaration: Some((PathBuf::from("/programs/declaration.json"), folders)),
            instance: None,
            home: None,
        };
        assert_eq!(words(&again, &Step::Plan)[3..5], ["--declaration", "/programs/declaration.json"]);
        let remove = Change::Remove { runner: ENGINE.to_owned() };
        assert_eq!(words(&remove, &Step::Plan), ["external-runner", "remove", ENGINE, "--plan"]);
        assert_eq!(words(&remove, &Step::Confirm { expect: None }), ["external-runner", "remove", ENGINE], "a removal takes no digest");
        // A folder not chosen, a runner read as an option: nothing runs.
        let unchosen =
            Change::Add { declaration: PathBuf::from("/d.json"), folders: vec![("host".to_owned(), PathBuf::new())], id: None, attach: None };
        assert!(change_words(&unchosen, &Step::Plan).is_err());
        assert!(change_words(&Change::Remove { runner: "--plan".to_owned() }, &Step::Plan).is_err());
    }

    #[test]
    fn an_add_of_l1_names_its_application_and_folder_and_an_update_what_it_moves() {
        let words = |change: &Change, step: &Step| {
            change_words(change, step).expect("the words").into_iter().map(|word| word.to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        // An add: the application and the copy's folder, before the declaration, to the plan and to
        // the change alike.
        let add = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: vec![("host".to_owned(), PathBuf::from("/programs/copy-b"))],
            id: None,
            attach: Some(Attach { instance: "neutral.b".to_owned(), home: PathBuf::from("/programs/copy-b") }),
        };
        assert_eq!(
            words(&add, &Step::Plan),
            [
                "external-runner", "add", "--instance", "neutral.b", "--home", "/programs/copy-b",
                "--declaration", "/programs/declaration.json", "--dir", "host=/programs/copy-b", "--plan"
            ]
        );
        assert_eq!(words(&add, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[10..], ["--expect", DIGEST]);
        // A folder or an application that cannot be a word runs nothing.
        for (instance, home) in [("neutral.b", ""), ("--plan", "/programs/copy-b"), ("", "/programs/copy-b")] {
            let bad = Change::Add {
                declaration: PathBuf::from("/programs/declaration.json"),
                folders: Vec::new(),
                id: None,
                attach: Some(Attach { instance: instance.to_owned(), home: PathBuf::from(home) }),
            };
            assert!(change_words(&bad, &Step::Plan).is_err(), "{instance:?} {home:?}");
        }

        // Attached: the application alone while the folder is the one registered or none is typed.
        let given = Change::attach(ENGINE, "neutral.a", Some("/programs/copy-a"), " /programs/copy-a ").expect("a change");
        assert_eq!(words(&given, &Step::Plan), ["external-runner", "update", ENGINE, "--instance", "neutral.a", "--plan"]);
        let kept = Change::attach(ENGINE, "neutral.a", Some("/programs/copy-a"), "").expect("a change");
        assert_eq!(kept, given);
        // Another folder, or an entry that has none (registered before 0.12.194): both at once.
        let other = Change::attach(ENGINE, "neutral.a", Some("/programs/copy-a"), "/programs/copy-c").expect("a change");
        assert_eq!(
            words(&other, &Step::Confirm { expect: Some(DIGEST.to_owned()) }),
            ["external-runner", "update", ENGINE, "--instance", "neutral.a", "--home", "/programs/copy-c", "--expect", DIGEST]
        );
        let old = Change::attach(ENGINE, "neutral.a", None, "/programs/copy-a").expect("a change");
        assert_eq!(words(&old, &Step::Plan)[3..7], ["--instance", "neutral.a", "--home", "/programs/copy-a"]);
        // An entry with no folder and none typed: nothing to send.
        assert_eq!(Change::attach(ENGINE, "neutral.a", None, "  "), None);

        // Moved: the folder alone, the application and the files as registered.
        let moved = Change::moved(ENGINE, "/programs/copy-d").expect("a change");
        assert_eq!(words(&moved, &Step::Plan), ["external-runner", "update", ENGINE, "--home", "/programs/copy-d", "--plan"]);
        assert_eq!(Change::moved(ENGINE, " "), None);

        // The gate: 71 on, and nothing for a revision not read.
        assert!(!attach_offered(Some(70)) && attach_offered(Some(ATTACH_REVISION)) && attach_offered(Some(72)) && !attach_offered(None));
    }

    #[test]
    fn an_add_from_the_programs_folder_alone_names_the_application_and_the_folder_and_nothing_else() {
        // External runners L2 (Runtime 75bcaa34 `install-cli.md:2956-2958`): the same words as the look
        // (`crate::runner_inspect::inspect_words`), to the plan and to the change alike.
        let words = |change: &Change, step: &Step| {
            change_words(change, step).expect("the words").into_iter().map(|word| word.to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        let add = Change::AddFromHome { attach: Attach { instance: "neutral.a".to_owned(), home: PathBuf::from("/programs/engine") } };
        assert_eq!(
            words(&add, &Step::Plan),
            ["external-runner", "add", "--instance", "neutral.a", "--home", "/programs/engine", "--plan"]
        );
        assert_eq!(
            words(&add, &Step::Confirm { expect: Some(DIGEST.to_owned()) }),
            ["external-runner", "add", "--instance", "neutral.a", "--home", "/programs/engine", "--expect", DIGEST]
        );
        assert!(change_words(&add, &Step::Confirm { expect: None }).is_err(), "never without the plan's digest");
        for (instance, home) in [("neutral.a", ""), ("--plan", "/programs/engine"), ("", "/programs/engine")] {
            let bad = Change::AddFromHome { attach: Attach { instance: instance.to_owned(), home: PathBuf::from(home) } };
            assert!(change_words(&bad, &Step::Plan).is_err(), "{instance:?} {home:?}");
        }
        // An add's refusal said beside a look, as its own line: by its code and values.
        let outcome = refused("runner_home_in_use", json!({"path": "/programs/engine", "external_runner": ENGINE, "alias": "neutral.b", "json_pointer": "/home"}));
        let refusal = refusal_of(&outcome, &outcome).expect("a refusal");
        assert_eq!(
            refusal.place(),
            Some(PlaceRefusal::CopyTaken { alias: Some("neutral.b".to_owned()), runner: Some(ENGINE.to_owned()), path: Some("/programs/engine".to_owned()) })
        );
        assert_eq!(refusal_of(&json!({"values": {}}), &Value::Null), None);
    }

    #[test]
    fn a_plan_says_the_entry_what_each_item_matched_and_its_digest() {
        let line = planned_add();
        let ChangeAnswer::Planned(planned) = read_change(Some(0), Some(&line)) else {
            panic!("planned: {:?}", read_change(Some(0), Some(&line)));
        };
        assert!(!planned.unchanged);
        assert_eq!(planned.config.in_effect, InEffect::Yes);
        let shown = &planned.shown;
        assert_eq!((shown.action.as_str(), shown.runner.as_str(), shown.entry_sha256.as_deref()), ("add", ENGINE, Some(DIGEST)));
        let entry = shown.entry.as_ref().expect("the entry");
        assert_eq!((entry.files, entry.bytes, entry.file_list.as_str(), entry.device_access.clone()), (4, Some(1234), "listed", DeviceAccess::Lent));
        assert_eq!(entry.args[3], "programs/engine");
        assert_eq!(shown.label.as_deref(), Some("Engine A"));
        assert_eq!(shown.describe.as_ref().and_then(|described| described.version.as_deref()), Some("1.2.3"));
        assert_eq!(shown.matched_files[1], Matched { item: "engine:LIB/**/*.bin".to_owned(), count: 3 });
        assert_eq!(shown.matched_exclude.len(), 1);
        assert_eq!(shown.exclude_unmatched, ["engine:lib/samples/**/*"]);
        assert_eq!(shown.also_takes_effect, Also::Rows(Vec::new()));
        assert!(shown.outside.is_empty() && shown.passed_over.is_empty());
        assert!(read_change(Some(0), Some(&line)).confirmable().is_some());

        // d8: what a link led out, and what `**` passed over; o1: others that take effect with it.
        let mut linked = planned_add();
        linked["outside"] = json!([
            {"item": "/program", "place": "host:linked/runner.exe", "path": "elsewhere/runner.exe"},
            {"item": "/files/2", "place": "engine:linked/extra.bin", "path": "elsewhere/extra.bin"}
        ]);
        linked["passed_over"] = json!([{"place": "engine:linked", "why": "link"}]);
        linked["also_takes_effect"] = json!([
            {"runner": "engine_b", "change": "add", "undo_takes_back": false},
            {"runner": "gone", "change": "remove", "undo_takes_back": false}
        ]);
        let ChangeAnswer::Planned(planned) = read_change(Some(0), Some(&linked)) else {
            panic!("planned");
        };
        assert_eq!(planned.shown.outside[0], Outside { item: "/program".to_owned(), place: "host:linked/runner.exe".to_owned(), path: "elsewhere/runner.exe".to_owned() });
        assert_eq!(planned.shown.passed_over, [PassedOver { place: "engine:linked".to_owned(), why: "link".to_owned() }]);
        assert_eq!(
            planned.shown.also_takes_effect,
            Also::Rows(vec![
                AlsoTakesEffect { runner: "engine_b".to_owned(), change: "add".to_owned() },
                AlsoTakesEffect { runner: "gone".to_owned(), change: "remove".to_owned() },
            ])
        );
        // No Runtime answered: not known.
        linked["also_takes_effect"] = Value::Null;
        let ChangeAnswer::Planned(planned) = read_change(Some(0), Some(&linked)) else {
            panic!("planned");
        };
        assert_eq!(planned.shown.also_takes_effect, Also::NotRead);

        // An add or an update without its entry, or of another shape: not known.
        for member in ["entry_sha256", "program", "config"] {
            let mut lacking = planned_add();
            lacking.as_object_mut().expect("an answer").remove(member);
            assert!(matches!(read_change(Some(0), Some(&lacking)), ChangeAnswer::Unknown(_)), "{member}");
        }
        // The bytes `null` or left out (the Lab of 0.12.194 without a declaration): none, the rest
        // read; of another shape, not known.
        for bytes in [Some(Value::Null), None] {
            let mut without = planned_add();
            match bytes {
                Some(value) => without["bytes"] = value,
                None => {
                    without.as_object_mut().expect("an answer").remove("bytes");
                }
            }
            let ChangeAnswer::Planned(planned) = read_change(Some(0), Some(&without)) else {
                panic!("planned without the bytes");
            };
            assert_eq!(planned.shown.entry.as_ref().map(|entry| entry.bytes), Some(None));
        }
        let mut odd = planned_add();
        odd["bytes"] = json!("many");
        assert!(matches!(read_change(Some(0), Some(&odd)), ChangeAnswer::Unknown(_)));
    }

    #[test]
    fn an_update_and_a_removal_plan_say_what_changes_and_what_stays() {
        // h1: the files hashed again, the list kept, one digest changed.
        let mut update = planned_add();
        update["action"] = json!("update");
        update["replaced_entry_sha256"] = json!(OTHER_DIGEST);
        update["file_list"] = json!("kept");
        update["changes"] = json!({"changed": ["programs/adapter/start.txt"], "added": [], "removed": []});
        for member in ["declared_id", "matched", "exclude_unmatched"] {
            update.as_object_mut().expect("an answer").remove(member);
        }
        let ChangeAnswer::Planned(planned) = read_change(Some(0), Some(&update)) else {
            panic!("planned");
        };
        assert_eq!(
            planned.shown.changes,
            Some(Changes { changed: vec!["programs/adapter/start.txt".to_owned()], added: Vec::new(), removed: Vec::new() })
        );
        assert_eq!(planned.shown.entry.as_ref().map(|entry| entry.file_list.as_str()), Some("kept"));
        // Nothing to change: no confirm.
        update["unchanged"] = json!(true);
        assert!(read_change(Some(0), Some(&update)).confirmable().is_none());
        // Without --plan, a change that leaves the entry as it is.
        update.as_object_mut().expect("an answer").remove("plan");
        update.as_object_mut().expect("an answer").remove("also_takes_effect");
        let unchanged = read_change(Some(0), Some(&update));
        assert!(matches!(&unchanged, ChangeAnswer::Unchanged(planned) if planned.shown.also_takes_effect == Also::NotAsked), "{unchanged:?}");

        // h1: a removal names the folder it leaves and the packages that name it.
        let remove = json!({
            "action": "remove", "runner": ENGINE, "entry_sha256": null, "replaced_entry_sha256": DIGEST,
            "work_dir": {"path": "state/private/external-runners/engine_a", "exists": false},
            "named_by": {"packages": [{"game": "neutral-game", "package_id": "neutral.pack"}], "unread": ["packs/broken/bundle.json"]},
            "plan": true, "unchanged": false, "also_takes_effect": null,
            "config": {"path": "actingd.config.json", "sha256": OTHER_DIGEST, "in_effect": "runtime_stopped"},
            "outcome": done(json!({"operation": "install_external_runner_remove", "installation_changed": false}))
        });
        let answer = read_change(Some(0), Some(&remove));
        let Some(planned) = answer.confirmable() else {
            panic!("planned: {answer:?}");
        };
        assert_eq!((planned.shown.entry.clone(), planned.shown.entry_sha256.clone()), (None, None));
        assert_eq!(planned.shown.work_dir, Some(WorkDir { path: "state/private/external-runners/engine_a".to_owned(), exists: false }));
        assert_eq!(
            planned.shown.named_by,
            Some(NamedBy {
                packages: vec![("neutral-game".to_owned(), "neutral.pack".to_owned())],
                unread: vec!["packs/broken/bundle.json".to_owned()],
            })
        );
        assert_eq!(planned.shown.also_takes_effect, Also::NotRead);
    }

    #[test]
    fn a_finished_change_says_whether_the_runtime_took_it_and_where_the_file_before_is() {
        // h1: with a Runtime running, applied without a restart.
        let mut line = planned_add();
        for member in ["plan", "unchanged", "config"] {
            line.as_object_mut().expect("an answer").remove(member);
        }
        line["backup"] = json!("actingd.config.json.prev-1");
        line["runtime_running"] = json!(true);
        line["applied"] = json!(true);
        line["steps"] = json!([{"step": "check_config"}, {"step": "dry_run"}, {"step": "apply"}]);
        line["outcome"] = done(json!({"install_operation_id": "op-7", "installation_changed": true}));
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&line)) else {
            panic!("changed: {:?}", read_change(Some(0), Some(&line)));
        };
        assert_eq!(
            (changed.operation_id.as_deref(), changed.backup.as_deref(), changed.runtime_running, changed.applied),
            (Some("op-7"), Some("actingd.config.json.prev-1"), true, Some(true))
        );
        assert_eq!(changed.steps, ["check_config", "dry_run", "apply"]);
        // c1: with none running, the file alone, and what takes effect with it not known.
        line["runtime_running"] = json!(false);
        line["applied"] = json!(false);
        line["also_takes_effect"] = Value::Null;
        line["steps"] = json!([{"step": "check_config"}, {"step": "swap"}]);
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&line)) else {
            panic!("changed");
        };
        assert_eq!((changed.runtime_running, changed.applied, changed.shown.also_takes_effect.clone()), (false, Some(false), Also::NotRead));
        // Whether the Runtime used it, not known (`null`); left out, or of another shape: not known.
        line["applied"] = Value::Null;
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&line)) else {
            panic!("changed with applied null");
        };
        assert_eq!(changed.applied, None);
        line["applied"] = json!("yes");
        assert!(matches!(read_change(Some(0), Some(&line)), ChangeAnswer::Unknown(_)));
        line.as_object_mut().expect("an answer").remove("applied");
        assert!(matches!(read_change(Some(0), Some(&line)), ChangeAnswer::Unknown(_)));
        line["applied"] = json!(false);
        // Without its steps, or an exit that does not go with it: not known.
        line.as_object_mut().expect("an answer").remove("steps");
        assert!(matches!(read_change(Some(0), Some(&line)), ChangeAnswer::Unknown(_)));
        assert!(matches!(read_change(Some(1), Some(&planned_add())), ChangeAnswer::Unknown(_)));
        assert!(matches!(read_change(Some(0), None), ChangeAnswer::Unknown(_)));
    }

    #[test]
    fn what_only_a_restart_takes_stops_naming_config_replace() {
        // s1: a Runtime of before the change, then a file that differs elsewhere too.
        let next = json!({"config_replace": ["config", "replace", "actingd.config.json.new-1.part"]});
        let edge = json!({"edges": [{"interface": "runtime-client", "result": "fail"}], "next": next,
            "steps": [{"step": "check_config"}], "outcome": refused("interface_edge", json!({"count": 1}))});
        assert_eq!(
            read_change(Some(1), Some(&edge)),
            ChangeAnswer::NeedsRestart {
                code: "interface_edge".to_owned(),
                problem: None,
                next: vec!["config".to_owned(), "replace".to_owned(), "actingd.config.json.new-1.part".to_owned()],
                outcome: outcome_text(&edge["outcome"]),
            }
        );
        let mut outcome = refused("config_refused_by_target", json!({}));
        outcome["causes"] = json!([{"code": "instance_change_refused", "category": "error", "relation": "caused_by",
            "values": {"instance_change_problem": "not_single_instance"}}]);
        let target = json!({"next": next, "outcome": outcome});
        let answer = read_change(Some(1), Some(&target));
        assert!(matches!(&answer, ChangeAnswer::NeedsRestart { code, problem: Some(problem), .. }
            if code == "config_refused_by_target" && problem == "not_single_instance"), "{answer:?}");
    }

    #[test]
    fn a_runner_in_use_names_the_instances_and_nothing_is_waited_for() {
        // h2: the apply refused, the file put back.
        let mut outcome = refused("config_refused_by_target", json!({"aliases": ["neutral.a"], "external_runner": ENGINE}));
        outcome["causes"] = json!([{"code": "instance_change_refused", "category": "error", "relation": "caused_by",
            "values": {"instance_change_problem": IN_USE, "keys": [ENGINE]}}]);
        let line = json!({"steps": [{"step": "check_config"}, {"step": "dry_run"}, {"step": "apply"}], "outcome": outcome});
        assert_eq!(
            read_change(Some(1), Some(&line)),
            ChangeAnswer::InUse {
                aliases: vec!["neutral.a".to_owned()],
                runners: vec![ENGINE.to_owned()],
                outcome: outcome_text(&line["outcome"]),
            }
        );
        // Stopped by the dry run instead, nothing swapped and `config replace` named: still in use,
        // never a restart.
        let mut stopped = line.clone();
        stopped["steps"] = json!([{"step": "check_config"}, {"step": "dry_run"}]);
        stopped["next"] = json!({"config_replace": ["config", "replace", "actingd.config.json.new-2.part"]});
        assert_eq!(read_change(Some(1), Some(&stopped)), read_change(Some(1), Some(&line)));
    }

    #[test]
    fn every_refusal_is_read_by_its_code_and_the_values_that_say_where() {
        let read = |outcome: Value| match read_change(Some(1), Some(&json!({"outcome": outcome}))) {
            ChangeAnswer::Refused(refusal) => refusal,
            other => panic!("refused: {other:?}"),
        };
        // h1, p1, d6, d7 and external-runner-declaration.md:120-131.
        let exists = read(refused("runner_exists", json!({"external_runner": ENGINE, "path": "actingd.config.json"})));
        assert_eq!((exists.code.as_str(), exists.runner.as_deref()), ("runner_exists", Some(ENGINE)));
        let invalid = read(refused("runner_declaration_invalid", json!({"path": "declaration.json", "json_pointer": "/files/0"})));
        assert_eq!((invalid.code.as_str(), invalid.json_pointer.as_deref()), ("runner_declaration_invalid", Some("/files/0")));
        let unmatched = read(refused("runner_file_unmatched", json!({"path": "programs/host/gone.exe", "json_pointer": "/program"})));
        assert_eq!((unmatched.path.as_deref(), unmatched.json_pointer.as_deref()), (Some("programs/host/gone.exe"), Some("/program")));
        let many = read(refused("runner_files_too_many", json!({"count": 513, "limit_count": 512})));
        assert_eq!((many.count, many.limit_count), (Some(513), Some(512)));
        let changed = read(refused("runner_entry_changed", json!({"external_runner": ENGINE, "expected_sha256": DIGEST, "actual_sha256": OTHER_DIGEST})));
        assert_eq!((changed.expected_sha256.as_deref(), changed.actual_sha256.as_deref()), (Some(DIGEST), Some(OTHER_DIGEST)));
        let missing = read(refused("runner_not_registered", json!({"external_runner": ENGINE})));
        assert_eq!(missing.code, "runner_not_registered");
        // d4: a folder the declaration uses that nobody gave: the line the Lab could not use.
        let usage = read(envelope("actingctl_usage_invalid", "error", json!({"argument": "--dir data", "argument_problem": "required"})));
        assert_eq!((usage.code.as_str(), usage.argument.as_deref(), usage.argument_problem.as_deref()), ("actingctl_usage_invalid", Some("--dir data"), Some("required")));
        assert!(usage.outcome.contains("--dir data"), "{}", usage.outcome);
        assert_eq!(usage.problem, None);
        // External runners R1 (0.12.194): a refusal of the configuration caused by two runners
        // that are one copy, its problem read from the link that says it.
        let mut shared = refused("config_refused_by_target", json!({}));
        shared["causes"] = json!([{
            "code": "config_value_invalid",
            "category": "error",
            "relation": "caused_by",
            "values": {
                "config_key": "external_runners",
                "config_value_problem": "runner_home_shared",
                "external_runner": "engine_b",
                "keys": ["external_runners.engine_a"],
            },
        }]);
        let shared = read(shared);
        assert_eq!(
            (shared.code.as_str(), shared.problem.as_deref()),
            ("config_refused_by_target", Some("runner_home_shared"))
        );
    }

    #[test]
    fn a_change_stopped_half_way_or_not_checked_says_so_and_names_the_labs_next_steps() {
        // h3: an apply with no answer.
        let line = json!({"next": {"resume": ["op", "resume", "op-9"], "undo": ["undo", "op-9"]},
            "outcome": envelope(INTERRUPTED, "fatal", json!({"install_operation_id": "op-9"}))});
        let answer = read_change(Some(2), Some(&line));
        let ChangeAnswer::Interrupted { operation_id, next, .. } = &answer else {
            panic!("interrupted: {answer:?}");
        };
        assert_eq!(operation_id.as_deref(), Some("op-9"));
        assert!(next.contains(&("resume".to_owned(), vec!["op".to_owned(), "resume".to_owned(), "op-9".to_owned()])), "{next:?}");
        assert!(next.contains(&("undo".to_owned(), vec!["undo".to_owned(), "op-9".to_owned()])), "{next:?}");
        // h4: a check after the apply.
        let unchecked = json!({"failed_checks": ["external_runner"], "outcome": refused("post_check_failed", json!({}))});
        assert!(matches!(read_change(Some(1), Some(&unchecked)), ChangeAnswer::Unchecked { failed_checks, .. } if failed_checks == ["external_runner"]));
    }

    /// A finished add with a Runtime running (h1), as `a_finished_change_says_...` makes it.
    fn finished_add() -> Value {
        let mut line = planned_add();
        for member in ["plan", "unchanged", "config"] {
            line.as_object_mut().expect("an answer").remove(member);
        }
        line["backup"] = json!("actingd.config.json.prev-1");
        line["runtime_running"] = json!(true);
        line["applied"] = json!(true);
        line["steps"] = json!([{"step": "check_config"}, {"step": "dry_run"}, {"step": "apply"}]);
        line["outcome"] = done(json!({"install_operation_id": "op-7", "installation_changed": true}));
        line
    }

    #[test]
    fn a_change_of_l1_says_where_the_entry_belongs_and_which_tasks_stay_paused() {
        // Runtime 36e96c4a `runner_edit.rs`: `attachment` beside the entry; the plan and the change.
        let mut line = planned_add();
        line["kind"] = json!("engine");
        line["home"] = json!("programs/copy-b");
        line["instance"] = json!("neutral.b");
        let ChangeAnswer::Planned(planned) = read_change(Some(0), Some(&line)) else {
            panic!("planned");
        };
        assert_eq!(
            (planned.shown.kind.as_deref(), planned.shown.home.as_deref(), planned.shown.instance.as_deref()),
            (Some("engine"), Some("programs/copy-b"), Some("neutral.b"))
        );
        // A Lab before L1 names none of them.
        let ChangeAnswer::Planned(before) = read_change(Some(0), Some(&planned_add())) else {
            panic!("planned");
        };
        assert_eq!((before.shown.kind, before.shown.home, before.shown.instance), (None, None, None));

        // gate_external_e3.rs:1819-1850: the tasks a pause still holds, named only when there are any.
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&finished_add())) else {
            panic!("changed");
        };
        assert_eq!(changed.paused_tasks, Some(Vec::new()));
        let mut paused = finished_add();
        // `null`: which tasks are still paused, not known; told apart from none.
        paused["paused_tasks"] = Value::Null;
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&paused)) else {
            panic!("changed with paused_tasks null");
        };
        assert_eq!(changed.paused_tasks, None);
        paused["paused_tasks"] = json!([{"instance_alias": "neutral.a", "task_id": "neutral.task", "external_runner": ENGINE}]);
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&paused)) else {
            panic!("changed");
        };
        assert_eq!(
            changed.paused_tasks,
            Some(vec![PausedTask { instance_alias: "neutral.a".to_owned(), task_id: "neutral.task".to_owned(), external_runner: ENGINE.to_owned() }])
        );
        // Of another shape: not known.
        paused["paused_tasks"] = json!([{"instance_alias": "neutral.a", "task_id": 7, "external_runner": ENGINE}]);
        assert!(matches!(read_change(Some(0), Some(&paused)), ChangeAnswer::Unknown(_)));
        paused["paused_tasks"] = json!("neutral.task");
        assert!(matches!(read_change(Some(0), Some(&paused)), ChangeAnswer::Unknown(_)));
    }

    #[test]
    fn a_pointer_names_the_part_of_the_entry_counted_from_zero() {
        assert_eq!(EntryPart::of("/home"), EntryPart::Home);
        assert_eq!(EntryPart::of("/program"), EntryPart::Program);
        assert_eq!(EntryPart::of("/files/0"), EntryPart::File(0));
        assert_eq!(EntryPart::of("/args/12"), EntryPart::Arg(12));
        for other in ["", "/args/", "/args/x", "/args/+1", "/files/1/path", "/label"] {
            assert_eq!(EntryPart::of(other), EntryPart::Other(other.to_owned()), "{other:?}");
        }
        assert_eq!(digest_head(DIGEST), "aaaaaaaaaaaa");
        assert_eq!(digest_head("abc"), "abc");
    }

    #[test]
    fn every_refusal_of_where_a_runner_belongs_is_read_by_its_members() {
        let read = |outcome: Value| match read_change(Some(1), Some(&json!({"outcome": outcome}))) {
            ChangeAnswer::Refused(refusal) => refusal,
            other => panic!("refused: {other:?}"),
        };
        let some = |text: &str| Some(text.to_owned());
        // The folder given is the copy another application has: the pointer `/home`.
        let taken = read(refused(
            "runner_home_in_use",
            json!({"path": "programs/copy-a", "external_runner": "engine_a", "alias": "neutral.a", "json_pointer": "/home"}),
        ));
        assert_eq!(taken.alias.as_deref(), Some("neutral.a"));
        assert_eq!(
            taken.place(),
            Some(PlaceRefusal::CopyTaken { alias: some("neutral.a"), runner: some("engine_a"), path: some("programs/copy-a") })
        );
        // The copy attached to none: no alias.
        let unattached = read(refused("runner_home_in_use", json!({"path": "programs/copy-a", "external_runner": "engine_a", "json_pointer": "/home"})));
        assert!(matches!(unattached.place(), Some(PlaceRefusal::CopyTaken { alias: None, .. })));
        // Another folder given, and an argument or a file still names the other copy.
        for (pointer, part) in [("/args/2", EntryPart::Arg(2)), ("/files/0", EntryPart::File(0)), ("/program", EntryPart::Program)] {
            let named = read(refused(
                "runner_home_in_use",
                json!({"path": "programs/copy-a", "external_runner": "engine_a", "alias": "neutral.a", "json_pointer": pointer}),
            ));
            assert_eq!(
                named.place(),
                Some(PlaceRefusal::CopyNamed { part, alias: some("neutral.a"), runner: some("engine_a"), path: some("programs/copy-a") }),
                "{pointer}"
            );
        }
        let kind = read(refused("runner_kind_in_use", json!({"alias": "neutral.a", "external_runner": "engine_a"})));
        assert_eq!(kind.place(), Some(PlaceRefusal::KindTaken { alias: some("neutral.a"), runner: some("engine_a") }));
        let unrelated = read(refused("runner_home_unrelated", json!({"path": "programs/other", "external_runner": "engine_a"})));
        assert_eq!(unrelated.place(), Some(PlaceRefusal::Unrelated { part: None, runner: some("engine_a"), path: some("programs/other") }));
        let elsewhere =
            read(refused("runner_home_unrelated", json!({"path": "programs/other", "external_runner": "engine_a", "json_pointer": "/args/1"})));
        assert!(matches!(elsewhere.place(), Some(PlaceRefusal::Unrelated { part: Some(EntryPart::Arg(1)), .. })));
        let changed = read(refused(
            "runner_file_changed",
            json!({"path": "programs/copy-c/runner.exe", "external_runner": "engine_a", "expected_sha256": DIGEST, "actual_sha256": OTHER_DIGEST}),
        ));
        assert_eq!(
            changed.place(),
            Some(PlaceRefusal::FileChanged {
                runner: some("engine_a"),
                path: some("programs/copy-c/runner.exe"),
                expected: some("aaaaaaaaaaaa"),
                actual: some("bbbbbbbbbbbb"),
            })
        );
        let left = read(refused(
            "runner_home_left_named",
            json!({"path": "programs/copy-a", "external_runner": "engine_a", "json_pointer": "/args/3"}),
        ));
        assert_eq!(left.place(), Some(PlaceRefusal::LeftNamed { part: Some(EntryPart::Arg(3)), runner: some("engine_a"), path: some("programs/copy-a") }));
        let none = read(refused("instance_invalid", json!({"alias": "neutral.z"})));
        assert_eq!(none.place(), Some(PlaceRefusal::NoApplication { alias: some("neutral.z") }));
        // Any other code is not one of them.
        assert_eq!(read(refused("runner_exists", json!({"external_runner": ENGINE}))).place(), None);
    }
}
