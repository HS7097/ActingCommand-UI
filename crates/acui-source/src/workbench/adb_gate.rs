// SPDX-License-Identifier: GPL-3.0-only
//! The adb gate the Runtime keeps (Runtime 0.12.197, `actingd-config` 76), as the console reads it
//! and words it; nothing here names a wire type outside this crate.
//!
//! - **How it stands and whom it refused** is the runtime fact `provider.adb_gate` (Runtime 85472454
//!   `contracts/runtime-fact-store.md:878-910`): a record list, its first row how the gate stands
//!   (`answers`, `server_port`, `stand` always; while it answers also `mode`, `allowed_programs`,
//!   `server`, `server_started`, `began_at_unix_ms`, the counts and their times), each row after it a
//!   program refused for a reason, 20 at most (`program`, `sha256`, `refusal`, `request`, the first
//!   and last refusal's times, `refused_requests`). No record while the adb server is on adb's own
//!   port, 5037, which is the default: the Runtime then keeps no gate and records nothing of one
//!   (`contracts/runtime-config.md:2627-2629, 2770-2771`); an empty list where an earlier start
//!   recorded one. Read out of the same fact snapshot as the settings, by its key
//!   ([`read`]); a row that does not read makes the whole fact not read, said in the log. Since
//!   Runtime 0.12.198 (75bcaa34 `contracts/runtime-fact-store.md:893-911`) the first row also says
//!   what stands on other ports than adb's own that the gate left ([`LeftServers`]), whose server it
//!   ended last on another port ([`ClosedElsewhere`]) and the installation's own adb running on
//!   other ports ([`ProtectedElsewhere`]); a refused program of an external step's row, what it
//!   asked beyond the device it is lent.
//! - **Who a refusal was.** The record of a program's first refusal (`adb_gate_program_refused`, a
//!   warning) keeps in its public projection only its code, its level and the words `adb_gate_refusal`
//!   and `adb_request` (contract `outcome.rs:933-939`, `outcome/keys.rs:1176-1181`); who it was is
//!   read from the fact (`contracts/runtime-config.md:2776-2783`): [`whom`] picks the rows it can be.
//!   That warning is for everyone, and [`allow_way`] picks what lets such a program through, by its
//!   reason.
//! - **The two settings an instruction changes**, `adb_gate.mode` and `adb_gate.allow`
//!   (`contracts/runtime-config.md:2585-2587`): their changes are spelled here, the list checked by
//!   the Runtime's own parser before it goes ([`ConfigEdit::adb_gate_allow`]), and read the same way
//!   ([`allow_read`]). A mode or a list only an instruction set does not hold across a restart of the
//!   Runtime or an install: the gate goes by the file's then (`contracts/runtime-config.md:2653-2659`).

use std::collections::BTreeMap;

use actingcommand_contract::adb_child::DEFAULT_ADB_SERVER_PORT;
use actingcommand_contract::{
    ConfigSettingChange, FactScalar, FactValue, RuntimeFactRecord, RuntimeFactScope,
    ADB_GATE_FACT_KEY, MAX_CONFIG_SETTING_VALUE_BYTES,
};
use actingcommand_runtime_config::adb_gate::{self as gate_config, AllowedProgram, Mode};
use actingcommand_runtime_config::{scalar_json, ConfigFailure, ValueType};
use serde_json::{json, Map, Value};

use super::ConfigEdit;

/// The fact's key, which the settings' read asks for by its prefix.
pub(super) const FACT_KEY: &str = ADB_GATE_FACT_KEY;

/// adb's own port: while the adb server listens on it there is no gate.
pub const ADB_OWN_PORT: i64 = DEFAULT_ADB_SERVER_PORT as i64;

/// The words of `adb_gate_refusal` (Runtime 85472454 adb-gate-link `codes.rs:42-60`).
pub const REFUSAL_WHOLE_SERVER: &str = "whole_server";
pub const REFUSAL_NO_REQUEST: &str = "no_request";
pub const REFUSAL_OTHER_ADB: &str = "other_adb";
pub const REFUSAL_NO_PROTECTED_ADB: &str = "no_protected_adb";
pub const REFUSAL_THE_SERVER: &str = "the_server";
pub const REFUSAL_NOT_LISTED: &str = "not_listed";
pub const REFUSAL_UNTOLD: &str = "untold";
/// Runtime 0.12.198 (75bcaa34 adb-gate-link `codes.rs:72-77`): a program an external step started
/// asked for something else than the one device the step lends it; a program of such a step asked
/// while no Runtime says which device the step lends.
pub const REFUSAL_EXTERNAL_STEP: &str = "external_step";
pub const REFUSAL_EXTERNAL_STEP_UNTOLD: &str = "external_step_untold";

/// Two members both kinds of row have.
const REFUSED_REQUESTS: &str = "refused_requests";
const LAST_REFUSED_AT: &str = "last_refused_at_unix_ms";

/// One row of the record list.
type Row = BTreeMap<String, FactScalar>;

/// What the snapshot says of the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateRead {
    /// No record of the fact: the Runtime keeps no gate (the adb server is on adb's own port), or
    /// it has recorded nothing of one yet.
    NoRecord,
    /// An empty list: an earlier start recorded a gate, and this one keeps none.
    NoneKept,
    Read(GateFact),
    /// It does not read: why, for the log.
    Unread(String),
}

/// How the gate stands, and whom it refused last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateFact {
    pub stands: GateStands,
    /// The last one refused first.
    pub refused: Vec<RefusedProgram>,
}

