// SPDX-License-Identifier: GPL-3.0-only
//! The standby package of one application (Workflow #526 standby, Runtime 0.12.193): which package
//! an idle application rests by in place of going home, which it may name, and the change of it,
//! through the root's own Lab, as the Settings page's external runners are read and changed
//! (`crate::external_runners`, `crate::runner_change`). Runtime c5b32f9e for every Runtime line of
//! this module: `contracts/lab-operations.json:622-679`, the rows `standby`, `standby set` and
//! `standby clear`; `contracts/lab-two-entries.md:1641-1667`, "The standby package";
//! `contracts/runtime-config.md:2288-2330`, the key and what may be one; the gate
//! `apps/actinglab/src/tests/gate_526_standby_lab.rs`, whose answers the tests here copy.
//!
//! - **The read** (`standby <instance> [--all]`, `lab-operations.json:622-640`): of the application
//!   the configured package (`standby_package`, `null` if none), its `idle_action`,
//!   whether it ever `rests` under it, the game and server it is bound to, the `packages` it may
//!   name (`package_id`, `title` by language as `pack-catalog.json` writes it, `timeout_ms`), how many
//!   registered ones it may not (`unfit_total`) and with `--all` those (`unfit`, each with its
//!   `standby_problem`, `page_id`, `pool_id`, `blocking_package_id` where the rule names them);
//!   `packages_problem` when none could be listed; the settings' `config_version`. That version is
//!   a `u64` above 2^53: it is read as the exact integer the line writes ([`Listed::config_version`])
//!   and handed back as `--expected-version` as written.
//! - **The changes** (`lab-operations.json:641-679`): `standby set <instance> --package <id>
//!   [--expected-version <n>]`, all of it or none, which also sets `idle.action` `return_home` where
//!   the action in effect is `none`, `close_app` or `stop_emulator` ([`NEVER_RESTS`]); `standby
//!   clear <instance> [--expected-version <n>]`, which returns the key to the configuration file's
//!   value. Both answer the settings in effect afterwards and `changes[{key, from, to}]`. A package
//!   that may not be one is `config_value_invalid` with `config_value_problem`
//!   `standby_package_unfit` and its `standby_problem` ([`ChangeAnswer::Unfit`]); settings at
//!   another version than the one given are `fact_observation_version_conflict`
//!   ([`ChangeAnswer::VersionMoved`]); nothing changes either way.
//! - **The gate** ([`offered`]): the rows came with Runtime 0.12.193, whose manifest declares
//!   `actingd-config` 70 (`contracts/component-interfaces.md:171`): a root whose Runtime declares
//!   less, or whose manifest does not read, is offered nothing of them.
//! - **The run** ([`read_standby`], [`change_standby`]): only while the Runtime the state root names
//!   is the root's (`crate::tool_may_connect`) and no installer operation is under way
//!   (`install_guard`), the root's Lab found as the add panel finds it, as `Lab-救急` in the root.
//!   A read is ended at its bound; a change is never ended: past its bound it is left running and
//!   said so.

use std::path::Path;
use std::sync::{Arc, Weak};
use std::time::Duration;

use acui_host::child::{outcome_text, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, Answer, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_rows::outcome::Tongue;
use actingcommand_contract::{RuntimeReceipt, RuntimeReceiptState};
use actingcommand_runtime_config::{idle, instance_key};
use serde_json::Value;

use crate::add_instance::{look_for_lab, not_whole};
use crate::install_guard::{self, InstallState};
use crate::workbench::goals::in_language;
use crate::workbench::{IDLE_CLOSE_APP, IDLE_NONE, IDLE_RETURN_HOME, IDLE_STOP_EMULATOR};

pub use acui_host::{Lang, Said};

/// The three rows (`lab-operations.json:623, 642, 662`).
pub const READ_ROW: &str = "standby";
pub const SET_ROW: &str = "standby set";
pub const CLEAR_ROW: &str = "standby clear";

/// The first `actingd-config` revision of a Runtime whose Lab has the rows: 0.12.193's
/// (`component-interfaces.md:171`).
pub const STANDBY_REVISION: u64 = 70;

/// The idle actions under which an application never rests, over which `standby set` writes
/// `return_home` (`lab-operations.json:659`; Runtime `crates/lab-ops/src/standby.rs:52`).
pub const NEVER_RESTS: [&str; 3] = [IDLE_NONE, IDLE_CLOSE_APP, IDLE_STOP_EMULATOR];
/// The action `standby set` writes over one of [`NEVER_RESTS`].
pub const RESTS_AT_HOME: &str = IDLE_RETURN_HOME;

/// The bound at which a read is ended: a status read, the facts of one application, and its game
/// root read from the disk, every registered package judged.
pub const READ_TIMEOUT: Duration = Duration::from_secs(180);
/// How long the console waits for a change, which is never ended: a status read, the facts, and
/// one `ConfigureSettings`.
pub const CHANGE_TIMEOUT: Duration = Duration::from_secs(300);
/// How far apart `install_guard::clear_to_run`'s two looks are, as the external runners'.
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

/// The refusal of a package that may not be one, and of settings at another version.
const VALUE_INVALID: &str = "config_value_invalid";
const UNFIT: &str = "standby_package_unfit";
const VERSION_CONFLICT: &str = "fact_observation_version_conflict";
const CHANGED: &str = "request_configure_settings_completed";

/// Whether a Runtime whose manifest declares `declared` at most (`None` when it does not read)
/// offers the rows: [`STANDBY_REVISION`] or later.
pub fn offered(declared: Option<u64>) -> bool {
    declared.is_some_and(|revision| revision >= STANDBY_REVISION)
}

/// One package an application may name, or one registered that it may not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub package_id: String,
    /// Its title as `pack-catalog.json` writes it, each `(language, text)` in the order written;
    /// empty when it writes none.
    pub title: Vec<(String, String)>,
    /// The time its own control gives one run; `None` for one that does not read.
    pub timeout_ms: Option<u64>,
}

impl Package {
    /// Its title in `tongue`, another language's when it has none in it
    /// (`crate::workbench::goals::in_language`, the console's one order for the titles of
    /// `pack-catalog.json`); its id when it has no title at all.
    pub fn title_in(&self, tongue: Tongue) -> &str {
        in_language(&self.title, tongue).unwrap_or(self.package_id.as_str())
    }
}

/// A registered package that may not be one, and the first rule it breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit {
    pub package: Package,
    /// The rule, a word of the vocabulary `standby_problem`.
    pub problem: String,
    /// The page, the pool and the package before it that the rule names, where it names them.
    pub page_id: Option<String>,
    pub pool_id: Option<String>,
    pub blocking_package_id: Option<String>,
}