/// The fact's first row. Each member but the first three only while the gate answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateStands {
    /// Whether the gate answers its channel.
    pub answers: bool,
    /// The port the real adb server listens on.
    pub server_port: i64,
    /// Who has adb's own port.
    pub stand: Place,
    /// `enforce`, `observe` or `off`, as written.
    pub mode: Option<String>,
    /// How many programs are on its list.
    pub allowed_programs: Option<i64>,
    /// The real adb server on its port.
    pub server: Option<Place>,
    /// Whether this gate started that server; it found it there otherwise.
    pub server_started: Option<bool>,
    pub began_at_unix_ms: Option<u64>,
    /// Since it began: how many programs and how many requests it refused, and when last.
    pub refused_programs: Option<i64>,
    pub refused_requests: Option<i64>,
    pub last_refused_at_unix_ms: Option<u64>,
    /// The gate judged requests its full table has no row for, so the counts may be more than
    /// they say. Absent is false.
    pub counts_incomplete: bool,
    /// How many other adb servers it ended, and when last: on adb's own port, and since Runtime
    /// 0.12.198 other programs' on other ports too.
    pub closed_servers: Option<i64>,
    pub last_closed_at_unix_ms: Option<u64>,
    /// Runtime 0.12.198: what stands on other ports than adb's own that the gate left. Absent from
    /// a Runtime before it.
    pub left: Option<LeftServers>,
    /// Runtime 0.12.198, only where there is one: the program whose adb server the gate ended last
    /// on another port than adb's own.
    pub closed_elsewhere: Option<ClosedElsewhere>,
    /// Runtime 0.12.198, only where there is one: servers of the installation's own adb on other
    /// ports than the configured one, which nothing ends.
    pub protected_elsewhere: Option<ProtectedElsewhere>,
}

/// Runtime 0.12.198 (`left_servers`, 75bcaa34 `contracts/runtime-fact-store.md:893-897`): how many
/// adb servers of other programs, or what may be one, stand on other ports than adb's own that the
/// gate did not end; of one of them, another program's for sure first, why it was left (a word of
/// `adb_gate_trouble`: `elsewhere_close_refused`, `elsewhere_untold`), the full path of its program
/// and its port, each absent where it is not known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftServers {
    pub count: i64,
    pub trouble: Option<String>,
    pub program: Option<String>,
    pub port: Option<i64>,
}

/// Runtime 0.12.198 (`closed_elsewhere_*`, `contracts/runtime-fact-store.md:898-901`): of the
/// program whose adb server the gate ended last on another port than adb's own, the full path of
/// its adb, how many of its servers it ended there since it began, and the last one's port and
/// time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedElsewhere {
    pub program: Option<String>,
    pub servers: Option<i64>,
    pub port: Option<i64>,
    pub at_unix_ms: Option<u64>,
}

/// Runtime 0.12.198 (`protected_elsewhere*`, `contracts/runtime-fact-store.md:901-903`): how many
/// servers of the installation's own adb run on other ports than the configured one, which nothing
/// ends, and the port and process of one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedElsewhere {
    pub count: i64,
    pub port: Option<i64>,
    pub process_id: Option<i64>,
}

/// Who has one of the gate's places, adb's own port (`stand`) or the server's (`server`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The gate there (`stand`), or the real server (`server`), with its process where known.
    Held { process_id: Option<i64> },
    Pending,
    /// Something keeps it, a word of `adb_gate_trouble`, and the process in the way where known.
    Trouble { trouble: Option<String>, process_id: Option<i64> },
    /// A word this console has no name for, as written.
    Other(String),
}

/// One program the gate refused for one reason since it began.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedProgram {
    /// Its full path where it lay the last time; absent where it could not be told.
    pub program: Option<String>,
    /// `sha256:` and 64 digits, as `adb_gate.allow` takes it; absent where it could not be told.
    pub sha256: Option<String>,
    /// A word of `adb_gate_refusal`.
    pub refusal: String,
    /// What it asked the last time, a word of `adb_request`.
    pub request: Option<String>,
    /// Runtime 0.12.198: of a program an external step started, what it asked beyond the one
    /// device the step lends it, a word of `adb_refusal` (`contracts/runtime-fact-store.md:909-910`).
    pub beyond_lent: Option<String>,
    pub first_refused_at_unix_ms: Option<u64>,
    pub last_refused_at_unix_ms: Option<u64>,
    /// How often.
    pub refused_requests: Option<i64>,
}

/// The fact in `records`, the snapshot's runtime facts.
pub(super) fn read(records: &[RuntimeFactRecord]) -> GateRead {
    let found = records
        .iter()
        .find(|record| record.scope == RuntimeFactScope::Runtime && record.key == FACT_KEY);
    let Some(record) = found else {
        return GateRead::NoRecord;
    };
    let FactValue::RecordList(rows) = &record.value else {
        return GateRead::Unread(format!("{FACT_KEY} is no list of rows"));
    };
    let Some((first, rest)) = rows.split_first() else {
        return GateRead::NoneKept;
    };
    let stands = match stands_of(first) {
        Ok(stands) => stands,
        Err(why) => return GateRead::Unread(format!("{FACT_KEY}, its first row: {why}")),
    };
    let mut refused = Vec::new();
    for (index, row) in rest.iter().enumerate() {
        match refused_of(row) {
            Ok(program) => refused.push(program),
            Err(why) => {
                return GateRead::Unread(format!("{FACT_KEY}, row {}: {why}", index + 2));
            }
        }
    }
    GateRead::Read(GateFact { stands, refused })
}

fn stands_of(row: &Row) -> Result<GateStands, String> {
    Ok(GateStands {
        answers: required(flag(row, "answers"), "answers")?,
        server_port: required(number(row, "server_port"), "server_port")?,
        stand: required(place(row, "stand"), "stand")?,
        mode: text(row, "mode")?,
        allowed_programs: number(row, "allowed_programs")?,
        server: place(row, "server")?,
        server_started: flag(row, "server_started")?,
        began_at_unix_ms: time(row, "began_at_unix_ms")?,
        refused_programs: number(row, "refused_programs")?,
        refused_requests: number(row, REFUSED_REQUESTS)?,
        last_refused_at_unix_ms: time(row, LAST_REFUSED_AT)?,
        counts_incomplete: flag(row, "counts_incomplete")?.unwrap_or(false),
        closed_servers: number(row, "closed_servers")?,
        last_closed_at_unix_ms: time(row, "last_closed_at_unix_ms")?,
        left: left_of(row)?,
        closed_elsewhere: closed_elsewhere_of(row)?,
        protected_elsewhere: protected_elsewhere_of(row)?,
    })
}

/// Runtime 0.12.198: `left_servers` and the left one it names, as the runtime host writes them
/// (`standing_row`, runtime-host `host/adb_gate.rs:974-1070` at 75bcaa34); none without the count.
fn left_of(row: &Row) -> Result<Option<LeftServers>, String> {
    let Some(count) = number(row, "left_servers")? else {
        return Ok(None);
    };
    Ok(Some(LeftServers {
        count,
        trouble: text(row, "left_server_trouble")?,
        program: text(row, "left_server_program")?,
        port: number(row, "left_server_port")?,
    }))
}

/// Runtime 0.12.198: the `closed_elsewhere_` members, none where the row has none of them.
fn closed_elsewhere_of(row: &Row) -> Result<Option<ClosedElsewhere>, String> {
    let closed = ClosedElsewhere {
        program: text(row, "closed_elsewhere_program")?,
        servers: number(row, "closed_elsewhere_servers")?,
        port: number(row, "closed_elsewhere_port")?,
        at_unix_ms: time(row, "closed_elsewhere_at_unix_ms")?,
    };
    let none = closed.program.is_none()
        && closed.servers.is_none()
        && closed.port.is_none()
        && closed.at_unix_ms.is_none();
    Ok((!none).then_some(closed))
}

/// Runtime 0.12.198: `protected_elsewhere` and the one it names; none without the count.
fn protected_elsewhere_of(row: &Row) -> Result<Option<ProtectedElsewhere>, String> {
    let Some(count) = number(row, "protected_elsewhere")? else {
        return Ok(None);
    };
    Ok(Some(ProtectedElsewhere {
        count,
        port: number(row, "protected_elsewhere_port")?,
        process_id: number(row, "protected_elsewhere_process_id")?,
    }))
}

fn refused_of(row: &Row) -> Result<RefusedProgram, String> {
    Ok(RefusedProgram {
        program: text(row, "program")?,
        sha256: text(row, "sha256")?,
        refusal: required(text(row, "refusal"), "refusal")?,
        request: text(row, "request")?,
        beyond_lent: text(row, "adb_refusal")?,
        first_refused_at_unix_ms: time(row, "first_refused_at_unix_ms")?,
        last_refused_at_unix_ms: time(row, LAST_REFUSED_AT)?,
        refused_requests: number(row, REFUSED_REQUESTS)?,
    })
}

fn required<T>(found: Result<Option<T>, String>, name: &str) -> Result<T, String> {
    found?.ok_or_else(|| format!("{name} is missing"))
}

fn flag(row: &Row, name: &str) -> Result<Option<bool>, String> {
    match row.get(name) {
        None => Ok(None),
        Some(FactScalar::Boolean(on)) => Ok(Some(*on)),
        Some(other) => Err(format!("{name} is no boolean: {other:?}")),
    }
}

fn number(row: &Row, name: &str) -> Result<Option<i64>, String> {
    match row.get(name) {
        None => Ok(None),
        Some(FactScalar::Integer(number)) => Ok(Some(*number)),
        Some(other) => Err(format!("{name} is no integer: {other:?}")),
    }
}

fn time(row: &Row, name: &str) -> Result<Option<u64>, String> {
    match row.get(name) {
        None => Ok(None),
        Some(FactScalar::TimestampMs(ms)) => Ok(Some(*ms)),
        Some(other) => Err(format!("{name} is no time: {other:?}")),
    }
}

fn text(row: &Row, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        None => Ok(None),
        Some(FactScalar::String(text)) => Ok(Some(text.clone())),
        Some(other) => Err(format!("{name} is no text: {other:?}")),
    }
}

/// A place as the gate's own answer words it: `held`, `pending`, or `trouble` with
/// `<name>_trouble`; `<name>_process_id` where one is known.
fn place(row: &Row, name: &str) -> Result<Option<Place>, String> {
    let Some(word) = text(row, name)? else {
        return Ok(None);
    };
    let process_id = number(row, &format!("{name}_process_id"))?;
    Ok(Some(match word.as_str() {
        "held" => Place::Held { process_id },
        "pending" => Place::Pending,
        "trouble" => {
            Place::Trouble { trouble: text(row, &format!("{name}_trouble"))?, process_id }
        }
        _ => Place::Other(word.clone()),
    }))
}

/// How the gate stands, as the settings page says it: by the fact, and while there is none, by
/// the port the adb server is configured on, `server_port` (`None` where that does not read).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing<'a> {
    /// The adb server is on adb's own port: there is no gate, and nothing of one is recorded.
    OwnPort,
    /// The port is another, `port`, and the Runtime has recorded nothing of a gate yet.
    NoneYet { port: i64 },
    /// Nothing recorded, and the port is not known.
    NoGate,
    /// The fact does not read.
    Unread,
    /// The gate does not answer: what keeps it, in its first row.
    Silent(&'a GateStands),
    Answers(&'a GateFact),
}

pub fn standing(read: &GateRead, server_port: Option<i64>) -> Standing<'_> {
    match read {
        GateRead::NoRecord | GateRead::NoneKept => match server_port {
            Some(ADB_OWN_PORT) => Standing::OwnPort,
            Some(port) => Standing::NoneYet { port },
            None => Standing::NoGate,
        },
        GateRead::Unread(_) => Standing::Unread,
        GateRead::Read(fact) if !fact.stands.answers => Standing::Silent(&fact.stands),
        GateRead::Read(fact) => Standing::Answers(fact),
    }
}

/// Who the record of a program's first refusal for `refusal` was, recorded at
/// `recorded_at_unix_ms`: the rows of the fact as `read` has it now that may be it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whom {
    /// No snapshot of the gate is at hand.
    NotRead,
    /// The snapshot says no gate is kept now, so it lists nobody.
    NoGate,
    /// The fact does not read.
    Unread,
    /// None of the programs it lists now was refused so by then: it lists the last 20 since it
    /// began, and a gate started anew begins again.
    NotAmong,
    One(RefusedProgram),
    /// More than one program was refused for that reason by then.
    Several(Vec<RefusedProgram>),
}

/// The rows of `read` that may be the program a record of `adb_gate_program_refused` names: of
/// its reason (any, when the record names none), and first refused no later than the record was
/// written. The gate keeps what it refused until a Runtime recorded it, so the program's row was
/// there first; a row of a gate started since, first refused after the record, is another
/// refusal (`contracts/runtime-config.md:2799-2801`).
pub fn whom(read: Option<&GateRead>, refusal: Option<&str>, recorded_at_unix_ms: u64) -> Whom {
    let fact = match read {
        None => return Whom::NotRead,
        Some(GateRead::NoRecord | GateRead::NoneKept) => return Whom::NoGate,
        Some(GateRead::Unread(_)) => return Whom::Unread,
        Some(GateRead::Read(fact)) => fact,
    };
    let mut found: Vec<RefusedProgram> = fact
        .refused
        .iter()
        .filter(|row| {
            refusal.map_or(true, |refusal| row.refusal == refusal)
                && row.first_refused_at_unix_ms.map_or(true, |first| first <= recorded_at_unix_ms)
        })
        .cloned()
        .collect();
    match found.len() {
        0 => Whom::NotAmong,
        1 => Whom::One(found.remove(0)),
        _ => Whom::Several(found),
    }
}