/// One application as `standby` answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    pub instance_alias: String,
    pub instance_id: String,
    /// The package it rests by; `None`: none, it rests at home.
    pub standby_package: Option<String>,
    /// Its `idle.action` in effect, as written.
    pub idle_action: String,
    /// Whether it ever rests under that action, and so runs its standby package.
    pub rests: bool,
    /// The game and server the configuration binds it to; `None` when it binds it to none.
    pub game_id: Option<String>,
    pub server_id: Option<String>,
    /// The packages it may name, in the Lab's order.
    pub packages: Vec<Package>,
    /// How many registered ones it may not.
    pub unfit_total: u64,
    /// Those, with `--all`; `None` without.
    pub unfit: Option<Vec<Unfit>>,
    /// Why none could be listed: `game_unknown` or `root_unreadable`, a word of `standby_problem`.
    pub packages_problem: Option<String>,
}

impl Application {
    /// Whether `standby set` would set its idle action to rest at home too: the action in effect is
    /// one of [`NEVER_RESTS`].
    pub fn set_changes_action(&self) -> bool {
        NEVER_RESTS.contains(&self.idle_action.as_str())
    }

    /// The package it may name whose id is `package_id`.
    pub fn package(&self, package_id: &str) -> Option<&Package> {
        self.packages.iter().find(|package| package.package_id == package_id)
    }

    /// The registered package it may not name whose id is `package_id`, when `--all` listed it.
    pub fn unfit_package(&self, package_id: &str) -> Option<&Unfit> {
        self.unfit.iter().flatten().find(|unfit| unfit.package.package_id == package_id)
    }
}

/// What `standby <instance>` answered of the application asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The settings' version, exact; `None` when the Runtime fills none.
    pub config_version: Option<u64>,
    pub application: Application,
    /// Each warning's outcome on one line, as the Lab wrote it: the files and packages that did not
    /// read.
    pub warnings: Vec<String>,
}

/// The application being edited, independent of which member will handle an idle device.
/// The panel alone holds a strong reference. Closing, reconnecting or replacing a snapshot
/// invalidates outstanding work even if the same application is subsequently opened again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub epoch: String,
    pub instance_id: String,
    pub alias: String,
    pub version: Option<u64>,
}

impl Context {
    pub fn matches(&self, listed: &Listed) -> bool {
        self.version.is_some()
            && self.version == listed.config_version
            && self.instance_id == listed.application.instance_id
            && self.alias == listed.application.instance_alias
    }

    fn permits(&self, change: &Change) -> bool {
        let (id, version) = match change {
            Change::Set { instance, expected_version, .. } | Change::Clear { instance, expected_version } => (instance, *expected_version),
        };
        id == &self.instance_id && version.is_some() && version == self.version
    }

    pub fn same_app(&self, other: &Context) -> bool {
        self.epoch == other.epoch && self.instance_id == other.instance_id && self.alias == other.alias
    }

    fn checked(&self, change: &Change, answer: ChangeAnswer) -> ChangeAnswer {
        match answer {
            ChangeAnswer::Changed(ref result) if !self.confirms(change, result) => {
                ChangeAnswer::Unknown(format!("{CHANGED}: the receipt did not confirm this app, package and settings version"))
            }
            other => other,
        }
    }

    fn confirms(&self, change: &Change, result: &Changed) -> bool {
        if !self.permits(change) || result.instance_id != self.instance_id
            || result.instance_alias != self.alias || result.config_version.is_none()
        {
            return false;
        }
        if let Change::Set { package, .. } = change {
            if result.standby_package.as_ref() != Some(package) || !result.rests {
                return false;
            }
        }
        // A clear can restore a nonempty package from the file. Its resulting value is
        // authoritative, but the only key it can touch is this app's package.
        let mut package = false;
        let mut action = false;
        for row in &result.changes {
            if row.from != row.to && result.config_version == self.version {
                return false;
            }
            match row.key {
                ChangedKey::Package if !package && row.to == result.standby_package => package = true,
                ChangedKey::Action if !action && matches!(change, Change::Set { .. })
                    && row.to.as_deref() == Some(RESTS_AT_HOME) && result.idle_action == RESTS_AT_HOME => action = true,
                _ => return false,
            }
        }
        package || result.changes.is_empty()
    }
}

/// A row's answer that is none to show: refused (its top code; its outcome on one line with every
/// value and link; its `message`), or not known (why).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAnswered {
    Refused { code: String, outcome: String, message: Option<String> },
    Unknown(String),
}

/// Which key a change names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangedKey {
    /// `instance.<id>.idle.standby_package` of the application changed.
    Package,
    /// `instance.<id>.idle.action` of it.
    Action,
    /// Any other, as written.
    Other(String),
}

/// One key a change wrote: what it was and is; `None` for no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChange {
    pub key: ChangedKey,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// A change done: the application's settings in effect afterwards, each key written, and the new
/// version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub instance_alias: String,
    pub instance_id: String,
    pub standby_package: Option<String>,
    pub idle_action: String,
    pub rests: bool,
    pub changes: Vec<KeyChange>,
    pub config_version: Option<u64>,
}

/// What `standby set` or `standby clear` answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeAnswer {
    Changed(Changed),
    /// The Runtime refused the package (`standby_package_unfit`): the rule it breaks, and what the
    /// rule names. Nothing changed.
    Unfit {
        problem: Option<String>,
        page_id: Option<String>,
        pool_id: Option<String>,
        blocking_package_id: Option<String>,
        outcome: String,
    },
    /// The settings are at another version than the one given: nothing changed. `current` as the
    /// refusal names it.
    VersionMoved { current: Option<u64>, outcome: String },
    /// Any other refusal, by its top code.
    Refused { code: String, outcome: String, message: Option<String> },
    /// Not known: why.
    Unknown(String),
}

/// A change of one application's standby package, as the console asks it: the application by its
/// instance id, and the version its read answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Set { instance: String, package: String, expected_version: Option<u64> },
    Clear { instance: String, expected_version: Option<u64> },
}