/// What lets a refused program through, by its reason (`adb_gate_program_refused`'s handling,
/// Runtime 85472454 `contracts/outcome-codes/adb-gate-link.json`; `contracts/runtime-config.md:
/// 2776-2783, 2730-2742`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowWay {
    /// `other_adb`: an adb that is not the installation's asked. Have the program use the
    /// installation's own adb, which the gate passes whatever program started it.
    UseProtectedAdb,
    /// `not_listed`: a program that is no adb spoke to the port. An entry in `adb_gate.allow`
    /// lets it through; the settings page has it among the developer settings, which show once
    /// the developer declaration is made (`unlocked`).
    AddToList { unlocked: bool },
    /// `no_protected_adb`: the installation's adb is gone or changed, so no adb passes. Install the
    /// Tools of this build again.
    ReinstallTools,
    /// `whole_server`: it asked to end or clear the server every device is reached through,
    /// which nothing lets through.
    Never,
    /// `the_server`, `untold`: nothing to do, unless a program meant to pass does not.
    NothingToDo,
    /// `external_step` (Runtime 0.12.198): a program an external step started asked for something
    /// else than the one device the step lends it. Nothing lets that through, the installation's
    /// adb included: where its work needs it, the program or its adapter is to change (75bcaa34
    /// `contracts/outcome-codes/adb-gate-link.json`, `adb_gate_program_refused`'s handling).
    ChangeTheStep,
    /// `external_step_untold` (Runtime 0.12.198): such a program asked while no Runtime told the gate
    /// which device its step lends; the records of the gate not standing and of the step it was not
    /// told of, of the same time, say why. The Runtime tells a gate that comes back within a second.
    StepUntold,
    /// `no_request`, a word this console has no way for, or none: no advice; the gate's own log has
    /// more.
    NoAdvice,
}

/// The way for a refusal of `refusal`, the developer declaration made or not (`developer`).
pub fn allow_way(refusal: Option<&str>, developer: bool) -> AllowWay {
    match refusal {
        Some(REFUSAL_OTHER_ADB) => AllowWay::UseProtectedAdb,
        Some(REFUSAL_NOT_LISTED) => AllowWay::AddToList { unlocked: developer },
        Some(REFUSAL_NO_PROTECTED_ADB) => AllowWay::ReinstallTools,
        Some(REFUSAL_WHOLE_SERVER) => AllowWay::Never,
        Some(REFUSAL_THE_SERVER | REFUSAL_UNTOLD) => AllowWay::NothingToDo,
        Some(REFUSAL_EXTERNAL_STEP) => AllowWay::ChangeTheStep,
        Some(REFUSAL_EXTERNAL_STEP_UNTOLD) => AllowWay::StepUntold,
        Some(_) | None => AllowWay::NoAdvice,
    }
}

/// `adb_gate.mode`'s three words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateMode {
    /// Refuses who does not pass.
    Enforce,
    /// Lets everyone through and counts who would be refused.
    Observe,
    /// Lets everyone through, counts none and ends no other adb server: the gate switched off.
    Off,
}

impl GateMode {
    pub const ALL: [Self; 3] = [Self::Enforce, Self::Observe, Self::Off];

    fn mode(self) -> Mode {
        match self {
            Self::Enforce => Mode::Enforce,
            Self::Observe => Mode::Observe,
            Self::Off => Mode::Off,
        }
    }

    /// Its word, as the Runtime's own crate spells it.
    pub fn word(self) -> &'static str {
        self.mode().word()
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.word() == word)
    }

    /// Whether it loosens the gate, which then lets other programs' adb take this computer's adb:
    /// `observe` lets every request through, `off` that and every other adb server. The settings
    /// page sets those two by a long press only, as the console's other consequential presses;
    /// `enforce` by one press.
    pub fn loosens(self) -> bool {
        match self {
            Self::Enforce => false,
            Self::Observe | Self::Off => true,
        }
    }
}

/// One program `adb_gate.allow` lets through: its full path, and its file's SHA-256 in 64
/// lowercase hexadecimal digits, without `sha256:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowEntry {
    pub program: String,
    pub sha256: String,
}

impl AllowEntry {
    fn of(allowed: AllowedProgram) -> Self {
        Self { program: allowed.program.to_string_lossy().into_owned(), sha256: allowed.sha256 }
    }
}

/// What a snapshot's row of `adb_gate.allow` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowRead {
    Read(Vec<AllowEntry>),
    /// The Runtime's own parser does not take it: why, for the log.
    Unread(String),
}

/// The row's value, read by the Runtime's own parser.
pub(super) fn allow_read(value: &FactScalar) -> AllowRead {
    let Some(list) = scalar_json(ValueType::List, value) else {
        return AllowRead::Unread(format!("{} is no list: {value:?}", gate_config::ALLOW));
    };
    match checked(list) {
        Ok(entries) => AllowRead::Read(entries),
        Err(why) => AllowRead::Unread(why),
    }
}

/// `list` as the Runtime's own parser takes it from a configuration file (`adb_gate::of_file`):
/// every entry checked, a digest with `sha256:` before it the same digest.
fn checked(list: Value) -> Result<Vec<AllowEntry>, String> {
    let member = gate_config::ALLOW.trim_start_matches("adb_gate.");
    let mut section = Map::new();
    section.insert(member.to_owned(), list);
    let mut file = Map::new();
    file.insert(gate_config::SECTION.to_owned(), Value::Object(section));
    let config = gate_config::of_file(&Value::Object(file)).map_err(|failure| failure_line(&failure))?;
    Ok(config.rules.allow.into_iter().map(AllowEntry::of).collect())
}

/// What the Runtime's parser refused: the key, the code and the problem. For the log only.
fn failure_line(failure: &ConfigFailure) -> String {
    let mut line = format!(
        "{} does not pass the Runtime's own check: {}",
        failure.config_key(),
        failure.failure_code().as_str(),
    );
    if let Some(problem) = failure.problem() {
        line.push_str(&format!(" ({})", problem.as_str()));
    }
    line
}

fn list_json(list: &[AllowEntry]) -> Value {
    Value::Array(
        list.iter()
            .map(|entry| json!({"program": entry.program, "sha256": entry.sha256}))
            .collect(),
    )
}

/// The entry of `adb_gate.allow` that lets the program of `refused` through, just as its row
/// writes it (`contracts/runtime-fact-store.md:894-898`): only of a program refused for not being
/// on the list, whose path and digest the gate could tell, and as the Runtime's own check takes
/// it. `None` for any other: an adb never passes by the list.
pub fn entry_of(refused: &RefusedProgram) -> Option<AllowEntry> {
    if refused.refusal != REFUSAL_NOT_LISTED {
        return None;
    }
    let (Some(program), Some(sha256)) = (&refused.program, &refused.sha256) else {
        return None;
    };
    let one = Value::Array(vec![json!({"program": program, "sha256": sha256})]);
    checked(one).ok()?.into_iter().next()
}

/// Whether `entry` is on `list`: the same path, written in either case, with the same digest.
pub fn listed(list: &[AllowEntry], entry: &AllowEntry) -> bool {
    list.iter().any(|on| same_place(&on.program, &entry.program) && on.sha256 == entry.sha256)
}

/// `list` with `entry` on it: an entry of the same path with another digest, the program before
/// an update, gives way to it, since one path may be listed only once. `None` when it is on the
/// list already.
pub fn with_added(list: &[AllowEntry], entry: &AllowEntry) -> Option<Vec<AllowEntry>> {
    if listed(list, entry) {
        return None;
    }
    let mut added: Vec<AllowEntry> =
        list.iter().filter(|on| !same_place(&on.program, &entry.program)).cloned().collect();
    added.push(entry.clone());
    Some(added)
}

/// `list` without its entry at `index`; `None` when it has none there.
pub fn without(list: &[AllowEntry], index: usize) -> Option<Vec<AllowEntry>> {
    (index < list.len()).then(|| {
        let mut rest = list.to_vec();
        rest.remove(index);
        rest
    })
}

/// Two spellings of one path, as the Runtime's parser tells them (`adb_gate.rs`, `allow`).
fn same_place(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

/// Why a list was not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowNotSent {
    /// The Runtime's parser does not take it as made: why, for the log.
    NotTaken(String),
    /// It is longer than one value may be.
    TooBig,
}

impl ConfigEdit {
    /// `adb_gate.mode` as an online value.
    pub fn adb_gate_mode(mode: GateMode) -> Self {
        Self(vec![ConfigSettingChange {
            key: gate_config::MODE.to_owned(),
            value: Some(mode.word().into()),
        }])
    }

    /// The same back to the configuration file's, or to the default, `enforce`.
    pub fn adb_gate_mode_back_to_file() -> Self {
        Self(vec![ConfigSettingChange { key: gate_config::MODE.to_owned(), value: None }])
    }

    /// `adb_gate.allow` as `list` has it, an online value: only when the Runtime's parser takes it
    /// back as made and it is no longer than one value may be.
    pub fn adb_gate_allow(list: &[AllowEntry]) -> Result<Self, AllowNotSent> {
        let value = list_json(list);
        match checked(value.clone()) {
            Ok(read) if read == list => {}
            Ok(_) => {
                let why = format!("{} reads back as other entries than were made", gate_config::ALLOW);
                return Err(AllowNotSent::NotTaken(why));
            }
            Err(why) => return Err(AllowNotSent::NotTaken(why)),
        }
        // The contract's bound is on the value written out compactly, as `Display` writes it.
        if value.to_string().len() > MAX_CONFIG_SETTING_VALUE_BYTES {
            return Err(AllowNotSent::TooBig);
        }
        Ok(Self(vec![ConfigSettingChange { key: gate_config::ALLOW.to_owned(), value: Some(value) }]))
    }

    /// The same back to the configuration file's, or to the default, nobody.
    pub fn adb_gate_allow_back_to_file() -> Self {
        Self(vec![ConfigSettingChange { key: gate_config::ALLOW.to_owned(), value: None }])
    }
}