/// Why a row was not run, or gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotRun {
    /// The current editor or Runtime could not be verified before starting the Lab.
    Context(Said),
    /// In root mode the Runtime the state root names is not the root's (`crate::tool_may_connect`).
    NotThisRoot,
    /// An installer operation is under way at the root, or its writer lock could not be tried.
    Install(InstallState),
    /// The root has no Lab; or whether it has one cannot be told, and why.
    NoLab(Option<Said>),
    /// The words could not be put together: why.
    Words(Said),
    /// The Lab gave no answer: its command line, and why.
    NoAnswer { command: String, why: Said },
    /// A change still ran at [`CHANGE_TIMEOUT`] and was left running: it may still write.
    LeftRunning { command: String, why: Said },
}

/// One row as it ran: its command line, and what it answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowRun<T> {
    pub command: String,
    pub answer: T,
}

/// Refuses a word that cannot be one of the Lab's line: empty, or begun with `-`.
fn word_ok(name: &str, value: &str) -> Result<(), Said> {
    if value.is_empty() || value.starts_with('-') {
        return Err(Said::new(
            format!("{name} 的值「{value}」不能作为 Lab 命令里的一个词（空的，或以 - 开头）"),
            format!("the value \"{value}\" of {name} cannot be a word of the Lab's command line (empty, or beginning with -)"),
        ));
    }
    Ok(())
}

/// The Lab's words after `--json` for the read of the application `instance`, with `--all` the
/// packages it may not name too (`lab-operations.json:625-628`).
pub fn read_words(instance: &str, all: bool) -> Result<Vec<String>, Said> {
    word_ok("<instance>", instance)?;
    let mut words: Vec<String> = READ_ROW.split(' ').map(str::to_owned).collect();
    words.push(instance.to_owned());
    if all {
        words.push("--all".to_owned());
    }
    Ok(words)
}

/// The Lab's words after `--json` for `change` (`lab-operations.json:644-648, 664-667`): the row,
/// the application, a set's `--package`, and `--expected-version` as the read answered it, written
/// as the exact integer.
pub fn change_words(change: &Change) -> Result<Vec<String>, Said> {
    let (row, instance, package, expected_version) = match change {
        Change::Set { instance, package, expected_version } => (SET_ROW, instance, Some(package), expected_version),
        Change::Clear { instance, expected_version } => (CLEAR_ROW, instance, None, expected_version),
    };
    word_ok("<instance>", instance)?;
    let mut words: Vec<String> = row.split(' ').map(str::to_owned).collect();
    words.push(instance.clone());
    if let Some(package) = package {
        word_ok("--package", package)?;
        words.push("--package".to_owned());
        words.push(package.clone());
    }
    if let Some(version) = expected_version {
        words.push("--expected-version".to_owned());
        words.push(version.to_string());
    }
    Ok(words)
}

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

/// A member the answer always writes, a text or `null`: `None` for `null`.
fn text_or_null(value: &Value, member: &str, what: &str) -> Result<Option<String>, String> {
    match value.get(member) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        _ => Err(lacks(&format!("{what}{member}"))),
    }
}

/// A member the answer may leave out, a text: `None` when absent or `null`.
fn maybe_text(value: &Value, member: &str, what: &str) -> Result<Option<String>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(lacks(&format!("{what}{member}"))),
    }
}

/// A member the answer may leave out, a whole number read exactly as written (above 2^53 too):
/// `None` when absent or `null`.
fn maybe_count(value: &Value, member: &str, what: &str) -> Result<Option<u64>, String> {
    match value.get(member) {
        None | Some(Value::Null) => Ok(None),
        Some(number) => number.as_u64().map(Some).ok_or_else(|| lacks(&format!("{what}{member}"))),
    }
}

/// A package's title, an object of a text by language: none when absent or `null`.
fn title_of(row: &Value, what: &str) -> Result<Vec<(String, String)>, String> {
    match row.get("title") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(texts)) => texts
            .iter()
            .map(|(language, text)| {
                text.as_str()
                    .map(|text| (language.clone(), text.to_owned()))
                    .ok_or_else(|| lacks(&format!("{what}title.{language}")))
            })
            .collect(),
        Some(_) => Err(lacks(&format!("{what}title"))),
    }
}

fn package_of(row: &Value, what: &str) -> Result<Package, String> {
    Ok(Package {
        package_id: text(row, "package_id", what)?.to_owned(),
        title: title_of(row, what)?,
        timeout_ms: maybe_count(row, "timeout_ms", what)?,
    })
}

fn unfit_of(row: &Value, what: &str) -> Result<Unfit, String> {
    Ok(Unfit {
        package: package_of(row, what)?,
        problem: text(row, "standby_problem", what)?.to_owned(),
        page_id: maybe_text(row, "page_id", what)?,
        pool_id: maybe_text(row, "pool_id", what)?,
        blocking_package_id: maybe_text(row, "blocking_package_id", what)?,
    })
}

/// The rows of the list `member`, each read by `read`.
fn rows_of<T>(value: &Value, member: &str, what: &str, read: fn(&Value, &str) -> Result<T, String>) -> Result<Vec<T>, String> {
    let rows = value.get(member).and_then(Value::as_array).ok_or_else(|| lacks(&format!("{what}{member}")))?;
    rows.iter().enumerate().map(|(at, row)| read(row, &format!("{what}{member}[{at}]."))).collect()
}

/// An id as the Lab wrote it: a text, else its JSON.
fn id_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

fn application_of(row: &Value, what: &str) -> Result<Application, String> {
    let unfit = match row.get("unfit") {
        None | Some(Value::Null) => None,
        Some(_) => Some(rows_of(row, "unfit", what, unfit_of)?),
    };
    Ok(Application {
        instance_alias: text(row, "instance_alias", what)?.to_owned(),
        instance_id: row.get("instance_id").and_then(id_text).ok_or_else(|| lacks(&format!("{what}instance_id")))?,
        standby_package: text_or_null(row, "standby_package", what)?,
        idle_action: text(row, "idle_action", what)?.to_owned(),
        rests: flag(row, "rests", what)?,
        game_id: maybe_text(row, "game_id", what)?,
        server_id: maybe_text(row, "server_id", what)?,
        packages: rows_of(row, "packages", what, package_of)?,
        unfit_total: count(row, "unfit_total", what)?,
        unfit,
        packages_problem: maybe_text(row, "packages_problem", what)?,
    })
}

/// The answer's `warnings`, each `{outcome}` on one line; none when it has none.
fn warnings_of(line: &Value) -> Result<Vec<String>, String> {
    match line.get("warnings") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(warnings)) => Ok(warnings.iter().map(|warning| outcome_text(&warning["outcome"])).collect()),
        Some(_) => Err(lacks("warnings")),
    }
}