/// Whether `key` is that of the list, whose entries name programs by their paths: the log says
/// how many, not which (`contracts/runtime-fact-store.md:902-906`: a path has the user's folder
/// name in it).
pub(super) fn names_programs(key: &str) -> bool {
    key == gate_config::ALLOW
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use actingcommand_contract::{
        FactScalar, FactValue, OriginModule, RuntimeFactRecord, RuntimeFactScope,
    };
    use serde_json::{json, Value};

    use super::{
        allow_read, allow_way, entry_of, listed, read, standing, whom, with_added, without,
        AllowEntry, AllowNotSent, AllowRead, AllowWay, ClosedElsewhere, GateMode, GateRead,
        LeftServers, Place, ProtectedElsewhere, RefusedProgram, Standing, Whom, FACT_KEY,
    };
    use crate::workbench::ConfigEdit;

    /// A program's full path on the machine the tests run on: a whole path either way.
    #[cfg(windows)]
    const SPEAKER: &str = r"C:\tools\speaker.exe";
    #[cfg(not(windows))]
    const SPEAKER: &str = "/tools/speaker";
    #[cfg(windows)]
    const OTHER: &str = r"C:\tools\other.exe";
    #[cfg(not(windows))]
    const OTHER: &str = "/tools/other";

    fn digest(byte: &str) -> String {
        byte.repeat(32)
    }

    fn record(rows: Vec<BTreeMap<String, FactScalar>>) -> RuntimeFactRecord {
        RuntimeFactRecord {
            scope: RuntimeFactScope::Runtime,
            key: FACT_KEY.to_owned(),
            value: FactValue::RecordList(rows),
            observed_at_unix_ms: 1,
            source: OriginModule::Runtime,
            ttl_ms: None,
        }
    }

    fn row(members: Vec<(&str, FactScalar)>) -> BTreeMap<String, FactScalar> {
        members.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()
    }

    fn word(text: &str) -> FactScalar {
        FactScalar::String(text.to_owned())
    }

    /// The first row of a gate that answers, as the runtime host writes it (`standing_row`,
    /// runtime-host `host/adb_gate.rs:664-720` at 85472454).
    fn answering() -> BTreeMap<String, FactScalar> {
        row(vec![
            ("answers", FactScalar::Boolean(true)),
            ("server_port", FactScalar::Integer(5038)),
            ("mode", word("enforce")),
            ("allowed_programs", FactScalar::Integer(0)),
            ("server_started", FactScalar::Boolean(true)),
            ("began_at_unix_ms", FactScalar::TimestampMs(1_000)),
            ("refused_programs", FactScalar::Integer(2)),
            ("refused_requests", FactScalar::Integer(7)),
            ("counts_incomplete", FactScalar::Boolean(false)),
            ("closed_servers", FactScalar::Integer(1)),
            ("stand", word("held")),
            ("stand_process_id", FactScalar::Integer(4_100)),
            ("server", word("held")),
            ("server_process_id", FactScalar::Integer(4_200)),
            ("last_refused_at_unix_ms", FactScalar::TimestampMs(9_000)),
            ("last_closed_at_unix_ms", FactScalar::TimestampMs(2_000)),
        ])
    }

    /// A refused program's row (`refused_row`, runtime-host `host/adb_gate.rs:636-662`).
    fn refused_row(program: Option<&str>, refusal: &str, first: u64) -> BTreeMap<String, FactScalar> {
        let mut members = vec![
            ("refusal", word(refusal)),
            ("first_refused_at_unix_ms", FactScalar::TimestampMs(first)),
            ("last_refused_at_unix_ms", FactScalar::TimestampMs(first + 500)),
            ("refused_requests", FactScalar::Integer(3)),
            ("request", word("looks_at_devices")),
        ];
        if let Some(program) = program {
            members.push(("program", word(program)));
            members.push(("sha256", word(&format!("sha256:{}", digest("ab")))));
        }
        row(members)
    }

    fn refused(program: Option<&str>, refusal: &str, first: u64) -> RefusedProgram {
        RefusedProgram {
            program: program.map(str::to_owned),
            sha256: program.map(|_| format!("sha256:{}", digest("ab"))),
            refusal: refusal.to_owned(),
            request: Some("looks_at_devices".to_owned()),
            beyond_lent: None,
            first_refused_at_unix_ms: Some(first),
            last_refused_at_unix_ms: Some(first + 500),
            refused_requests: Some(3),
        }
    }

    /// The fact's first row is how the gate stands, each place with its process, and every row
    /// after it one program refused for one reason, the members it could not tell left out. No
    /// record is no gate; an empty list is one an earlier start recorded.
    #[test]
    fn the_fact_is_how_the_gate_stands_and_whom_it_refused() {
        let records = vec![record(vec![
            answering(),
            refused_row(Some(SPEAKER), "not_listed", 5_000),
            refused_row(None, "untold", 6_000),
        ])];
        let GateRead::Read(fact) = read(&records) else {
            panic!("the fact reads: {:?}", read(&records));
        };
        let stands = &fact.stands;
        assert!(stands.answers);
        assert_eq!(stands.server_port, 5038);
        assert_eq!(stands.stand, Place::Held { process_id: Some(4_100) });
        assert_eq!(stands.server, Some(Place::Held { process_id: Some(4_200) }));
        assert_eq!(stands.mode.as_deref(), Some("enforce"));
        assert_eq!(stands.server_started, Some(true));
        assert_eq!(stands.began_at_unix_ms, Some(1_000));
        assert_eq!(
            (stands.refused_programs, stands.refused_requests, stands.last_refused_at_unix_ms),
            (Some(2), Some(7), Some(9_000))
        );
        assert!(!stands.counts_incomplete);
        assert_eq!((stands.closed_servers, stands.last_closed_at_unix_ms), (Some(1), Some(2_000)));
        assert_eq!(
            fact.refused,
            [refused(Some(SPEAKER), "not_listed", 5_000), refused(None, "untold", 6_000)]
        );
        assert_eq!(read(&[]), GateRead::NoRecord);
        assert_eq!(read(&[record(Vec::new())]), GateRead::NoneKept);
        // Another scope's or another key's record is none of it.
        let mut elsewhere = record(vec![answering()]);
        elsewhere.key = "provider.adb_gate_other".to_owned();
        assert_eq!(read(&[elsewhere]), GateRead::NoRecord);
    }

    /// A gate that does not answer has its first row alone: whether it answers, the port and what
    /// keeps adb's own port, a word of `adb_gate_trouble`.
    #[test]
    fn a_silent_gate_says_what_keeps_its_port() {
        let silent = row(vec![
            ("answers", FactScalar::Boolean(false)),
            ("server_port", FactScalar::Integer(5038)),
            ("stand", word("trouble")),
            ("stand_trouble", word("silent")),
        ]);
        let records = vec![record(vec![silent])];
        let GateRead::Read(fact) = read(&records) else {
            panic!("the fact reads");
        };
        assert!(!fact.stands.answers);
        assert_eq!(
            fact.stands.stand,
            Place::Trouble { trouble: Some("silent".to_owned()), process_id: None }
        );
        assert_eq!(fact.stands.mode, None);
        assert!(fact.refused.is_empty());
        assert_eq!(standing(&read(&records), Some(5038)), Standing::Silent(&fact.stands));
        // A word this console has no name for is kept as written.
        let pending = row(vec![
            ("answers", FactScalar::Boolean(true)),
            ("server_port", FactScalar::Integer(5038)),
            ("stand", word("moving")),
        ]);
        let GateRead::Read(fact) = read(&[record(vec![pending])]) else {
            panic!("the fact reads");
        };
        assert_eq!(fact.stands.stand, Place::Other("moving".to_owned()));
    }

    /// A row the console cannot read makes the whole fact not read, saying which and why: a
    /// member missing, or one of another type; a record that is no list.
    #[test]
    fn a_row_that_does_not_read_is_said() {
        let mut no_stand = answering();
        no_stand.remove("stand");
        let mut wrong = answering();
        wrong.insert("refused_requests".to_owned(), word("seven"));
        let no_reason = row(vec![("program", word(SPEAKER))]);
        for (rows, said) in [
            (vec![no_stand], "stand is missing"),
            (vec![wrong], "refused_requests is no integer"),
            (vec![answering(), no_reason], "row 2: refusal is missing"),
        ] {
            match read(&[record(rows)]) {
                GateRead::Unread(why) => assert!(why.contains(said), "{why}"),
                other => panic!("{said}: {other:?}"),
            }
        }
        let mut scalar = record(Vec::new());
        scalar.value = FactValue::Boolean(true);
        assert!(matches!(read(&[scalar]), GateRead::Unread(_)));
    }

    /// Without a record there is no gate while the adb server is on adb's own port, which is what
    /// production has today; on another port nothing is recorded yet; with the port unknown there
    /// is no gate to speak of.
    #[test]
    fn with_no_record_the_port_says_whether_a_gate_is_kept() {
        assert_eq!(standing(&GateRead::NoRecord, Some(5037)), Standing::OwnPort);
        assert_eq!(standing(&GateRead::NoneKept, Some(5037)), Standing::OwnPort);
        assert_eq!(standing(&GateRead::NoRecord, Some(5038)), Standing::NoneYet { port: 5038 });
        assert_eq!(standing(&GateRead::NoRecord, None), Standing::NoGate);
        assert_eq!(standing(&GateRead::Unread("x".to_owned()), Some(5037)), Standing::Unread);
        let GateRead::Read(fact) = read(&[record(vec![answering()])]) else {
            panic!("the fact reads");
        };
        let answering_read = GateRead::Read(fact.clone());
        assert_eq!(standing(&answering_read, Some(5038)), Standing::Answers(&fact));
    }

    /// Who a first refusal was: the rows of its reason first refused no later than the record,
    /// one, several or none; no snapshot, no gate and a fact that does not read each say so.
    #[test]
    fn who_a_refusal_was_is_read_from_the_fact() {
        let records = vec![record(vec![
            answering(),
            refused_row(Some(SPEAKER), "not_listed", 5_000),
            refused_row(Some(OTHER), "not_listed", 8_000),
            refused_row(None, "untold", 6_000),
        ])];
        let fact = read(&records);
        assert_eq!(
            whom(Some(&fact), Some("not_listed"), 5_100),
            Whom::One(refused(Some(SPEAKER), "not_listed", 5_000))
        );
        assert_eq!(
            whom(Some(&fact), Some("not_listed"), 9_000),
            Whom::Several(vec![
                refused(Some(SPEAKER), "not_listed", 5_000),
                refused(Some(OTHER), "not_listed", 8_000),
            ])
        );
        // A row first refused after the record is a later gate's refusal, not this one.
        assert_eq!(whom(Some(&fact), Some("not_listed"), 4_000), Whom::NotAmong);
        assert_eq!(whom(Some(&fact), Some("other_adb"), 9_000), Whom::NotAmong);
        assert_eq!(
            whom(Some(&fact), Some("untold"), 9_000),
            Whom::One(refused(None, "untold", 6_000))
        );
        assert_eq!(whom(None, Some("not_listed"), 9_000), Whom::NotRead);
        assert_eq!(whom(Some(&GateRead::NoRecord), Some("not_listed"), 9_000), Whom::NoGate);
        assert_eq!(whom(Some(&GateRead::NoneKept), None, 9_000), Whom::NoGate);
        let unread = GateRead::Unread("x".to_owned());
        assert_eq!(whom(Some(&unread), Some("not_listed"), 9_000), Whom::Unread);
    }

    /// What lets a refused program through goes by its reason: the installation's adb for another
    /// adb, the list for a program that is no adb (behind the developer declaration, which the
    /// words say), the Tools again for a missing adb, nothing for a request on the whole server;
    /// since Runtime 0.12.198, for a program of an external step, its program or adapter changed when
    /// it asked beyond the device it is lent, and the records of the same time when the gate was not
    /// told of its step.
    #[test]
    fn the_way_through_goes_by_the_reason() {
        for (refusal, developer, way) in [
            (Some("other_adb"), false, AllowWay::UseProtectedAdb),
            (Some("not_listed"), false, AllowWay::AddToList { unlocked: false }),
            (Some("not_listed"), true, AllowWay::AddToList { unlocked: true }),
            (Some("no_protected_adb"), false, AllowWay::ReinstallTools),
            (Some("whole_server"), true, AllowWay::Never),
            (Some("the_server"), false, AllowWay::NothingToDo),
            (Some("untold"), false, AllowWay::NothingToDo),
            (Some("external_step"), true, AllowWay::ChangeTheStep),
            (Some("external_step_untold"), false, AllowWay::StepUntold),
            (Some("no_request"), false, AllowWay::NoAdvice),
            (Some("a_later_word"), false, AllowWay::NoAdvice),
            (None, true, AllowWay::NoAdvice),
        ] {
            assert_eq!(allow_way(refusal, developer), way, "{refusal:?}");
        }
    }

    /// Runtime 0.12.198: the first row says what stands on other ports that the gate left, whose
    /// server it ended last on another port, and the installation's own adb running elsewhere; a
    /// program of an external step's row says what it asked beyond the device it is lent. A row of
    /// a Runtime before it has none of them, and one that names no server ended elsewhere and no
    /// installation's adb elsewhere has neither.
    #[test]
    fn the_first_row_says_what_stands_on_other_ports() {
        let mut first = answering();
        for (name, value) in [
            ("left_servers", FactScalar::Integer(2)),
            ("left_server_trouble", word("elsewhere_close_refused")),
            ("left_server_program", word(OTHER)),
            ("left_server_port", FactScalar::Integer(5_555)),
            ("closed_elsewhere_program", word(SPEAKER)),
            ("closed_elsewhere_servers", FactScalar::Integer(4)),
            ("closed_elsewhere_port", FactScalar::Integer(5_557)),
            ("closed_elsewhere_at_unix_ms", FactScalar::TimestampMs(3_000)),
            ("protected_elsewhere", FactScalar::Integer(1)),
            ("protected_elsewhere_port", FactScalar::Integer(5_039)),
            ("protected_elsewhere_process_id", FactScalar::Integer(4_500)),
        ] {
            first.insert(name.to_owned(), value);
        }
        let mut stepped = refused_row(None, "external_step", 7_000);
        stepped.insert("adb_refusal".to_owned(), word("device_not_lent"));
        let GateRead::Read(fact) = read(&[record(vec![first, stepped])]) else {
            panic!("the fact reads");
        };
        let stands = &fact.stands;
        assert_eq!(
            stands.left,
            Some(LeftServers {
                count: 2,
                trouble: Some("elsewhere_close_refused".to_owned()),
                program: Some(OTHER.to_owned()),
                port: Some(5_555),
            })
        );
        assert_eq!(
            stands.closed_elsewhere,
            Some(ClosedElsewhere {
                program: Some(SPEAKER.to_owned()),
                servers: Some(4),
                port: Some(5_557),
                at_unix_ms: Some(3_000),
            })
        );
        assert_eq!(
            stands.protected_elsewhere,
            Some(ProtectedElsewhere { count: 1, port: Some(5_039), process_id: Some(4_500) })
        );
        assert_eq!(fact.refused[0].beyond_lent.as_deref(), Some("device_not_lent"));
        assert_eq!(entry_of(&fact.refused[0]), None);

        // As the Runtime writes it with nothing on other ports: the count alone.
        let mut quiet = answering();
        quiet.insert("left_servers".to_owned(), FactScalar::Integer(0));
        let GateRead::Read(fact) = read(&[record(vec![quiet])]) else {
            panic!("the fact reads");
        };
        let left = LeftServers { count: 0, trouble: None, program: None, port: None };
        assert_eq!(fact.stands.left, Some(left));
        assert_eq!((fact.stands.closed_elsewhere, fact.stands.protected_elsewhere), (None, None));

        // A Runtime of 0.12.197 writes none of them.
        let GateRead::Read(fact) = read(&[record(vec![answering()])]) else {
            panic!("the fact reads");
        };
        assert_eq!(fact.stands.left, None);
        assert!(fact.refused.is_empty());

        // A member of the wrong type makes the fact not read, as any other.
        let mut wrong = answering();
        wrong.insert("left_servers".to_owned(), word("two"));
        match read(&[record(vec![wrong])]) {
            GateRead::Unread(why) => assert!(why.contains("left_servers is no integer"), "{why}"),
            other => panic!("not read: {other:?}"),
        }
    }

    /// The modes' words are the Runtime's own.
    #[test]
    fn the_modes_are_the_runtimes_words() {
        let words: Vec<_> = GateMode::ALL.iter().map(|mode| mode.word()).collect();
        assert_eq!(words, ["enforce", "observe", "off"]);
        assert_eq!(GateMode::named("observe"), Some(GateMode::Observe));
        assert_eq!(GateMode::named("refuse"), None);
    }

    /// Only "turn away" is one press: the two that loosen the gate are long presses.
    #[test]
    fn only_the_modes_that_loosen_the_gate_are_held() {
        let held: Vec<_> = GateMode::ALL.iter().map(|mode| (mode.word(), mode.loosens())).collect();
        assert_eq!(held, [("enforce", false), ("observe", true), ("off", true)]);
    }

    fn entry(program: &str, byte: &str) -> AllowEntry {
        AllowEntry { program: program.to_owned(), sha256: digest(byte) }
    }

    /// The list in effect reads by the Runtime's own parser, a digest written as a refused row
    /// writes it the same digest; a list it refuses does not read, and says why.
    #[test]
    fn the_list_reads_by_the_runtimes_parser() {
        let text = |value: Value| FactScalar::String(value.to_string());
        let written = json!([{"program": SPEAKER, "sha256": format!("sha256:{}", digest("ab"))}]);
        assert_eq!(allow_read(&text(written)), AllowRead::Read(vec![entry(SPEAKER, "ab")]));
        assert_eq!(allow_read(&text(json!([]))), AllowRead::Read(Vec::new()));
        for not_taken in [
            json!([{"program": SPEAKER}]),
            json!([{"program": SPEAKER, "sha256": "AB"}]),
            json!([{"program": "speaker.exe", "sha256": digest("ab")}]),
            json!({"program": SPEAKER}),
        ] {
            let read_back = allow_read(&text(not_taken.clone()));
            assert!(matches!(read_back, AllowRead::Unread(_)), "{not_taken}");
        }
        assert!(matches!(allow_read(&FactScalar::Integer(1)), AllowRead::Unread(_)));
    }

    /// A program refused for not being on the list is added just as its row writes it; one of
    /// another reason, or one whose path or digest the gate could not tell, never is. Added again
    /// after an update, its new digest takes the old one's place; on the list as it is, it is not
    /// added twice.
    #[test]
    fn a_refused_program_is_added_as_its_row_writes_it() {
        let speaker = entry(SPEAKER, "ab");
        assert_eq!(entry_of(&refused(Some(SPEAKER), "not_listed", 1)), Some(speaker.clone()));
        assert_eq!(entry_of(&refused(Some(SPEAKER), "other_adb", 1)), None);
        assert_eq!(entry_of(&refused(None, "not_listed", 1)), None);
        let old = entry(SPEAKER, "cd");
        let other = entry(OTHER, "ef");
        assert_eq!(
            with_added(&[other.clone(), old.clone()], &speaker),
            Some(vec![other.clone(), speaker.clone()])
        );
        assert_eq!(with_added(&[speaker.clone()], &speaker), None);
        let upper = AllowEntry { program: SPEAKER.to_uppercase(), sha256: digest("ab") };
        assert!(listed(&[upper], &speaker));
        assert!(!listed(&[old.clone()], &speaker));
        assert_eq!(without(&[other.clone(), speaker.clone()], 0), Some(vec![speaker.clone()]));
        assert_eq!(without(&[other], 1), None);
    }

    /// A list goes out only as the Runtime's parser takes it back, and within one value's bound.
    #[test]
    fn a_list_goes_out_as_the_runtime_takes_it() {
        let speaker = entry(SPEAKER, "ab");
        let edit = ConfigEdit::adb_gate_allow(&[speaker.clone()]).expect("a list the Runtime takes");
        assert_eq!(edit.line(), "adb_gate.allow = 1 programs");
        assert!(ConfigEdit::adb_gate_allow(&[]).is_ok());
        let twice = [speaker.clone(), speaker.clone()];
        assert!(matches!(ConfigEdit::adb_gate_allow(&twice), Err(AllowNotSent::NotTaken(_))));
        let relative = entry("speaker.exe", "ab");
        assert!(matches!(ConfigEdit::adb_gate_allow(&[relative]), Err(AllowNotSent::NotTaken(_))));
        assert_eq!(
            ConfigEdit::adb_gate_mode(GateMode::Off).line(),
            "adb_gate.mode = \"off\""
        );
        assert_eq!(ConfigEdit::adb_gate_mode_back_to_file().line(), "adb_gate.mode back to the file");
        assert_eq!(
            ConfigEdit::adb_gate_allow_back_to_file().line(),
            "adb_gate.allow back to the file"
        );
    }
}