/// The line of a row's answer by its exit code: `Ok` when it answered at exit 0 (success, info or
/// warning, `crates/lab-ops/src/cli_line.rs`), the refusal when it refused at another, or why it
/// cannot be told.
fn answered(code: Option<i32>, line: Option<&Value>) -> Result<&Value, NotAnswered> {
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return Err(NotAnswered::Unknown(format!("exit {exit}, no answer line")));
    };
    let outcome = &line["outcome"];
    let Some(top) = outcome["code"].as_str() else {
        return Err(NotAnswered::Unknown(format!("exit {exit}, a line with no outcome code: {line}")));
    };
    let passed = matches!(outcome["category"].as_str(), Some("success" | "info" | "warning"));
    match (code, passed) {
        (Some(0), true) => Ok(line),
        (Some(code), false) if code != 0 => Err(NotAnswered::Refused {
            code: top.to_owned(),
            outcome: outcome_text(outcome),
            message: line.get("message").and_then(Value::as_str).map(str::to_owned),
        }),
        _ => Err(NotAnswered::Unknown(format!("exit {exit} does not go with the outcome: {}", outcome_text(outcome)))),
    }
}

/// Reads `standby <instance>`'s answer, `instance` the id asked by: its exit `code` and its result
/// `line` (`None` when it wrote no whole one). At exit 0 the application's row with every member the
/// contract gives (`lab-operations.json:630`), else not known; a refusal (the Runtime not running,
/// the application unknown) by its code; anything else not known. An answer with no row of that
/// application is not known either, never an application without packages.
pub fn read_listed(code: Option<i32>, line: Option<&Value>, instance: &str) -> Result<Listed, NotAnswered> {
    let line = answered(code, line)?;
    let read = || -> Result<Listed, String> {
        let rows = line.get("instances").and_then(Value::as_array).ok_or_else(|| lacks("instances"))?;
        let mut found = None;
        for (at, row) in rows.iter().enumerate() {
            let application = application_of(row, &format!("instances[{at}]."))?;
            if application.instance_id == instance {
                if found.is_some() {
                    return Err(format!("the answer repeats the application {instance}"));
                }
                found = Some(application);
            }
        }
        let application = found.ok_or_else(|| format!("the answer has no row of the application {instance}"))?;
        Ok(Listed {
            config_version: maybe_count(line, "config_version", "")?,
            application,
            warnings: warnings_of(line)?,
        })
    };
    read().map_err(NotAnswered::Unknown)
}

/// Which key `key` is of the application `instance`.
fn changed_key(key: &str, instance: &str) -> ChangedKey {
    if key == instance_key(instance, idle::STANDBY_PACKAGE) {
        ChangedKey::Package
    } else if key == instance_key(instance, idle::ACTION) {
        ChangedKey::Action
    } else {
        ChangedKey::Other(key.to_owned())
    }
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

/// Reads `standby set`'s or `standby clear`'s answer: its exit `code` and its result `line`.
///
/// - Exit 0: the change done, with every member the contract gives (`lab-operations.json:650`),
///   each key named as the application's package or idle action, else as written; else not known.
/// - A matching denial receipt: `config_value_invalid` with `config_value_problem` `standby_package_unfit`,
///   the rule the package breaks; `fact_observation_version_conflict`, settings at another
///   version; any other refusal by its code. The Lab can also exit nonzero with a complete
///   outcome when the reply was lost after sending (`lab-ops/src/core_ops.rs:2213-2229`).
/// - Anything else: not known.
pub fn read_change(code: Option<i32>, line: Option<&Value>) -> ChangeAnswer {
    let line = match answered(code, line) {
        Ok(line) if line["outcome"]["code"] == CHANGED && line["outcome"]["category"] == "success"
            && line.get("receipt").is_none() => line,
        Ok(line) => return ChangeAnswer::Unknown(outcome_text(&line["outcome"])),
        Err(NotAnswered::Unknown(why)) => return ChangeAnswer::Unknown(why),
        Err(NotAnswered::Refused { code, outcome, message }) => {
            if let Err(why) = denial(line, &code) {
                let detail = message.as_deref().map_or_else(String::new, |text| format!("; {text}"));
                return ChangeAnswer::Unknown(format!("{outcome}{detail}; {why}"));
            }
            let top = line.map(|line| &line["outcome"]);
            let value = |name: &str| top.and_then(|top| any_value(top, name));
            let value_text = |name: &str| value(name).and_then(Value::as_str).map(str::to_owned);
            if code == VALUE_INVALID && value_text("config_value_problem").as_deref() == Some(UNFIT) {
                return ChangeAnswer::Unfit {
                    problem: value_text("standby_problem"),
                    page_id: value_text("page_id"),
                    pool_id: value_text("pool_id"),
                    blocking_package_id: value_text("blocking_package_id"),
                    outcome,
                };
            }
            if code == VERSION_CONFLICT {
                let current = value("current_version").and_then(Value::as_u64);
                return ChangeAnswer::VersionMoved { current, outcome };
            }
            return ChangeAnswer::Refused { code, outcome, message };
        }
    };
    let read = || -> Result<Changed, String> {
        let instance_id = line.get("instance_id").and_then(id_text).ok_or_else(|| lacks("instance_id"))?;
        let changes = line.get("changes").and_then(Value::as_array).ok_or_else(|| lacks("changes"))?;
        let changes = changes
            .iter()
            .enumerate()
            .map(|(at, change)| {
                let what = format!("changes[{at}].");
                Ok(KeyChange {
                    key: changed_key(text(change, "key", &what)?, &instance_id),
                    from: text_or_null(change, "from", &what)?,
                    to: text_or_null(change, "to", &what)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Changed {
            instance_alias: text(line, "instance_alias", "")?.to_owned(),
            standby_package: text_or_null(line, "standby_package", "")?,
            idle_action: text(line, "idle_action", "")?.to_owned(),
            rests: flag(line, "rests", "")?,
            config_version: maybe_count(line, "config_version", "")?,
            changes,
            instance_id,
        })
    };
    match read() {
        Ok(changed) => ChangeAnswer::Changed(changed),
        Err(why) => ChangeAnswer::Unknown(format!("{why}: {}", outcome_text(&line["outcome"]))),
    }
}

/// Only the Runtime's denial, not a Lab exit status, establishes that nothing changed.
fn denial(line: Option<&Value>, code: &str) -> Result<(), String> {
    let value = line.and_then(|line| line.get("receipt")).ok_or("no denial receipt")?;
    let receipt: RuntimeReceipt = serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
    receipt.validate().map_err(|error| error.to_string())?;
    if receipt.state() != RuntimeReceiptState::Denied || receipt.result().is_some() || receipt.outcome().code().as_str() != code {
        return Err("no matching denial".to_owned());
    }
    Ok(())
}

/// Where the Lab is run, once nothing stops it: the root's Lab, after the guards.
fn lab_of(root: &Path, state_root: &Path, log: &mut dyn FnMut(Said)) -> Result<std::path::PathBuf, NotRun> {
    if !crate::tool_may_connect(state_root) {
        log(Said::new(
            "状态根上的 Runtime 不是这个安装文件夹的，没有用 Lab 读改待机包",
            "the Runtime at the state root is not this installation folder's, so the standby package was not read or changed",
        )
        .with(state_root.display()));
        return Err(NotRun::NotThisRoot);
    }
    let state = install_guard::clear_to_run(root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        log(Said::new("安装器有操作在进行，没有用 Lab 读改待机包", "an installer operation is under way, so the standby package was not read or changed")
            .with(state.describe()));
        return Err(NotRun::Install(state));
    }
    match look_for_lab(root) {
        Ok(Some(program)) => Ok(program),
        Ok(None) => {
            log(Said::new("安装文件夹里没有 Lab，没有读改待机包", "the installation folder has no Lab, so the standby package was not read or changed")
                .with(root.display()));
            Err(NotRun::NoLab(None))
        }
        Err(why) => {
            log(why.clone());
            Err(NotRun::NoLab(Some(why)))
        }
    }
}

fn expired() -> Said {
    Said::new("正在编辑的应用、连接或设置版本已变，请核对最新读数", "The app, connection or settings version changed. Check the latest reading.")
}

fn selected(context: &Weak<Context>) -> Result<Arc<Context>, NotRun> {
    context.upgrade().ok_or_else(|| NotRun::Context(expired()))
}

fn owner(state_root: &Path) -> Result<String, Said> {
    crate::probe_runtime(state_root).map(|runtime| runtime.owner_epoch).map_err(|failure| {
        Said::new("未能核对当前 Runtime 连接", "The current Runtime connection could not be verified").with(format!("{failure:?}"))
    })
}

/// `words` run through the root's Lab as `Lab-救急` in the root, a change never ended: its command
/// line and its exit code and result line; why not, when it gave none. Every step goes to `log`.
fn run(
    root: &Path,
    state_root: &Path,
    context: &Weak<Context>,
    words: &[String],
    changes: bool,
    log: &mut dyn FnMut(Said),
) -> Result<(String, Option<i32>, Option<Value>), NotRun> {
    let program = lab_of(root, state_root, log)?;
    let mut spec = Spec::new(&program).arg("--json").env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(root);
    for word in words {
        spec = spec.arg(word.as_str());
    }
    let command = spec.text();
    // Check after waiting for the installer guard. Only the original, still open editor
    // may send this command. The Lab compares its exact expected version on a write.
    let epoch = owner(state_root).map_err(NotRun::Context)?;
    if selected(context)?.epoch != epoch {
        return Err(NotRun::Context(expired()));
    }
    log(Said::new("用 Lab 读改待机包", "reading or changing the standby package with the Lab").with(&command));
    let answered = if changes {
        lab::answer_or_left(&spec, CHANGE_TIMEOUT, OnTimeout::Leave, OnHeld::Take)
    } else {
        lab::answer_or_left(&spec, READ_TIMEOUT, OnTimeout::End, OnHeld::Take)
    };
    let answer: Answer = match answered {
        Ok(answer) => answer,
        Err(failed) if failed.left_running => {
            log(Said::new("Lab 超过了监控台等的时间，还在运行，没有结束它", "the Lab outlasted the console's wait and still runs; it was not ended")
                .with_said(&failed.reason));
            return Err(NotRun::LeftRunning { command, why: failed.reason });
        }
        Err(failed) => {
            log(Said::new("Lab 没有回答", "the Lab gave no answer").with_said(&failed.reason));
            return Err(NotRun::NoAnswer { command, why: failed.reason });
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    if answer.held && line.is_none() {
        return Err(NotRun::NoAnswer { command, why: not_whole(&answer) });
    }
    // A settings snapshot can already reflect our own write. Check the owner here;
    // the panel compares the receipt with the version that actually reached it.
    let owner_issue = match owner(state_root) {
        Ok(now) if now == epoch => None,
        Ok(_) => Some(expired()),
        Err(why) => Some(why),
    };
    if let Some(mut why) = owner_issue {
        if let Some(outcome) = line.as_ref().and_then(|line| line.get("outcome")) {
            let first = outcome_text(outcome);
            why = Said::new(&first, &first).with_said(&why);
        }
        return Err(NotRun::NoAnswer { command, why });
    }
    Ok((command, answer.code, line))
}

/// Reads the standby package of the application `instance` (its instance id), with `all` the
/// packages it may not name too, from the root `root` whose Runtime's state root is `state_root`:
/// see the module's description. Every step goes to `log`. It runs the Lab and waits for it, for
/// minutes at most: call it off the window's thread.
pub fn read_standby(
    root: &Path,
    state_root: &Path,
    context: &Weak<Context>,
    all: bool,
    log: &mut dyn FnMut(Said),
) -> Result<RowRun<Result<Listed, NotAnswered>>, NotRun> {
    let instance = selected(context)?.instance_id.clone();
    let words = read_words(&instance, all).map_err(|why| {
        log(Said::new("待机包没有读", "the standby package was not read").with_said(&why));
        NotRun::Words(why)
    })?;
    let (command, code, line) = run(root, state_root, context, &words, false, log)?;
    Ok(RowRun { command, answer: read_listed(code, line.as_ref(), &instance) })
}

/// Runs `change` in the root `root` whose Runtime's state root is `state_root`: see the module's
/// description. Every step goes to `log`. It runs the Lab and waits for it, never ending it: call it
/// off the window's thread, one at a time.
pub fn change_standby(
    root: &Path,
    state_root: &Path,
    context: &Weak<Context>,
    change: &Change,
    log: &mut dyn FnMut(Said),
) -> Result<RowRun<ChangeAnswer>, NotRun> {
    let original = selected(context)?.as_ref().clone();
    if !original.permits(change) {
        return Err(NotRun::Context(expired()));
    }
    let words = change_words(change).map_err(|why| {
        log(Said::new("待机包的改动没有跑", "the change of the standby package was not run").with_said(&why));
        NotRun::Words(why)
    })?;
    let (command, code, line) = run(root, state_root, context, &words, true, log)?;
    let answer = original.checked(change, read_change(code, line.as_ref()));
    Ok(RowRun { command, answer })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The answers are of the shapes Runtime c5b32f9e writes in `gate_526_standby_lab.rs`, named at
    // each, with neutral applications and packages.

    const A: &str = "neutral.a";
    const ID: &str = "id-neutral.a";
    const STANDBY: &str = "neutral.test.standby";
    const SPENDING: &str = "neutral.test.spending";
    const STRAY: &str = "neutral.test.stray";
    /// A version above 2^53, which a double would not hold.
    const BIG: u64 = 9_007_199_254_740_993;

    fn editor() -> Context {
        Context { epoch: "owner".into(), instance_id: ID.into(), alias: A.into(), version: Some(7) }
    }

    fn envelope(code: &str, category: &str, values: Value) -> Value {
        json!({"schema_version": "actingcommand.outcome.v1", "code": code, "category": category, "values": values})
    }

    /// sb_l1: the bound application, its package, the one it may name and two it may not.
    fn listed_line() -> Value {
        json!({
            "config_version": 7,
            "instances": [{
                "instance_alias": A, "instance_id": ID, "standby_package": STANDBY,
                "idle_action": "return_home", "rests": true, "game_id": "neutral", "server_id": "test",
                "packages": [{"package_id": STANDBY, "title": {"en": "Rest", "zh-Hans": "歇着"}, "timeout_ms": 8000}],
                "unfit_total": 2
            }],
            "outcome": envelope("request_runtime_fact_snapshot_completed", "success", json!({}))
        })
    }

    #[test]
    fn the_rows_are_offered_from_the_revision_of_0_12_193() {
        assert!(!offered(None));
        assert!(!offered(Some(0)));
        assert!(!offered(Some(69)));
        assert!(offered(Some(70)));
        assert!(offered(Some(71)));
    }

    #[test]
    fn the_words_are_the_rows_with_the_application_and_the_version_written_exactly() {
        assert_eq!(read_words(ID, false).expect("words"), ["standby", ID]);
        assert_eq!(read_words(ID, true).expect("words"), ["standby", ID, "--all"]);
        let set = Change::Set { instance: ID.to_owned(), package: STANDBY.to_owned(), expected_version: Some(BIG) };
        assert_eq!(
            change_words(&set).expect("words"),
            ["standby", "set", ID, "--package", STANDBY, "--expected-version", "9007199254740993"]
        );
        let unversioned = Change::Set { instance: ID.to_owned(), package: STANDBY.to_owned(), expected_version: None };
        assert_eq!(change_words(&unversioned).expect("words"), ["standby", "set", ID, "--package", STANDBY]);
        let clear = Change::Clear { instance: ID.to_owned(), expected_version: Some(7) };
        assert_eq!(change_words(&clear).expect("words"), ["standby", "clear", ID, "--expected-version", "7"]);
        assert!(editor().permits(&clear));
        assert!(!editor().permits(&set));
        assert!(!editor().permits(&unversioned));
        assert!(!editor().permits(&Change::Clear { instance: "id-neutral.b".into(), expected_version: Some(7) }));
        // A value the Lab would read as an option, or as none, runs nothing.
        assert!(read_words("--all", false).is_err());
        assert!(read_words("", false).is_err());
        let odd = Change::Set { instance: ID.to_owned(), package: "--expected-version".to_owned(), expected_version: None };
        assert!(change_words(&odd).is_err());
        assert!(change_words(&Change::Clear { instance: String::new(), expected_version: None }).is_err());
    }

    #[test]
    fn the_read_says_the_package_in_effect_whether_it_rests_and_what_it_may_name() {
        // sb_l1, `standby`.
        let listed = read_listed(Some(0), Some(&listed_line()), ID).expect("listed");
        assert_eq!(listed.config_version, Some(7));
        let app = editor();
        assert!(app.matches(&listed));
        assert!(app.same_app(&Context { version: Some(8), ..app.clone() }));
        assert!(!app.same_app(&Context { epoch: "other".into(), ..app.clone() }));
        assert!(!app.same_app(&Context { alias: "renamed".into(), ..app.clone() }));
        assert!(!app.same_app(&Context { instance_id: "id-neutral.b".into(), ..app.clone() }));
        assert!(!Context { alias: "renamed".into(), ..app.clone() }.matches(&listed));
        assert!(!Context { instance_id: "id-neutral.b".into(), ..app.clone() }.matches(&listed));
        assert!(!Context { version: Some(8), ..app.clone() }.matches(&listed));
        // Reopening the same editor, even on the same Runtime, never revives a pending request.
        let old = Arc::new(app.clone());
        let pending = Arc::downgrade(&old);
        assert!(selected(&pending).is_ok());
        drop(old);
        let reopened = Arc::new(app);
        assert!(matches!(selected(&pending), Err(NotRun::Context(_))));
        assert!(selected(&Arc::downgrade(&reopened)).is_ok());
        assert!(listed.warnings.is_empty());
        let application = &listed.application;
        assert_eq!(application.instance_alias, A);
        assert_eq!(application.standby_package.as_deref(), Some(STANDBY));
        assert_eq!((application.idle_action.as_str(), application.rests), ("return_home", true));
        assert_eq!((application.game_id.as_deref(), application.server_id.as_deref()), (Some("neutral"), Some("test")));
        assert_eq!(application.unfit_total, 2);
        assert_eq!(application.unfit, None, "not asked with --all");
        assert!(!application.set_changes_action());
        let package = application.package(STANDBY).expect("listed");
        assert_eq!(package.timeout_ms, Some(8000));
        assert_eq!(package.title_in(Tongue::En), "Rest");
        assert_eq!(package.title_in(Tongue::ZhHans), "歇着");
        // A title in one language alone is the other's too; no title, its id.
        let english = Package { package_id: STANDBY.to_owned(), title: vec![("en".to_owned(), "Rest".to_owned())], timeout_ms: None };
        assert_eq!(english.title_in(Tongue::ZhHans), "Rest");
        let untitled = Package { package_id: STANDBY.to_owned(), title: Vec::new(), timeout_ms: None };
        assert_eq!(untitled.title_in(Tongue::En), STANDBY);

        // With --all: those it may not name, each with its rule and what the rule names.
        let mut all = listed_line();
        all["instances"][0]["unfit"] = json!([
            {"package_id": SPENDING, "timeout_ms": 8000, "standby_problem": "designated_operation"},
            {"package_id": STRAY, "timeout_ms": 8000, "standby_problem": "end_page_unlisted", "page_id": "lost"}
        ]);
        let unfit = read_listed(Some(0), Some(&all), ID).expect("listed").application.unfit.expect("asked");
        assert_eq!(unfit.len(), 2);
        assert_eq!((unfit[0].problem.as_str(), unfit[0].page_id.as_deref()), ("designated_operation", None));
        assert_eq!((unfit[1].problem.as_str(), unfit[1].page_id.as_deref()), ("end_page_unlisted", Some("lost")));

        // One bound to no game, under an action that never rests: no packages, and why.
        let mut unbound = listed_line();
        unbound["instances"][0] = json!({
            "instance_alias": A, "instance_id": ID, "standby_package": null, "idle_action": "close_app",
            "rests": false, "packages_problem": "game_unknown", "packages": [], "unfit_total": 0
        });
        let application = read_listed(Some(0), Some(&unbound), ID).expect("listed").application;
        assert_eq!(application.standby_package, None);
        assert_eq!(application.packages_problem.as_deref(), Some("game_unknown"));
        assert!(application.packages.is_empty() && application.set_changes_action() && !application.rests);
        for action in ["none", "close_app", "stop_emulator"] {
            let application = Application { idle_action: action.to_owned(), ..application.clone() };
            assert!(application.set_changes_action(), "{action}");
        }
        for action in ["auto", "return_home", "later"] {
            let application = Application { idle_action: action.to_owned(), ..application.clone() };
            assert!(!application.set_changes_action(), "{action}");
        }
    }

    #[test]
    fn a_version_above_two_to_the_fifty_third_is_read_exactly() {
        let text = listed_line().to_string().replace("\"config_version\":7", &format!("\"config_version\":{BIG}"));
        assert!(text.contains("9007199254740993"), "{text}");
        let line: Value = serde_json::from_str(&text).expect("JSON");
        let listed = read_listed(Some(0), Some(&line), ID).expect("listed");
        assert_eq!(listed.config_version, Some(BIG));
        assert_ne!(listed.config_version, Some(BIG - 1));
        let words = change_words(&Change::Clear { instance: ID.to_owned(), expected_version: listed.config_version }).expect("words");
        assert_eq!(words.last().map(String::as_str), Some("9007199254740993"));
        // A version that is no whole number is not known.
        let mut odd = listed_line();
        odd["config_version"] = json!(7.5);
        assert!(matches!(read_listed(Some(0), Some(&odd), ID), Err(NotAnswered::Unknown(_))));
        // A Runtime that fills none: none sent back.
        let mut none = listed_line();
        none.as_object_mut().expect("an answer").remove("config_version");
        assert_eq!(read_listed(Some(0), Some(&none), ID).expect("listed").config_version, None);
        let unverified = Context { version: None, ..editor() };
        assert!(!unverified.matches(&read_listed(Some(0), Some(&none), ID).expect("listed")));
    }

    #[test]
    fn a_read_refused_lacking_or_of_another_application_is_never_an_empty_list() {
        let refused = json!({"outcome": envelope("instance_unknown", "error", json!({"instance_selector": ID}))});
        match read_listed(Some(1), Some(&refused), ID) {
            Err(NotAnswered::Refused { code, outcome, .. }) => {
                assert_eq!(code, "instance_unknown");
                assert!(outcome.contains(ID), "{outcome}");
            }
            other => panic!("refused: {other:?}"),
        }
        for (pointer, value) in [
            ("/instances", Value::Null),
            ("/instances/0/packages", Value::Null),
            ("/instances/0/unfit_total", json!("two")),
            ("/instances/0/rests", Value::Null),
            ("/instances/0/packages/0/title", json!("Rest")),
            ("/instances/0/packages/0/timeout_ms", json!(-1)),
        ] {
            let mut line = listed_line();
            *line.pointer_mut(pointer).expect(pointer) = value;
            match read_listed(Some(0), Some(&line), ID) {
                Err(NotAnswered::Unknown(why)) => assert!(why.contains("lacks"), "{pointer}: {why}"),
                other => panic!("{pointer}: {other:?}"),
            }
        }
        let mut no_package = listed_line();
        no_package["instances"][0].as_object_mut().expect("a row").remove("standby_package");
        assert!(matches!(read_listed(Some(0), Some(&no_package), ID), Err(NotAnswered::Unknown(_))));
        // The row of another application: not known, never this one without packages.
        assert!(matches!(read_listed(Some(0), Some(&listed_line()), "id-neutral.b"), Err(NotAnswered::Unknown(_))));
        let mut duplicate = listed_line();
        let row = duplicate["instances"][0].clone();
        duplicate["instances"].as_array_mut().unwrap().push(row);
        assert!(matches!(read_listed(Some(0), Some(&duplicate), ID), Err(NotAnswered::Unknown(_))));
        // No line, an exit that does not go with the outcome.
        assert!(matches!(read_listed(Some(0), None, ID), Err(NotAnswered::Unknown(_))));
        assert!(matches!(read_listed(Some(1), Some(&listed_line()), ID), Err(NotAnswered::Unknown(_))));
        assert!(matches!(read_listed(Some(0), Some(&refused), ID), Err(NotAnswered::Unknown(_))));
        // The files and packages that did not read are warnings, the rest answered.
        let mut warned = listed_line();
        warned["warnings"] = json!([{"outcome": envelope("package_invalid", "error", json!({"path": "packages/neutral/x"}))}]);
        let listed = read_listed(Some(0), Some(&warned), ID).expect("listed");
        assert!(listed.warnings[0].contains("package_invalid"), "{:?}", listed.warnings);
    }

    /// sb_l2: the answer of a set over `before`, which became `after`.
    fn set_line(before: &str, after: &str) -> Value {
        let package_key = format!("instance.{ID}.idle.standby_package");
        let action_key = format!("instance.{ID}.idle.action");
        let mut changes = vec![json!({"key": package_key, "from": null, "to": STANDBY})];
        if before != after {
            changes.push(json!({"key": action_key, "from": before, "to": after}));
        }
        json!({
            "instance_alias": A, "instance_id": ID, "standby_package": STANDBY, "idle_action": after,
            "rests": true, "changes": changes, "config_version": BIG,
            "outcome": envelope("request_configure_settings_completed", "success", json!({}))
        })
    }

    #[test]
    fn a_change_says_each_key_it_wrote_what_it_was_and_is() {
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&set_line("close_app", "return_home"))) else {
            panic!("changed");
        };
        assert_eq!(
            changed.changes,
            [
                KeyChange { key: ChangedKey::Package, from: None, to: Some(STANDBY.to_owned()) },
                KeyChange { key: ChangedKey::Action, from: Some("close_app".to_owned()), to: Some("return_home".to_owned()) },
            ]
        );
        assert_eq!((changed.standby_package.as_deref(), changed.idle_action.as_str(), changed.rests), (Some(STANDBY), "return_home", true));
        assert_eq!(changed.config_version, Some(BIG));
        let set = Change::Set { instance: ID.into(), expected_version: Some(7), package: STANDBY.into() };
        let check = |changed| editor().checked(&set, ChangeAnswer::Changed(changed));
        assert!(matches!(check(changed.clone()), ChangeAnswer::Changed(_)));
        for invalid in [
            Changed { instance_alias: "renamed".into(), ..changed.clone() },
            Changed { instance_id: "id-neutral.b".into(), ..changed.clone() },
            Changed { standby_package: Some(STRAY.into()), ..changed.clone() },
            Changed { config_version: Some(7), ..changed.clone() },
            Changed { config_version: None, ..changed },
        ] {
            assert!(matches!(check(invalid), ChangeAnswer::Unknown(_)));
        }
        // Under an action that rests, the package alone.
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&set_line("auto", "auto"))) else {
            panic!("changed");
        };
        assert_eq!(changed.changes.len(), 1);

        // sb_l3: a clear, the package the file names in effect again.
        let clear = json!({
            "instance_alias": A, "instance_id": ID, "standby_package": "neutral.test.other", "idle_action": "close_app",
            "rests": false, "changes": [{"key": format!("instance.{ID}.idle.standby_package"), "from": STANDBY, "to": "neutral.test.other"}],
            "config_version": 8,
            "outcome": envelope("request_configure_settings_completed", "success", json!({}))
        });
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&clear)) else {
            panic!("changed");
        };
        assert_eq!(changed.standby_package.as_deref(), Some("neutral.test.other"));
        assert_eq!(changed.changes[0].from.as_deref(), Some(STANDBY));
        let reset = Change::Clear { instance: ID.into(), expected_version: Some(7) };
        assert!(editor().confirms(&reset, &changed));
        // A key of another application or setting: as written.
        let mut other = clear.clone();
        other["changes"][0]["key"] = json!("instance.id-neutral.b.idle.standby_package");
        let ChangeAnswer::Changed(changed) = read_change(Some(0), Some(&other)) else {
            panic!("changed");
        };
        assert_eq!(changed.changes[0].key, ChangedKey::Other("instance.id-neutral.b.idle.standby_package".to_owned()));
        assert!(!editor().confirms(&reset, &changed));
        // Without its changes, or a change of another shape: not known.
        let mut lacking = clear.clone();
        lacking.as_object_mut().expect("an answer").remove("changes");
        assert!(matches!(read_change(Some(0), Some(&lacking)), ChangeAnswer::Unknown(_)));
        let mut odd = clear;
        odd["changes"][0]["to"] = json!(7);
        assert!(matches!(read_change(Some(0), Some(&odd)), ChangeAnswer::Unknown(_)));
        assert!(matches!(read_change(Some(0), None), ChangeAnswer::Unknown(_)));
        assert!(matches!(read_change(Some(1), Some(&set_line("none", "return_home"))), ChangeAnswer::Unknown(_)));
    }

    #[test]
    fn a_refusal_says_the_rule_the_package_breaks_a_version_that_moved_or_its_code() {
        let denied = |code: &str, mut values: Value| {
            values["runtime_code"] = json!("invalid_request");
            values["host_halted"] = json!(false);
            let outcome = envelope(code, "error", values);
            json!({"outcome": outcome, "receipt": {
                "schema_version": "actingcommand.runtime.receipt.v2",
                "request_id": "request_0000000000000001000000000000002a",
                "correlation_id": "correlation_0000000000000001000000000000002b",
                "state": "denied", "outcome": outcome
            }})
        };
        // sb_l2's refused package, as the Runtime writes it (runtime-host gate_526_standby.rs sb_c2).
        let unfit = denied("config_value_invalid", json!({
            "config_key": format!("instance.{ID}.idle.standby_package"),
            "config_value_problem": "standby_package_unfit",
            "standby_problem": "end_page_unlisted", "page_id": "lost", "blocking_package_id": SPENDING
        }));
        match read_change(Some(1), Some(&unfit)) {
            ChangeAnswer::Unfit { problem, page_id, pool_id, blocking_package_id, outcome } => {
                assert_eq!(problem.as_deref(), Some("end_page_unlisted"));
                assert_eq!((page_id.as_deref(), pool_id, blocking_package_id.as_deref()), (Some("lost"), None, Some(SPENDING)));
                assert!(outcome.contains("standby_package_unfit"), "{outcome}");
            }
            other => panic!("unfit: {other:?}"),
        }
        // Another value that does not do is any other refusal.
        let range = denied("config_value_invalid", json!({"config_value_problem": "out_of_range"}));
        assert!(matches!(read_change(Some(1), Some(&range)), ChangeAnswer::Refused { code, .. } if code == "config_value_invalid"));
        // Settings at another version: nothing changed.
        let moved = denied("fact_observation_version_conflict", json!({"current_version": BIG}));
        assert!(matches!(read_change(Some(1), Some(&moved)), ChangeAnswer::VersionMoved { current: Some(BIG), .. }));
        // The client can fail *after* sending. Even a full Lab outcome is not a denial.
        for code in ["runtime_receipt_read_failed", "runtime_receipt_timeout", "runtime_result_unexpected",
            "runtime_unavailable", "config_value_invalid", "fact_observation_version_conflict"] {
            let lost = json!({"outcome": envelope(code, "error", json!({})), "message": "unconfirmed"});
            assert!(matches!(read_change(Some(1), Some(&lost)), ChangeAnswer::Unknown(why)
                if why.contains(code) && why.contains("unconfirmed")));
        }
        let mut failed = unfit.clone();
        failed["receipt"]["state"] = json!("failed");
        assert!(matches!(read_change(Some(1), Some(&failed)), ChangeAnswer::Unknown(_)));
        failed["receipt"] = json!({"state": "denied"});
        assert!(matches!(read_change(Some(1), Some(&failed)), ChangeAnswer::Unknown(_)));
        let mut mismatch = moved;
        mismatch["receipt"] = unfit["receipt"].clone();
        assert!(matches!(read_change(Some(1), Some(&mismatch)), ChangeAnswer::Unknown(why)
            if why.contains("fact_observation_version_conflict")));
    }
}
