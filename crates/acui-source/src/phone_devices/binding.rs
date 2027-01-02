// SPDX-License-Identifier: GPL-3.0-only
//! #518 G1a and G1b: the phone page's two conditional writes, through the installed Lab only.
//! Runtime 70ec0553 for every line of this module.
//!
//! - **Offered** only when the connected Runtime's manifest declares `runtime-client` 51 (a
//!   group: 52), the Lab's `help devices` lists the ticket's ask and its help lists the write row
//!   (`contracts/device-binding.md:779-787, 823-828`; `contracts/lab-operations.json:1003-1004,
//!   4268-4308`). An offer only asks for a review.
//! - **Reviewed**: a USB read with `--binding-ticket` or `--group-binding-ticket <group>` carries
//!   the ticket on a complete match alone (`device-binding.md:787-795, 829-845, 856-860`). The
//!   phones offered are of the same system, ready and used by no application
//!   (`device-binding.md:802-809, 845-847`); unbinding only for a bound ungrouped application.
//! - **Sent once**: `instance binding <alias> --expect <ticket> (--device-key <key> | --unbind)`,
//!   `instance group-binding <group> --member <id>... --expect <ticket> --device-key <key>`, the
//!   members in the ticket's order (`device-binding.md:795-801, 848-854`), after checking again
//!   that the owner, the build, the root and the applications are those of the read and that the
//!   review is still open ([`review_window`]). The Lab is never ended, and nothing is sent again.
//! - **Answered** (`contracts/install-cli.md:2054-2083, 2102-2123, 4431-4441`): `applied` and
//!   `restart_required` as the Lab says them. "In effect" only once a fresh `devices --with-runtime`
//!   shows the chosen binding both active and in the file: the answer has no read-back of its own.
//!   An interrupted write shows its `operation_id` and the words of `op resume`, which reconcile the
//!   original request and never send another (`install-cli.md:2069-2083, 2107-2123`).
//!
//! The ticket and the device keys stay in a [`Review`], in memory, between the read and its one
//! write: never in a view, a log line (the command line shows `<redacted>`) or a file. A pick kept
//! for one new ticket read of the same subject ([`Kept`]) holds its phone's key the same way, only
//! to find that phone in the new read; the person picks from and confirms that read as from any.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_host::child::{clipped, outcome_text, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_model::tuning::{span, Span};
use actingcommand_contract::{device_key_valid, validate_instance_alias};
use serde_json::Value;

use super::comparison::{incomplete, name};
use super::{
    busy, check_tool, ipc_error, read_config, read_usb, stale, Binding, Comparison, Listing, Phone,
    ReadTime, Said, ScanSource, System, Target, OPERATION,
};
use crate::connected_build::ConnectedBuild;
use crate::install_guard::{self, InstallState};

/// How long a review stays open after its ticket read finished (the coordinator's ruling on #327):
/// `phones_review_seconds` of the settings file (`acui_model::tuning`), three minutes unless it says
/// otherwise, time to scroll the USB list to a row's pick. The ticket never expires by time: it is
/// evidence to compare only, and a write whose baseline or USB list changed after the read is refused
/// with `binding_ticket_changed` (Runtime 7cc0893a `crates/lab-ops/src/devices/guarded.rs:4, 133-138,
/// 323-347`). So this bounds only how old the list a person picks from may be: a longer review can at
/// worst be refused, never write the wrong phone. Accepting a read's result keeps its own key,
/// `status_fresh_seconds`.
pub fn review_window() -> Duration {
    acui_model::tuning::get().phones_review()
}

/// How long before the review closes its card offers a new ticket read that keeps what is picked
/// ([`Kept`]): `phones_review_reread_seconds`, a minute unless the settings file says otherwise.
pub fn reread_before() -> Duration {
    acui_model::tuning::get().phones_review_reread()
}

/// Whether a review whose read finished at `completed` is still open at `now`: the two clocks
/// agreeing within `tolerance`, as every read's time is held to, and less than `window` old.
pub fn review_open(completed: ReadTime, now: ReadTime, tolerance: Duration, window: Duration) -> bool {
    completed.elapsed(now, tolerance).is_some_and(|age| age < window)
}

/// The whole seconds left of `window`, rounded up: 0 once it is over or the clocks disagree.
pub fn review_left(completed: ReadTime, now: ReadTime, tolerance: Duration, window: Duration) -> u64 {
    completed.elapsed(now, tolerance).map_or(0, |age| {
        let left = window.saturating_sub(age);
        left.as_secs() + u64::from(left.subsec_nanos() > 0)
    })
}

/// `window` as a sentence counts it (`acui_model::tuning::span`): 「 3 分钟」 and "3 minutes" at the
/// default, 「一分钟」 and "a minute" at 60. A number in the Chinese is spaced from the Han text
/// before it, which every sentence that takes it has.
pub fn window_words(window: Duration) -> Said {
    match span(window.as_secs()) {
        Span::Minutes(1) => Said::new("一分钟", "a minute"),
        Span::Minutes(minutes) => Said::new(format!(" {minutes} 分钟"), format!("{minutes} minutes")),
        Span::Seconds(seconds) => Said::new(format!(" {seconds} 秒"), format!("{seconds} seconds")),
    }
}

/// `instance binding` needs it (`lab-operations.json:4287`).
pub const SINGLE_REVISION: u64 = 51;
/// `instance group-binding` needs it (`lab-operations.json:4308`).
pub const GROUP_REVISION: u64 = 52;
const SINGLE_ROW: &str = "instance binding";
const GROUP_ROW: &str = "instance group-binding";
const SINGLE_PREFIX: &str = "b1:";
const GROUP_PREFIX: &str = "g1:";
const SINGLE_OPERATION: &str = "install_instance_binding";
const GROUP_OPERATION: &str = "install_instance_group_binding";
const DONE: &str = "install_command_done";
const INTERRUPTED: &str = "install_operation_interrupted";
const HELP_TIMEOUT: Duration = Duration::from_secs(60);

/// What a USB read asks for besides the comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// `devices --with-runtime` alone.
    Plain,
    /// `--binding-ticket`, to review one ungrouped handset application by its alias (G1a).
    Single(String),
    /// `--group-binding-ticket <group>`, to review one named group, a group of one too (G1b).
    Group(String),
}

/// What one comparison read found the build and the Lab to offer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    pub single: bool,
    pub group: bool,
}

/// What one hold changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    /// One ungrouped handset application.
    Single { alias: String, instance_id: String },
    /// Every member of one named group, `(alias, instance id)` in the ticket's alias order.
    Group { group: String, members: Vec<(String, String)> },
}

impl Subject {
    /// Each application the write names, as `(alias, instance id)`, in the order it is sent.
    pub fn identities(&self) -> Vec<(&str, &str)> {
        match self {
            Self::Single { alias, instance_id } => vec![(alias.as_str(), instance_id.as_str())],
            Self::Group { members, .. } => {
                members.iter().map(|(alias, id)| (alias.as_str(), id.as_str())).collect()
            }
        }
    }

    /// The ticket a new read of the same applications asks: by the alias, or by the group.
    pub fn ask(&self) -> Ask {
        match self {
            Self::Single { alias, .. } => Ask::Single(alias.clone()),
            Self::Group { group, .. } => Ask::Group(group.clone()),
        }
    }

    /// The same applications, of the same system and grouping, in the Status read now.
    fn matches(&self, targets: &[Target], system: System) -> bool {
        let named: Vec<&Target> = match self {
            Self::Single { alias, .. } => targets.iter().filter(|t| &t.alias == alias).collect(),
            Self::Group { group, .. } => {
                targets.iter().filter(|t| t.group.as_ref() == Some(group)).collect()
            }
        };
        let grouped = matches!(self, Self::Group { .. });
        named.iter().all(|t| t.system == system && t.group.is_some() == grouped)
            && named.iter().map(|t| (t.alias.as_str(), t.instance_id.as_str())).eq(self.identities())
    }
}

/// A choice in a review: a phone by its place in the read's USB list, or unbinding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Phone(usize),
    Unbind,
}

/// A ticket or a device key, kept in memory for one write. It has no way to be printed.
struct Secret(String);

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("<redacted>")
    }
}

/// What a ticket read gives for one review.
#[derive(Debug)]
struct Parts {
    subject: Subject,
    system: System,
    current: Binding,
    ticket: Secret,
    phones: Vec<(usize, Secret)>,
    unbind: bool,
}

/// The model words a review's candidates share, in the order first offered, each with how many
/// candidates carry it; only words on two or more. Such phones differ on the card only by their
/// place in this read, which a replug or a new read can change. A phone with no model word is not
/// counted: nothing says it is the same model.
pub fn shared_models(candidates: &[Candidate]) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for candidate in candidates {
        let Some(model) = candidate.model.as_deref() else { continue };
        match counts.iter_mut().find(|(seen, _)| seen == model) {
            Some((_, count)) => *count += 1,
            None => counts.push((model.to_owned(), 1)),
        }
    }
    counts.retain(|(_, count)| *count > 1);
    counts
}

/// A phone a review offers, as its card lists it beside the USB list: its place in the read's USB
/// list, its system and the bridge's short model word (Android only). Never its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub at: usize,
    pub system: System,
    pub model: Option<String>,
}

/// What was picked in one review, kept for one new ticket read of the same subject so that the same
/// phone can be picked again there: the subject, and the phone by its device key, or unbinding.
/// The key stays in memory and has no way to be printed, shown or logged. Picking again only
/// selects: the person still checks the new review and holds Confirm, and nothing is sent.
#[derive(Debug)]
pub struct Kept {
    subject: Subject,
    pick: Picked,
}

#[derive(Debug)]
enum Picked {
    Phone(Secret),
    Unbind,
}

impl Kept {
    /// The ticket the new read asks, the same subject's.
    pub fn ask(&self) -> Ask {
        self.subject.ask()
    }

    /// Whether what was kept is unbinding rather than a phone.
    pub fn unbind(&self) -> bool {
        matches!(self.pick, Picked::Unbind)
    }
}

impl Parts {
    /// The offered phones in list order, each with what `rows` (the read's own USB list) says of it.
    fn candidates(&self, rows: &[Phone]) -> Vec<Candidate> {
        self.phones.iter().filter_map(|(at, _)| {
            let phone = rows.get(*at)?;
            Some(Candidate { at: *at, system: phone.system, model: phone.model.clone() })
        }).collect()
    }

    /// `choice` kept for a new read, when this review offers it.
    fn keep(&self, choice: Choice) -> Option<Kept> {
        let pick = match choice {
            Choice::Phone(at) => {
                let (_, key) = self.phones.iter().find(|(offered, _)| *offered == at)?;
                Picked::Phone(Secret(key.0.clone()))
            }
            Choice::Unbind if self.unbind => Picked::Unbind,
            Choice::Unbind => return None,
        };
        Some(Kept { subject: self.subject.clone(), pick })
    }

    /// The same pick in this review, of the same subject: the offered phone whose device key is the
    /// kept one, wherever it is in this list, or unbinding when this review offers it.
    fn again(&self, kept: &Kept) -> Option<Choice> {
        if self.subject != kept.subject {
            return None;
        }
        match &kept.pick {
            Picked::Phone(key) => {
                self.phones.iter().find(|(_, offered)| offered.0 == key.0).map(|(at, _)| Choice::Phone(*at))
            }
            Picked::Unbind => self.unbind.then_some(Choice::Unbind),
        }
    }
}

/// One review: its subject, what it offers, and the evidence a write is checked against.
pub struct Review {
    parts: Parts,
    epoch: String,
    build: ConnectedBuild,
    root: PathBuf,
    state_root: PathBuf,
}

impl Review {
    pub fn subject(&self) -> &Subject {
        &self.parts.subject
    }

    pub fn system(&self) -> System {
        self.parts.system
    }

    /// The owner epoch of the read.
    pub fn epoch(&self) -> &str {
        &self.epoch
    }

    /// Where the subject's phone was in effect, in the read's own USB list.
    pub fn current(&self) -> Binding {
        self.parts.current
    }

    /// The phones offered in list order, then unbinding where it is offered.
    pub fn choices(&self) -> Vec<Choice> {
        self.parts.phones.iter().map(|(at, _)| Choice::Phone(*at))
            .chain(self.parts.unbind.then_some(Choice::Unbind))
            .collect()
    }

    pub fn offers(&self, choice: Choice) -> bool {
        match choice {
            Choice::Phone(at) => self.parts.phones.iter().any(|(i, _)| *i == at),
            Choice::Unbind => self.parts.unbind,
        }
    }

    /// The phones offered, as the card lists them: the same phones, in the same order, as the USB
    /// list's picks. `rows` is this read's own list ([`super::Listing::rows`]).
    pub fn candidates(&self, rows: &[Phone]) -> Vec<Candidate> {
        self.parts.candidates(rows)
    }

    /// `choice`, kept for one new read of the same subject ([`Review::again`]).
    pub fn keep(&self, choice: Choice) -> Option<Kept> {
        self.parts.keep(choice)
    }

    /// What was kept from an earlier review, found again in this one by the phone's device key:
    /// `None` when this review is of another subject or does not offer it.
    pub fn again(&self, kept: &Kept) -> Option<Choice> {
        self.parts.again(kept)
    }

    fn revision(&self) -> u64 {
        match self.parts.subject {
            Subject::Single { .. } => SINGLE_REVISION,
            Subject::Group { .. } => GROUP_REVISION,
        }
    }
}

/// Exactly one parameter `name` of the help's `command`, of this form, type, need, repetition and
/// written form (Runtime `apps/actinglab/src/cli_help.rs:694-734`).
fn declared(
    command: &Value, name: &str, form: &str, kind: &str, required: bool, repeat: bool, written: &str,
) -> bool {
    let Some(params) = command["params"].as_array() else { return false };
    let mut found = params.iter().filter(|p| p["name"] == name);
    matches!((found.next(), found.next()), (Some(p), None)
        if p["form"] == form && p["type"] == kind && p["required"] == required
            && p["repeat"] == repeat && p["written"] == written)
}

type Param = (&'static str, &'static str, bool, bool, &'static str);
const SINGLE_PARAMS: [Param; 3] = [
    ("alias", "positional", true, false, "<alias>"),
    ("expect", "option", true, false, "--expect <string>"),
    ("device_key", "option", false, false, "--device-key <string>"),
];
const GROUP_PARAMS: [Param; 4] = [
    ("device_group", "positional", true, false, "<device_group>"),
    ("member", "option", true, true, "--member <string>..."),
    ("expect", "option", true, false, "--expect <string>"),
    ("device_key", "option", true, false, "--device-key <string>"),
];

/// `help instance binding` or `help instance group-binding` answering the row as the table has it
/// (`lab-operations.json:4268-4308`), with no required parameter this module would not send.
fn write_row(command: &Value, group: bool) -> bool {
    let (row, params) = if group {
        (GROUP_ROW, GROUP_PARAMS.as_slice())
    } else {
        (SINGLE_ROW, SINGLE_PARAMS.as_slice())
    };
    let known = |p: &Value| {
        params.iter().any(|(name, ..)| p["name"] == *name) || (!group && p["name"] == "unbind")
    };
    command["name"] == row && command["writes"] == true && command["runtime"] == "required"
        && params.iter().all(|&(name, form, required, repeat, written)| {
            declared(command, name, form, "string", required, repeat, written)
        })
        && (group || declared(command, "unbind", "switch", "boolean", false, false, "--unbind"))
        && command["params"].as_array().is_some_and(|all| all.iter().all(|p| known(p) || p["required"] == false))
}

/// The ticket asks `help devices` lists (`lab-operations.json:1003-1004`) on a comparison read
/// whose build declares their revisions.
pub(super) fn offers(compare: bool, devices: &Value, build: Option<&ConnectedBuild>) -> Offers {
    let declares = |revision| compare && build.is_some_and(|build| build.includes_client(revision));
    Offers {
        single: declares(SINGLE_REVISION)
            && declared(devices, "binding_ticket", "switch", "boolean", false, false, "--binding-ticket"),
        group: declares(GROUP_REVISION)
            && declared(devices, "group_binding_ticket", "option", "string", false, false, "--group-binding-ticket <string>"),
    }
}

fn group_name_ok(group: &str) -> bool {
    group.len() <= 64 && validate_instance_alias(group).is_ok()
}

fn not_offered_now(group: bool) -> Said {
    if group {
        Said::new(
            "运行中的 Runtime 未声明 runtime-client 52，或 Lab 不提供整组核对票，未索取。",
            "The running Runtime does not declare runtime-client 52, or the Lab offers no group review ticket. None was asked.",
        )
    } else {
        Said::new(
            "运行中的 Runtime 未声明 runtime-client 51，或 Lab 不提供单应用核对票，未索取。",
            "The running Runtime does not declare runtime-client 51, or the Lab offers no review ticket. None was asked.",
        )
    }
}

fn no_row(group: bool) -> Said {
    let row = if group { GROUP_ROW } else { SINGLE_ROW };
    Said::new(
        format!("Lab 的帮助没有列出 {row}，未索取核对票。"),
        format!("The Lab's help does not list {row}. No review ticket was asked."),
    )
}

/// Before a ticket is asked: the read's offers, and the Lab's help of the write row.
pub(super) fn may_ask(root: &Path, ask: &Ask, offers: Offers) -> Result<(), Said> {
    let (group, offered) = match ask {
        Ask::Plain => return Ok(()),
        Ask::Single(_) => (false, offers.single),
        Ask::Group(name) => (true, offers.group && group_name_ok(name)),
    };
    if !offered {
        return Err(not_offered_now(group));
    }
    let words: &[&str] = if group {
        &["help", "instance", "group-binding"]
    } else {
        &["help", "instance", "binding"]
    };
    let listed = lab::lab(root, &lab::words(words), HELP_TIMEOUT, OnTimeout::End)
        .ok()
        .filter(lab::Answer::ok)
        .is_some_and(|reply| reply.member("command").is_some_and(|command| write_row(command, group)));
    if listed {
        Ok(())
    } else {
        Err(no_row(group))
    }
}

/// `devices --with-runtime`, and the ticket asked (`device-binding.md:516-517`).
pub(super) fn list_words(ask: &Ask) -> Vec<OsString> {
    let mut words = lab::words(&["devices", "--with-runtime"]);
    match ask {
        Ask::Plain => {}
        Ask::Single(_) => words.push(OsString::from("--binding-ticket")),
        Ask::Group(group) => {
            words.push(OsString::from("--group-binding-ticket"));
            words.push(OsString::from(group));
        }
    }
    words
}

/// Syntax only (`device-binding.md:810, 840`): the Lab compares the contents.
fn ticket_valid(ticket: &str, prefix: &str) -> bool {
    let hex = |part: &str| part.len() == 64 && part.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    ticket.strip_prefix(prefix).and_then(|rest| rest.split_once(':')).is_some_and(|(base, usb)| hex(base) && hex(usb))
}

fn no_ticket() -> Said {
    Said::new(
        "本次核对没有给出核对票，不能更改绑定：只有运行中的绑定与文件完全一致时才会给出。",
        "This read gave no review ticket, so no binding can change. A ticket comes only when active and saved bindings match completely.",
    )
}

fn not_single() -> Said {
    Said::new(
        "这个应用不是未分组的真机应用，或它的生效绑定与文件不一致，不能单独更换。",
        "This application is not an ungrouped phone application, or its active and saved bindings differ. It cannot change on its own.",
    )
}

fn not_group() -> Said {
    Said::new(
        "这个设备组与核对结果不符：须是全部成员按别名顺序、都已绑定到同一台手机的具名组。",
        "This device group does not match the comparison. It must be a named group whose members, in alias order, are all bound to one phone.",
    )
}

fn ticket_of(report: &Value, member: &str, prefix: &str) -> Result<Secret, Said> {
    report[member].as_str().filter(|ticket| ticket_valid(ticket, prefix))
        .map(|ticket| Secret(ticket.to_owned()))
        .ok_or_else(no_ticket)
}

fn key_of(value: &Value) -> Result<Option<&str>, Said> {
    match value {
        Value::Null => Ok(None),
        Value::String(key) if device_key_valid(key) => Ok(Some(key.as_str())),
        _ => Err(incomplete()),
    }
}

fn one_row<'a>(rows: &'a [Value], target: &Target) -> Result<&'a Value, Said> {
    let mut found = rows.iter().filter(|row| {
        row["instance_alias"] == target.alias.as_str() && row["instance_id"] == target.instance_id.as_str()
    });
    match (found.next(), found.next()) {
        (Some(row), None) => Ok(row),
        _ => Err(incomplete()),
    }
}

/// The review in a comparison already checked whole (`comparison::parse`): its ticket, subject and
/// choices. A group is read from `runtime_bindings.group` and held to the Status read's members in
/// alias order, each bound in effect and in the file to the group's one phone (`device-binding.md:
/// 836-839`). No phone of another system, not ready (Android `device`; an iOS row is listed only
/// under the installation's key) or used by any application is offered (`device-binding.md:802-809,
/// 845-847`).
fn parts(
    line: &Value, ask: &Ask, checked: &Comparison, targets: &[Target], phones: &[Phone],
) -> Result<Parts, Said> {
    let report = &line["runtime_bindings"];
    let (Some(rows), Some(usb)) = (report["instances"].as_array(), report["usb"].as_array()) else {
        return Err(no_ticket());
    };
    if !checked.same || usb.len() != phones.len() {
        return Err(no_ticket());
    }
    let (subject, system, current, ticket, held, unbind) = match ask {
        Ask::Plain => return Err(no_ticket()),
        Ask::Single(alias) => {
            if report.get("group").is_some() || report.get("group_binding_ticket").is_some() {
                return Err(incomplete());
            }
            let ticket = ticket_of(report, "binding_ticket", SINGLE_PREFIX)?;
            let target = targets.iter().find(|t| &t.alias == alias && t.group.is_none()).ok_or_else(not_single)?;
            let pair = checked.instances.get(alias).filter(|pair| pair.same).ok_or_else(not_single)?;
            let held = key_of(&one_row(rows, target)?["effective_device_key"])?;
            let subject = Subject::Single { alias: alias.clone(), instance_id: target.instance_id.clone() };
            (subject, target.system, pair.effective, ticket, held, held.is_some())
        }
        Ask::Group(group) => {
            if report.get("binding_ticket").is_some() {
                return Err(incomplete());
            }
            let ticket = ticket_of(report, "group_binding_ticket", GROUP_PREFIX)?;
            let members: Vec<&Target> = targets.iter().filter(|t| t.group.as_ref() == Some(group)).collect();
            let first = *members.first().ok_or_else(not_group)?;
            let shown = &report["group"];
            let key = shown["device_key"].as_str().filter(|key| device_key_valid(key)).ok_or_else(incomplete)?;
            let listed = shown["members"].as_array().ok_or_else(incomplete)?;
            if shown["device_group"] != group.as_str() || shown["system"] != name(first.system)
                || listed.len() != members.len()
            {
                return Err(not_group());
            }
            for (entry, member) in listed.iter().zip(&members) {
                let row = one_row(rows, member)?;
                if entry["instance_alias"] != member.alias.as_str()
                    || entry["instance_id"] != member.instance_id.as_str()
                    || member.system != first.system
                    || row["effective_device_key"] != key
                    || row["file_device_key"] != key
                    || !checked.instances.get(&member.alias).is_some_and(|pair| pair.same)
                {
                    return Err(not_group());
                }
            }
            let current = checked.instances.get(&first.alias).map(|pair| pair.effective).ok_or_else(not_group)?;
            let subject = Subject::Group {
                group: group.clone(),
                members: members.iter().map(|m| (m.alias.clone(), m.instance_id.clone())).collect(),
            };
            (subject, first.system, current, ticket, Some(key), false)
        }
    };
    let mut offered = Vec::new();
    for (at, (entry, phone)) in usb.iter().zip(phones).enumerate() {
        let key = entry["device_key"].as_str().filter(|key| device_key_valid(key)).ok_or_else(incomplete)?;
        let free = [&entry["effective_aliases"], &entry["file_aliases"]]
            .iter()
            .all(|names| names.as_array().is_some_and(Vec::is_empty));
        let ready = match phone.system {
            System::Android => phone.state == "device",
            System::Ios => phone.state == "listed",
        };
        if phone.system == system && ready && free && Some(key) != held {
            offered.push((at, Secret(key.to_owned())));
        }
    }
    Ok(Parts { subject, system, current, ticket, phones: offered, unbind })
}

/// [`parts`], with the build and the folders the write is held to.
#[allow(clippy::too_many_arguments)]
pub(super) fn review(
    line: &Value, ask: &Ask, checked: &Comparison, scan: &Listing, epoch: &str, build: ConnectedBuild,
    root: &Path, state_root: &Path,
) -> Result<Review, Said> {
    let found = parts(line, ask, checked, &scan.targets, &scan.phones)?;
    let place = |path: &Path| path.canonicalize().map_err(|_| Said::new(
        "无法核对安装目录，不提供更改",
        "Cannot verify the installation folders, so no change is offered",
    ));
    Ok(Review { parts: found, epoch: epoch.to_owned(), build, root: place(root)?, state_root: place(state_root)? })
}

/// What the Lab answered a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// `changed` and `applied`: the Runtime took the file. Not yet "in effect" (see the module).
    Applied { operation_id: String, restart_required: bool },
    /// The phone chosen was the one bound already: nothing written (`install-cli.md:2054-2056`).
    Unchanged { restart_required: bool },
    /// Refused; a journalled refusal names its ended operation (`install-cli.md:2079-2080, 4431-4437`).
    /// `chain` is the outcome with every link as the Lab gave it (codes, categories, values), and
    /// `message` the Lab's own words when its line has them: both shown as they are.
    Refused {
        code: String,
        cause: Option<String>,
        operation_id: Option<String>,
        chain: String,
        message: Option<String>,
    },
    /// `install_operation_interrupted`: only `op resume` of its id settles it; the Lab's own
    /// `next.resume` words when it gave plain ones.
    Unresolved { operation_id: Option<String>, resume: Option<Vec<String>>, cause: Option<String> },
    /// No answer of a known shape, a refusal without its `install_refusal` among them: the
    /// outcome is not known, and it may have been written. `why` holds codes only; the operation
    /// the answer names, if any.
    Unknown { why: String, operation_id: Option<String> },
}

/// The outcome's codes link by link, with the refusal and problem words each carries: no other
/// value, no message and no stream, so that no alias, path, key or serial can pass through it.
fn codes_of(outcome: &Value) -> String {
    fn walk(outcome: &Value, depth: usize, out: &mut Vec<String>) {
        if depth > 8 || out.len() >= 32 {
            return;
        }
        // A fn, not a closure: the word borrows from `value`, which a closure's inferred
        // signature cannot say.
        fn word(value: &Value) -> Option<&str> {
            value.as_str().and_then(plain)
        }
        let mut text = String::new();
        if let Some(relation) = word(&outcome["relation"]) {
            text.push_str(relation);
            text.push_str(": ");
        }
        text.push_str(word(&outcome["code"]).unwrap_or("?"));
        for name in ["install_refusal", "instance_change_problem", "device_binding_problem", "argument_problem"] {
            if let Some(found) = word(&outcome["values"][name]) {
                text.push_str(&format!(" {name}={found}"));
            }
        }
        out.push(text);
        for cause in outcome["causes"].as_array().into_iter().flatten() {
            walk(cause, depth + 1, out);
        }
    }
    let mut parts = Vec::new();
    walk(outcome, 0, &mut parts);
    parts.join("; ")
}

/// What the console log keeps of a write about to be sent: its row and whether it binds, unbinds or
/// moves a group. Never the alias, the members, the ticket or the key.
fn sent_log(subject: &Subject, unbind: bool) -> String {
    let (row, what) = match (subject, unbind) {
        (Subject::Single { .. }, false) => (SINGLE_ROW, "bind"),
        (Subject::Single { .. }, true) => (SINGLE_ROW, "unbind"),
        (Subject::Group { .. }, _) => (GROUP_ROW, "move"),
    };
    format!("phone binding sent once: {row} ({what})")
}

/// What the console log keeps of the Lab's answer: its exit, the outcome's codes ([`codes_of`]),
/// and the operation, request and correlation ids. Nothing else of the line.
fn answer_log(code: Option<i32>, line: Option<&Value>) -> String {
    let exit = code.map_or_else(|| "none".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return format!("phone binding answered: exit {exit}; no answer line");
    };
    let outcome = &line["outcome"];
    let id = |value: &Value| id_of(value).unwrap_or_else(|| "-".to_owned());
    let operation = id_of(&outcome["values"]["install_operation_id"]).unwrap_or_else(|| id(&line["operation_id"]));
    format!(
        "phone binding answered: exit {exit}; {}; operation {operation}; request {}; correlation {}",
        codes_of(outcome),
        id(&line["request_id"]),
        id(&line["correlation_id"]),
    )
}

fn plain(word: &str) -> Option<&str> {
    (!word.is_empty() && word.len() <= 80
        && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
        .then_some(word)
}

fn id_of(value: &Value) -> Option<String> {
    value.as_str().filter(|id| {
        !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }).map(str::to_owned)
}

fn words_of(form: &Value) -> Option<Vec<String>> {
    let words = form.as_array().filter(|words| !words.is_empty() && words.len() <= 8)?;
    words.iter().map(|word| {
        word.as_str().filter(|word| !word.is_empty() && word.len() <= 128 && !word.contains(char::is_whitespace))
            .map(str::to_owned)
    }).collect()
}

/// The first cause's word: the Runtime's `instance_change_problem`, an `install_refusal`, or its code.
fn cause_of(outcome: &Value) -> Option<String> {
    let cause = outcome["causes"].as_array()?.first()?;
    [cause.pointer("/values/instance_change_problem"), cause.pointer("/values/install_refusal"), cause.get("code")]
        .into_iter()
        .flatten()
        .find_map(|value| plain(value.as_str()?))
        .map(str::to_owned)
}

/// The answer names the subject it was sent for: the alias, or the group and every member in order.
fn names(line: &Value, subject: &Subject) -> bool {
    match subject {
        Subject::Single { alias, .. } => line["alias"] == alias.as_str(),
        Subject::Group { group, members } => {
            line["device_group"] == group.as_str()
                && line["members"].as_array().is_some_and(|listed| {
                    listed.len() == members.len()
                        && listed.iter().zip(members).all(|(entry, (alias, id))| {
                            entry["instance_alias"] == alias.as_str() && entry["instance_id"] == id.as_str()
                        })
                })
        }
    }
}

/// Reads the answer of the write sent for `subject`: its exit `code` and result `line`.
///
/// - `install_operation_interrupted`, at any exit: unresolved, with its id (`install-cli.md:2069-2083`;
///   Runtime `crates/lab-rescue/src/install/instance_binding.rs:312-318`).
/// - Exit 0, `install_command_done` of this row, naming the subject: `changed` and `applied` with an
///   `operation_id`, applied; neither and no operation (one application alone), unchanged
///   (`install-cli.md:2054-2058, 2102-2106`). Any other members: not known.
/// - Exit 1, an error of this row with its `install_refusal`: refused. An exit 1 without one (a
///   usage error among them) is not known: nothing says the file was left as it was.
/// - Anything else, an outcome that is not whole (no code, no category, values not an object)
///   among it: not known, with the operation the answer names.
pub fn read_reply(code: Option<i32>, line: Option<&Value>, subject: &Subject) -> Reply {
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let Some(line) = line else {
        return Reply::Unknown { why: format!("exit {exit}, no answer line"), operation_id: None };
    };
    let outcome = &line["outcome"];
    let words = outcome_text(outcome);
    let codes = codes_of(outcome);
    let values = &outcome["values"];
    let named = id_of(&values["install_operation_id"]).or_else(|| id_of(&line["operation_id"]));
    let unknown = |why: String| Reply::Unknown { why, operation_id: named.clone() };
    let (Some(top), Some(category), true) =
        (outcome["code"].as_str(), outcome["category"].as_str(), values.is_object() || values.is_null())
    else {
        return unknown(format!("exit {exit}, not a whole outcome: {codes}"));
    };
    if top == INTERRUPTED {
        return Reply::Unresolved {
            operation_id: named.clone(),
            resume: line.pointer("/next/resume").and_then(words_of),
            cause: cause_of(outcome),
        };
    }
    let operation = match subject {
        Subject::Single { .. } => SINGLE_OPERATION,
        Subject::Group { .. } => GROUP_OPERATION,
    };
    let refused_as = values["install_refusal"].as_str().and_then(plain);
    match (code, category) {
        (Some(0), "success") if top == DONE && values["operation"] == operation => {
            if !names(line, subject) {
                return unknown(format!("an answer for another application: {codes}"));
            }
            let flag = |member: &str| line[member].as_bool();
            match (flag("changed"), flag("applied"), flag("restart_required"), id_of(&line["operation_id"])) {
                (Some(true), Some(true), Some(restart_required), Some(operation_id)) => {
                    Reply::Applied { operation_id, restart_required }
                }
                (Some(false), Some(false), Some(restart_required), None)
                    if matches!(subject, Subject::Single { .. }) && line.get("operation_id").is_none() =>
                {
                    Reply::Unchanged { restart_required }
                }
                _ => unknown(format!("exit 0 with members of no known shape: {codes}")),
            }
        }
        (Some(1), "error") if values["operation"] == operation && refused_as.is_some() => Reply::Refused {
            code: refused_as.unwrap_or(top).to_owned(),
            cause: cause_of(outcome),
            operation_id: named.clone(),
            chain: clipped(&words, 1500),
            message: line["message"].as_str().map(str::trim).filter(|text| !text.is_empty())
                .map(|text| clipped(text, 1500)),
        },
        _ => unknown(format!("exit {exit} with {codes}")),
    }
}

/// What a fresh comparison after `applied` showed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadBack {
    /// The chosen binding, active and in the file, for every application of the subject.
    Confirmed,
    /// Something else: what.
    Differs(Said),
    /// No fresh comparison: why.
    Failed(Said),
}

/// Whether the reply's comparison shows `chosen` (a key, or `None`: unbound) in effect and in the
/// file for every application of `subject`, each row matched. Compared in the borrowed reply.
fn verdict(line: &Value, subject: &Subject, chosen: Option<&str>) -> bool {
    let Some(rows) = line["runtime_bindings"]["instances"].as_array() else { return false };
    let wanted = |value: &Value| match chosen {
        Some(key) => value.as_str() == Some(key),
        None => value.is_null(),
    };
    subject.identities().into_iter().all(|(alias, id)| {
        let mut found = rows.iter().filter(|row| row["instance_alias"] == alias && row["instance_id"] == id);
        matches!((found.next(), found.next()), (Some(row), None)
            if wanted(&row["effective_device_key"]) && wanted(&row["file_device_key"]) && row["state"] == "matched")
    })
}

fn binding_said(binding: Binding) -> Said {
    match binding {
        Binding::Unbound => Said::new("未绑定", "unbound"),
        Binding::NotListed => Said::new("已绑定、本次 USB 未列出", "bound, not listed over USB"),
        Binding::Listed(at) => Said::new(format!("本次 USB 第 {} 台", at + 1), format!("USB {} in this list", at + 1)),
    }
}

/// What the fresh comparison shows of each application of `subject`, by places in its own list.
fn shows(checked: &Comparison, subject: &Subject) -> Said {
    let parts: Vec<Said> = subject.identities().into_iter().map(|(alias, _)| match checked.instances.get(alias) {
        Some(pair) => {
            let (active, file) = (binding_said(pair.effective), binding_said(pair.file));
            Said::new(
                format!("「{alias}」生效 {}、文件 {}", active.zh, file.zh),
                format!("\"{alias}\" active {}, file {}", active.en, file.en),
            )
        }
        None => Said::new(format!("「{alias}」不在回读中"), format!("\"{alias}\" is missing from the read")),
    }).collect();
    Said::new(
        parts.iter().map(|part| part.zh.as_str()).collect::<Vec<_>>().join("；"),
        parts.iter().map(|part| part.en.as_str()).collect::<Vec<_>>().join("; "),
    )
}

/// How a write ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    /// A check failed before the Lab ran: nothing was sent.
    NotSent(Said),
    /// The Lab answered; after `applied`, what the fresh read showed.
    Answered { reply: Reply, read_back: Option<ReadBack> },
    /// No answer that reads, or the Lab left running: the outcome is unknown. The installer's
    /// unfinished operation, when its marker names one (`install-cli.md:34`).
    NoAnswer { left_running: bool, operation_id: Option<String> },
}

/// How a write's end is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub said: Said,
    /// Red: not known to be in effect as chosen.
    pub failed: bool,
    /// Kept on the page, with no other change offered there, until the page is left: only the Lab
    /// (`op status`, `op resume`) or a fresh look settles it.
    pub sticky: bool,
}

fn yes(flag: bool) -> (&'static str, &'static str) {
    if flag {
        ("是", "yes")
    } else {
        ("否", "no")
    }
}

/// `applied` and `restart_required` as the answer gave them, in both languages.
fn flags(applied: bool, restart_required: bool) -> Said {
    let ((applied_zh, applied_en), (restart_zh, restart_en)) = (yes(applied), yes(restart_required));
    Said::new(
        format!("Lab 回答：已应用（applied）{applied_zh}，需要重启（restart_required）{restart_zh}"),
        format!("The Lab answered applied: {applied_en}, restart_required: {restart_en}"),
    )
}

fn settle_words(id: &str, resume: Option<&[String]>) -> Said {
    let resume = resume.map_or_else(|| format!("op resume {id}"), |words| words.join(" "));
    Said::new(
        format!("请用 Lab 查看并接着处理：actinglab op status {id}，再 actinglab {resume}（它只核对原请求，不会再发一次）。"),
        format!("Inspect and settle it with the Lab: actinglab op status {id}, then actinglab {resume} (it reconciles the original request and never sends another)."),
    )
}

fn refusal(code: &str, cause: Option<&str>) -> Said {
    match (code, cause) {
        ("binding_ticket_changed", _) => Said::new(
            "读取后安装、Runtime、配置、绑定或可用手机已有变化，请重新读取后再选。",
            "What was reviewed changed after the read. Read again and choose again.",
        ),
        ("binding_source_invalid", _) => Said::new("这个应用或设备组现在不符合条件。", "The application or device group is no longer eligible."),
        ("binding_target_invalid", _) => Said::new(
            "所选手机不是同系统、可用、未被占用的那一台。",
            "The phone chosen is not the one available, unused phone of the same system.",
        ),
        ("binding_not_submitted", _) => Said::new(
            "更改没有发给 Runtime，绑定文件已还原。",
            "The change was never sent to the Runtime, and the binding file was put back.",
        ),
        ("config_refused_by_target", Some("instance_not_quiet")) => Said::new(
            "Runtime 拒绝了更改：手机上还有任务、租约、排队或未清理的资源。绑定文件已还原。",
            "The Runtime refused the change: the phone still has work, a lease, a queue entry or resources to clean up. The binding file was put back.",
        ),
        ("config_refused_by_target", Some(cause)) => Said::new(
            format!("Runtime 拒绝了更改（{cause}），绑定文件已还原。"),
            format!("The Runtime refused the change ({cause}), and the binding file was put back."),
        ),
        ("config_refused_by_target", None) => Said::new("Runtime 拒绝了更改，绑定文件已还原。", "The Runtime refused the change, and the binding file was put back."),
        ("bindings_changed", _) => Said::new("绑定文件已被其他写者改动，未覆盖。", "Another writer changed the binding file. It was not overwritten."),
        ("runtime_not_running", _) => Said::new("Runtime 没有在运行。", "The Runtime is not running."),
        ("operation_unfinished", _) => Said::new("安装器还有未完成的操作，请先处理它。", "The installer has an unfinished operation. Settle it first."),
        _ => Said::new("原因见 Lab 给的原文。", "The Lab's own words follow."),
    }
}

impl Written {
    /// The words for the page, `what` the change as the page described it before the hold.
    pub fn shown(&self, what: &Said) -> Shown {
        let shown = |said: Said, failed: bool, sticky: bool| Shown { said, failed, sticky };
        // Never "nothing was written": the change may or may not be in the file and in effect.
        let unknown = |left_running: bool, operation_id: Option<&str>| {
            let mut zh = format!("{}：结果未知，不会重发。Lab 没有给出能读懂的回答，这次更改可能已经写入，也可能没有。", what.zh);
            let mut en = format!("{}: result unknown; it will not be sent again. The Lab gave no answer that reads, so the change may or may not have been written.", what.en);
            if left_running {
                zh.push_str("Lab 仍在运行，监控台没有结束它。");
                en.push_str(" The Lab is still running; the console did not end it.");
            }
            match operation_id {
                Some(id) => {
                    let next = settle_words(id, None);
                    zh.push_str(&format!("操作号 {id}。{}", next.zh));
                    en.push_str(&format!(" Operation {id}. {}", next.en));
                }
                None => {
                    zh.push_str("没有读到操作号：请用 actinglab op status 查看这个安装的状态和未完成的操作，再按它给的操作号运行 actinglab op resume <操作号>。");
                    en.push_str(" No operation id was read. Look at this installation's state and any unfinished operation with actinglab op status, then run actinglab op resume <operation id> with the id it names.");
                }
            }
            shown(Said::new(zh, en), true, true)
        };
        match self {
            Self::NotSent(why) => shown(Said::new("未发送更改", "Nothing was sent").with_said(why), true, false),
            Self::NoAnswer { left_running, operation_id } => unknown(*left_running, operation_id.as_deref()),
            Self::Answered { reply: Reply::Unknown { operation_id, .. }, .. } => unknown(false, operation_id.as_deref()),
            Self::Answered { reply: Reply::Applied { operation_id, restart_required }, read_back: seen } => {
                let answered = flags(true, *restart_required);
                match seen {
                    Some(ReadBack::Confirmed) => shown(Said::new(
                        format!("已生效：{}。{}；操作号 {operation_id}。回读的生效绑定与绑定文件都与所选一致。", what.zh, answered.zh),
                        format!("In effect: {}. {}; operation {operation_id}. A fresh read shows the chosen binding both active and in the file.", what.en, answered.en),
                    ), false, false),
                    Some(ReadBack::Differs(back)) => shown(Said::new(
                        format!("{}：{}；操作号 {operation_id}。但回读与所选不一致，未确认生效：{}。监控台不会重发。", what.zh, answered.zh, back.zh),
                        format!("{}: {}; operation {operation_id}. But a fresh read does not show it, so it is not confirmed in effect: {}. The console does not send it again.", what.en, answered.en, back.en),
                    ), true, true),
                    Some(ReadBack::Failed(why)) => shown(Said::new(
                        format!("{}：{}；操作号 {operation_id}。但未能回读，未确认生效：{}", what.zh, answered.zh, why.zh),
                        format!("{}: {}; operation {operation_id}. But nothing could be read back, so it is not confirmed in effect: {}", what.en, answered.en, why.en),
                    ), true, true),
                    None => shown(Said::new(
                        format!("{}：{}；操作号 {operation_id}。没有回读，未确认生效。", what.zh, answered.zh),
                        format!("{}: {}; operation {operation_id}. Nothing was read back, so it is not confirmed in effect.", what.en, answered.en),
                    ), true, true),
                }
            }
            Self::Answered { reply: Reply::Unchanged { restart_required }, .. } => {
                let answered = flags(false, *restart_required);
                shown(Said::new(
                    format!("未改动（{}）：所选手机就是当前绑定的那一台，没有写入。{}。", what.zh, answered.zh),
                    format!("Unchanged ({}): the phone chosen is the one bound already, and nothing was written. {}.", what.en, answered.en),
                ), false, false)
            }
            Self::Answered { reply: Reply::Refused { code, cause, operation_id, chain, message }, .. } => {
                let explain = refusal(code, cause.as_deref());
                let mut zh = format!("未更改（{}）：Lab 拒绝了这次更改（{code}）。{}", what.zh, explain.zh);
                let mut en = format!("Not changed ({}): the Lab refused the change ({code}). {}", what.en, explain.en);
                // The reason as the Lab gave it, every link of it, beside the words above.
                zh.push_str(&format!("Lab 给的原因：{chain}"));
                en.push_str(&format!(" The Lab's reason: {chain}"));
                if let Some(message) = message {
                    zh.push_str(&format!("；Lab 的说明：{message}"));
                    en.push_str(&format!("; the Lab's message: {message}"));
                }
                zh.push('。');
                en.push('.');
                if let Some(id) = operation_id {
                    zh.push_str(&format!("操作 {id} 已结束。"));
                    en.push_str(&format!(" Operation {id} has ended."));
                }
                shown(Said::new(zh, en), true, false)
            }
            Self::Answered { reply: Reply::Unresolved { operation_id, resume, cause }, .. } => {
                let (cause_zh, cause_en) = cause.as_deref().map_or_else(
                    || (String::new(), String::new()),
                    |cause| (format!("，{cause}"), format!(", {cause}")),
                );
                let next = match operation_id {
                    Some(id) => settle_words(id, resume.as_deref()),
                    None => Said::new(
                        "回答没有给出操作号：请用 actinglab op status 查看安装记录。",
                        "The answer gave no operation id. Look at the installer's record with actinglab op status.",
                    ),
                };
                let id = operation_id.as_deref().unwrap_or("?");
                shown(Said::new(
                    format!("{}：结果未确认（install_operation_interrupted{cause_zh}），操作号 {id}。监控台不会重发这次更改。{}", what.zh, next.zh),
                    format!("{}: outcome unconfirmed (install_operation_interrupted{cause_en}), operation {id}. The console does not send this change again. {}", what.en, next.en),
                ), true, true)
            }
        }
    }
}

/// A worker that ended without returning, after it may have started the Lab.
pub fn interrupted(root: Option<&Path>) -> Written {
    Written::NoAnswer { left_running: false, operation_id: root.and_then(install_guard::unfinished_operation) }
}

fn not_offered() -> Said {
    Said::new("所选的手机或解除绑定不在这次核对给出的选项中，未发送。", "The choice is not one this review offered. Nothing was sent.")
}

/// The review's window passed, or it was voided: its words follow `phones_review_seconds`.
fn lapsed() -> Said {
    let window = window_words(review_window());
    Said::new(
        format!("这次读取已过{}，或状态已变化，未发送。请重新读取 USB 设备。", window.zh),
        format!("This read is more than {} old, or the status changed. Nothing was sent. Read USB devices again.", window.en),
    )
}

fn build_unverified() -> Said {
    Said::new("无法核实运行中的 Runtime 构建，未发送。", "Cannot verify the running Runtime build. Nothing was sent.")
}

fn build_changed() -> Said {
    Said::new(
        "运行中的 Runtime 或其构建清单与读取时不同，或未声明所需的 runtime-client，未发送。",
        "The running Runtime or its build manifest is not the one read, or does not declare the runtime-client needed. Nothing was sent.",
    )
}

/// Every gate again, on a fresh connection, before the one write is sent.
fn ready_to_send(
    root: &Path, state_root: &Path, expected: &ScanSource, review: &Review, confirmed: &dyn Fn() -> bool,
) -> Result<(), Said> {
    if !confirmed() {
        return Err(lapsed());
    }
    let (epoch, targets, client) = read_config(state_root, expected)?;
    if epoch != review.epoch || !review.parts.subject.matches(&targets, review.parts.system) {
        return Err(stale());
    }
    if install_guard::install_state(root) != InstallState::Idle {
        return Err(Said::new(
            "安装操作尚未完成或正在进行，未发送。",
            "An installer operation is unfinished or under way. Nothing was sent.",
        ));
    }
    check_tool(root, state_root)?;
    let same = |path: &Path, kept: &Path| path.canonicalize().is_ok_and(|path| path.as_path() == kept);
    if !same(root, &review.root) || !same(state_root, &review.state_root) {
        return Err(Said::new(
            "安装目录或状态目录与读取时不同，未发送。",
            "The installation or state folder is not the one read. Nothing was sent.",
        ));
    }
    if crate::CONNECTION_GUARD.get().is_none() {
        return Err(build_unverified());
    }
    let build = ConnectedBuild::verify(&client, Some(&review.build)).map_err(|_| build_unverified())?;
    if build != review.build || !build.includes_client(review.revision()) {
        return Err(build_changed());
    }
    client.verify_current_owner(state_root).map_err(ipc_error)?;
    if !confirmed() {
        return Err(lapsed());
    }
    Ok(())
}

/// The write's command line: the ticket and the key as secret arguments, written `<redacted>`
/// wherever the line or the Lab's output is shown.
fn write_spec(root: &Path, review: &Review, key: Option<&Secret>) -> Spec {
    let mut spec = Spec::new(&lab::actinglab(root)).arg("--json").env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(root);
    match &review.parts.subject {
        Subject::Single { alias, .. } => {
            spec = spec.arg("instance").arg("binding").arg(alias.as_str())
                .arg("--expect").secret_arg(&review.parts.ticket.0);
            spec = match key {
                Some(key) => spec.arg("--device-key").secret_arg(&key.0),
                None => spec.arg("--unbind"),
            };
        }
        Subject::Group { group, members } => {
            spec = spec.arg("instance").arg("group-binding").arg(group.as_str());
            for (_, id) in members {
                spec = spec.arg("--member").arg(id.as_str());
            }
            spec = spec.arg("--expect").secret_arg(&review.parts.ticket.0);
            if let Some(key) = key {
                spec = spec.arg("--device-key").secret_arg(&key.0);
            }
        }
    }
    spec
}

/// A fresh `devices --with-runtime`, started by the write itself.
fn read_back(
    root: &Path, state_root: &Path, expected: &ScanSource, subject: &Subject, chosen: Option<&str>,
    open: &dyn Fn() -> bool,
) -> ReadBack {
    match read_usb(root, state_root, expected, &Ask::Plain, open) {
        Err(why) => ReadBack::Failed(why),
        Ok((listing, line)) => match listing.comparison() {
            None => ReadBack::Failed(listing.warnings().first().cloned().unwrap_or_else(incomplete)),
            Some(_) if verdict(&line, subject, chosen) => ReadBack::Confirmed,
            Some((_, checked)) => ReadBack::Differs(shows(checked, subject)),
        },
    }
}

/// Sends `choice` of `review` once, then reads back after `applied`. `confirmed` says the review is
/// still open ([`review_open`]) and unvoided; `open` that the page is there. Each step goes to `log`, the command
/// line with its secrets redacted. It waits for the Lab: call it off the window's thread.
#[allow(clippy::too_many_arguments)]
pub fn change(
    root: &Path, state_root: &Path, expected: &ScanSource, review: Review, choice: Choice,
    confirmed: &dyn Fn() -> bool, open: &dyn Fn() -> bool, log: &mut dyn FnMut(String),
) -> Written {
    let Ok(_operation) = OPERATION.try_lock() else {
        return Written::NotSent(busy());
    };
    let key = match choice {
        Choice::Unbind if review.parts.unbind => None,
        Choice::Phone(at) => match review.parts.phones.iter().find(|(i, _)| *i == at) {
            Some((_, key)) => Some(key),
            None => return Written::NotSent(not_offered()),
        },
        Choice::Unbind => return Written::NotSent(not_offered()),
    };
    // The log keeps codes and ids only ([`sent_log`], [`answer_log`], [`Written::log_line`]): no
    // alias, member, ticket, key, serial or Lab words. The page shows the rest.
    if let Err(why) = ready_to_send(root, state_root, expected, &review, confirmed) {
        log("phone binding not sent: a check before sending did not hold".to_owned());
        return Written::NotSent(why);
    }
    let spec = write_spec(root, &review, key);
    log(sent_log(&review.parts.subject, key.is_none()));
    // Never ended: past `phones_write_wait_seconds` the Lab is left running and the page says so.
    let wait = acui_model::tuning::get().phones_write_wait();
    let answer = match lab::answer_or_left(&spec, wait, OnTimeout::Leave, OnHeld::Take) {
        Ok(answer) => answer,
        Err(failed) => {
            let operation_id = install_guard::unfinished_operation(root);
            return Written::NoAnswer { left_running: failed.left_running, operation_id };
        }
    };
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    log(answer_log(answer.code, line.as_ref()));
    let reply = read_reply(answer.code, line.as_ref(), &review.parts.subject);
    if let Reply::Unknown { operation_id, .. } = &reply {
        let operation_id = operation_id.clone().or_else(|| install_guard::unfinished_operation(root));
        return Written::NoAnswer { left_running: false, operation_id };
    }
    let back = matches!(reply, Reply::Applied { .. }).then(|| {
        if !open() {
            return ReadBack::Failed(Said::new("页面已关闭，没有回读", "The page was closed, so nothing was read back"));
        }
        let chosen = key.map(|key| key.0.as_str());
        read_back(root, state_root, expected, &review.parts.subject, chosen, open)
    });
    Written::Answered { reply, read_back: back }
}

impl Written {
    /// What the console log keeps of the end: its kind, its codes and its operation, never a word
    /// the page shows ([`Written::shown`] has the alias, the phone and the Lab's values).
    pub fn log_line(&self) -> String {
        let or_dash = |found: Option<&str>| found.unwrap_or("-").to_owned();
        let code_or = |found: Option<&str>| found.and_then(plain).unwrap_or("-").to_owned();
        match self {
            Self::NotSent(_) => "phone binding ended: not sent".to_owned(),
            Self::NoAnswer { left_running, operation_id } => format!(
                "phone binding ended: result unknown, no answer that reads; left running {left_running}; operation {}",
                or_dash(operation_id.as_deref()),
            ),
            Self::Answered { reply, read_back } => match reply {
                Reply::Applied { operation_id, restart_required } => format!(
                    "phone binding ended: applied; restart_required {restart_required}; operation {operation_id}; read back {}",
                    match read_back {
                        Some(ReadBack::Confirmed) => "matches",
                        Some(ReadBack::Differs(_)) => "differs",
                        Some(ReadBack::Failed(_)) => "failed",
                        None => "none",
                    },
                ),
                Reply::Unchanged { restart_required } => {
                    format!("phone binding ended: unchanged; restart_required {restart_required}")
                }
                Reply::Refused { code, cause, operation_id, .. } => format!(
                    "phone binding ended: refused {}; cause {}; operation {}",
                    code_or(Some(code.as_str())),
                    code_or(cause.as_deref()),
                    or_dash(operation_id.as_deref()),
                ),
                Reply::Unresolved { operation_id, cause, .. } => format!(
                    "phone binding ended: unresolved; cause {}; operation {}",
                    code_or(cause.as_deref()),
                    or_dash(operation_id.as_deref()),
                ),
                Reply::Unknown { operation_id, .. } => {
                    format!("phone binding ended: result unknown; operation {}", or_dash(operation_id.as_deref()))
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{comparison, read_scan};
    use super::*;
    use serde_json::json;

    // The shapes are the contract's at Runtime 70ec0553: the comparison and its tickets
    // (`device-binding.md:524-552, 810, 836-845`), the answers (`install-cli.md:2054-2058,
    // 2102-2106, 4431-4441`; `lab-operations.json:4278, 4299`) and the interrupted answer of
    // `crates/lab-rescue/src/install/instance_binding.rs:287-318`. Neutral aliases and keys.

    fn key(n: u32) -> String {
        format!("sha256:{n:064x}")
    }

    fn ticket(prefix: &str) -> String {
        format!("{prefix}{}:{}", "a".repeat(64), "b".repeat(64))
    }

    struct App {
        alias: &'static str,
        system: System,
        group: Option<&'static str>,
        bound: Option<u32>,
    }

    fn app(alias: &'static str, group: Option<&'static str>, bound: Option<u32>) -> App {
        App { alias, system: System::Android, group, bound }
    }

    fn targets(apps: &[App]) -> Vec<Target> {
        apps.iter().map(|app| {
            let members = match app.group {
                Some(group) => apps.iter().filter(|other| other.group == Some(group)).map(|other| other.alias.to_owned()).collect(),
                None => vec![app.alias.to_owned()],
            };
            Target {
                epoch: "current".into(),
                instance_id: format!("id-{}", app.alias),
                alias: app.alias.into(),
                system: app.system,
                group: app.group.map(str::to_owned),
                members,
                health: Said::new("", ""),
                backend: Said::new("", ""),
            }
        }).collect()
    }

    /// One listing whose bindings agree in effect and in the file, `usb` each phone's system, link
    /// state and key number, and `extra` the members a ticket adds to `runtime_bindings`.
    fn line(apps: &[App], usb: &[(System, &str, u32)], extra: Value) -> Value {
        let bound = |n: u32| apps.iter().filter(|app| app.bound == Some(n)).map(|app| app.alias).collect::<Vec<_>>();
        let devices: Vec<Value> = usb.iter().map(|(system, state, n)| {
            let mut row = json!({"transport": "usb", "device_key": key(*n), "bound_aliases": bound(*n)});
            match system {
                System::Android => row["state"] = json!(state),
                System::Ios => row["system"] = json!("ios"),
            }
            row
        }).collect();
        let instances: Vec<Value> = apps.iter().map(|app| {
            let (value, place) = match app.bound {
                Some(n) if usb.iter().any(|(_, _, m)| *m == n) => (json!(key(n)), "listed"),
                Some(n) => (json!(key(n)), "not_listed"),
                None => (Value::Null, "unbound"),
            };
            json!({"instance_id": format!("id-{}", app.alias), "instance_alias": app.alias,
                   "system": name(app.system), "device_group": app.group,
                   "effective_device_key": value, "file_device_key": value,
                   "effective_usb": place, "file_usb": place, "state": "matched"})
        }).collect();
        let rows: Vec<Value> = usb.iter().map(|(system, _, n)| {
            json!({"system": name(*system), "device_key": key(*n), "effective_aliases": bound(*n),
                   "file_aliases": bound(*n), "state": "matched"})
        }).collect();
        let mut report = json!({"state": "matched", "owner_epoch": "current", "file_state": "present",
                                "instances": instances, "usb": rows});
        for (member, value) in extra.as_object().expect("an object") {
            report[member.as_str()] = value.clone();
        }
        json!({"outcome": {"category": "success", "code": "device_list_reported"},
               "devices": devices, "runtime_bindings": report})
    }

    fn review_of(apps: &[App], read: &Value, ask: &Ask) -> Result<Parts, Said> {
        let scan = read_scan(read, targets(apps)).expect("the listing reads");
        let checked = comparison::parse(read, "current", &scan.targets, &scan.phones).expect("the comparison reads");
        parts(read, ask, &checked, &scan.targets, &scan.phones)
    }

    fn offered(parts: &Parts) -> Vec<usize> {
        parts.phones.iter().map(|(at, _)| *at).collect()
    }

    #[test]
    fn a_single_ticket_offers_only_free_ready_phones_of_the_same_system() {
        let apps = [app("alpha", None, Some(1)), app("beta", None, Some(5)), app("gamma", None, None)];
        let usb = [
            (System::Android, "device", 1),
            (System::Android, "device", 2),
            (System::Android, "offline", 3),
            (System::Ios, "listed", 4),
            (System::Android, "device", 5),
        ];
        let read = line(&apps, &usb, json!({"binding_ticket": ticket("b1:")}));
        let alpha = review_of(&apps, &read, &Ask::Single("alpha".into())).expect("a review");
        assert_eq!(offered(&alpha), [1]);
        assert!(alpha.unbind);
        assert_eq!(alpha.current, Binding::Listed(0));
        assert_eq!(alpha.subject, Subject::Single { alias: "alpha".into(), instance_id: "id-alpha".into() });
        // Neither the ticket nor a key prints.
        let printed = format!("{alpha:?}");
        assert!(!printed.contains("sha256:") && !printed.contains("b1:"), "{printed}");
        // An unbound application binds; it cannot unbind.
        let gamma = review_of(&apps, &read, &Ask::Single("gamma".into())).expect("a review");
        assert_eq!(offered(&gamma), [1]);
        assert!(!gamma.unbind);
        assert_eq!(gamma.current, Binding::Unbound);
        // No ticket, a malformed one, or a group's members beside it: no review.
        for extra in [
            json!({}),
            json!({"binding_ticket": format!("b1:{}", "a".repeat(64))}),
            json!({"binding_ticket": ticket("g1:")}),
            json!({"binding_ticket": format!("{}:", ticket("b1:"))}),
            json!({"binding_ticket": ticket("b1:"), "group_binding_ticket": ticket("g1:")}),
        ] {
            assert!(review_of(&apps, &line(&apps, &usb, extra), &Ask::Single("alpha".into())).is_err());
        }
        assert!(review_of(&apps, &read, &Ask::Plain).is_err());
        assert!(review_of(&apps, &read, &Ask::Single("nobody".into())).is_err());
    }

    /// The name a person picks by comes from `devices[i]` and the key sent from
    /// `runtime_bindings.usb[i]`: `comparison::usb_rows` holds the two to one phone.
    #[test]
    fn two_lists_out_of_step_are_refused_and_each_phone_offered_carries_its_own_rows_key() {
        let apps = [app("alpha", None, Some(1)), app("beta", None, None)];
        let usb = [(System::Android, "device", 1), (System::Android, "device", 2), (System::Android, "device", 3)];
        let read = line(&apps, &usb, json!({"binding_ticket": ticket("b1:")}));
        let reviewed = review_of(&apps, &read, &Ask::Single("beta".into())).expect("a review");
        let offered: Vec<(usize, String)> = reviewed.phones.iter().map(|(at, secret)| (*at, secret.0.clone())).collect();
        assert_eq!(offered, [(1, key(2)), (2, key(3))]);
        for (at, secret) in &reviewed.phones {
            assert_eq!(read["devices"][*at]["device_key"], secret.0.as_str());
            assert_eq!(read["runtime_bindings"]["usb"][*at]["device_key"], secret.0.as_str());
        }
        // Either list reordered alone: no comparison, so no review and no key to send.
        for list in ["/runtime_bindings/usb", "/devices"] {
            let mut stepped = read.clone();
            stepped.pointer_mut(list).and_then(Value::as_array_mut).expect("a list").swap(1, 2);
            let scan = read_scan(&stepped, targets(&apps)).expect("the listing reads");
            assert!(comparison::parse(&stepped, "current", &scan.targets, &scan.phones).is_err(), "{list}");
        }
        // Both in the new order together: each phone still offers its own key.
        let mut both = read.clone();
        for list in ["/runtime_bindings/usb", "/devices"] {
            both.pointer_mut(list).and_then(Value::as_array_mut).expect("a list").swap(1, 2);
        }
        let reviewed = review_of(&apps, &both, &Ask::Single("beta".into())).expect("a review");
        let offered: Vec<(usize, String)> = reviewed.phones.iter().map(|(at, secret)| (*at, secret.0.clone())).collect();
        assert_eq!(offered, [(1, key(3)), (2, key(2))]);
    }

    #[test]
    fn a_different_comparison_or_a_grouped_application_gives_no_single_review() {
        let apps = [app("alpha", None, Some(1)), app("beta", Some("pair"), Some(2)), app("delta", Some("pair"), Some(2))];
        let usb = [(System::Android, "device", 1), (System::Android, "device", 2), (System::Android, "device", 3)];
        let read = line(&apps, &usb, json!({"binding_ticket": ticket("b1:")}));
        assert_eq!(offered(&review_of(&apps, &read, &Ask::Single("alpha".into())).expect("a review")), [2]);
        assert!(review_of(&apps, &read, &Ask::Single("beta".into())).is_err());
        let mut different = read.clone();
        let report = &mut different["runtime_bindings"];
        report["instances"][0]["file_device_key"] = json!(key(3));
        report["instances"][0]["state"] = json!("different");
        report["state"] = json!("different");
        report["usb"][0]["file_aliases"] = json!([]);
        report["usb"][0]["state"] = json!("different");
        report["usb"][2]["file_aliases"] = json!(["alpha"]);
        report["usb"][2]["state"] = json!("different");
        different["devices"][0]["bound_aliases"] = json!([]);
        different["devices"][2]["bound_aliases"] = json!(["alpha"]);
        assert!(review_of(&apps, &different, &Ask::Single("alpha".into())).is_err());
    }

    #[test]
    fn a_group_ticket_names_every_member_in_alias_order_on_one_phone() {
        let apps = [app("a", Some("pair"), Some(7)), app("b", Some("pair"), Some(7)), app("c", None, Some(9))];
        let usb = [
            (System::Android, "device", 7),
            (System::Android, "device", 8),
            (System::Android, "device", 9),
            (System::Ios, "listed", 10),
        ];
        let group = |members: Value, device_key: String| json!({
            "group_binding_ticket": ticket("g1:"),
            "group": {"device_group": "pair", "system": "android", "device_key": device_key, "members": members},
        });
        let both = json!([{"instance_alias": "a", "instance_id": "id-a"}, {"instance_alias": "b", "instance_id": "id-b"}]);
        let read = line(&apps, &usb, group(both.clone(), key(7)));
        let reviewed = review_of(&apps, &read, &Ask::Group("pair".into())).expect("a review");
        assert_eq!(offered(&reviewed), [1]);
        assert!(!reviewed.unbind);
        assert_eq!(reviewed.current, Binding::Listed(0));
        assert_eq!(reviewed.subject, Subject::Group {
            group: "pair".into(),
            members: vec![("a".into(), "id-a".into()), ("b".into(), "id-b".into())],
        });
        assert!(!format!("{reviewed:?}").contains("sha256:"));
        let swapped = json!([{"instance_alias": "b", "instance_id": "id-b"}, {"instance_alias": "a", "instance_id": "id-a"}]);
        let one = json!([{"instance_alias": "a", "instance_id": "id-a"}]);
        for extra in [group(swapped, key(7)), group(one, key(7)), group(both.clone(), key(8))] {
            assert!(review_of(&apps, &line(&apps, &usb, extra), &Ask::Group("pair".into())).is_err());
        }
        let mut with_single = group(both.clone(), key(7));
        with_single["binding_ticket"] = json!(ticket("b1:"));
        assert!(review_of(&apps, &line(&apps, &usb, with_single), &Ask::Group("pair".into())).is_err());
        assert!(review_of(&apps, &read, &Ask::Group("other".into())).is_err());
        // A named group of one is a group too.
        let solo = [app("solo", Some("one"), Some(7))];
        let members = json!([{"instance_alias": "solo", "instance_id": "id-solo"}]);
        let read = line(&solo, &usb[..2], json!({"group_binding_ticket": ticket("g1:"),
            "group": {"device_group": "one", "system": "android", "device_key": key(7), "members": members}}));
        assert_eq!(offered(&review_of(&solo, &read, &Ask::Group("one".into())).expect("a review")), [1]);
        assert!(review_of(&solo, &read, &Ask::Single("solo".into())).is_err());
    }

    /// The card lists the phones the review offers, the USB list's picks: of the same system, free
    /// in effect and in the file, ready, not the one bound now, in list order, each by its place and
    /// the bridge's model word, and never a key.
    #[test]
    fn the_card_names_each_model_two_or_more_candidates_share() {
        let phone = |at: usize, model: Option<&str>| Candidate { at, system: System::Android, model: model.map(str::to_owned) };
        let offered = [
            phone(0, Some("Neutral 7")),
            phone(1, Some("Other 2")),
            phone(4, Some("Neutral 7")),
            phone(5, None),
            phone(6, None),
            phone(7, Some("Other 2")),
            phone(9, Some("Neutral 7")),
            phone(10, Some("Single 1")),
        ];
        assert_eq!(shared_models(&offered), [("Neutral 7".to_owned(), 3), ("Other 2".to_owned(), 2)]);
        assert!(shared_models(&offered[..2]).is_empty());
        assert!(shared_models(&offered[3..5]).is_empty());
        assert!(shared_models(&[]).is_empty());
    }

    #[test]
    fn the_card_lists_each_offered_phone_by_its_place_and_model_and_no_other() {
        let apps = [app("alpha", None, Some(1)), app("beta", None, Some(5)), app("gamma", None, None)];
        let usb = [
            (System::Android, "device", 1),
            (System::Android, "device", 2),
            (System::Android, "offline", 3),
            (System::Ios, "listed", 4),
            (System::Android, "device", 5),
            (System::Android, "device", 6),
        ];
        let mut read = line(&apps, &usb, json!({"binding_ticket": ticket("b1:")}));
        // One model on the phone bound now, a free one and another application's; the last free
        // one reports none.
        for at in [0_usize, 1, 4] {
            read["devices"][at]["model"] = json!("Neutral 7");
        }
        let scan = read_scan(&read, targets(&apps)).expect("the listing reads");
        let alpha = review_of(&apps, &read, &Ask::Single("alpha".into())).expect("a review");
        let listed = alpha.candidates(scan.rows());
        assert_eq!(listed, [
            Candidate { at: 1, system: System::Android, model: Some("Neutral 7".into()) },
            Candidate { at: 5, system: System::Android, model: None },
        ]);
        let places: Vec<usize> = listed.iter().map(|candidate| candidate.at).collect();
        assert_eq!(places, offered(&alpha));
        let printed = format!("{listed:?}");
        assert!(!printed.contains("sha256:"), "{printed}");
        // An unbound application is offered the same free phones.
        let gamma = review_of(&apps, &read, &Ask::Single("gamma".into())).expect("a review");
        assert_eq!(gamma.candidates(scan.rows()), listed);
        // None free: the card lists none.
        let full = [app("alpha", None, Some(1)), app("beta", None, Some(2))];
        let busy = line(&full, &usb[..2], json!({"binding_ticket": ticket("b1:")}));
        let busy_scan = read_scan(&busy, targets(&full)).expect("the listing reads");
        let none = review_of(&full, &busy, &Ask::Single("alpha".into())).expect("a review");
        assert!(none.candidates(busy_scan.rows()).is_empty());
        assert!(none.unbind);
    }

    /// "Read Again and Keep Selection": the pick is found again in the new read by its device key,
    /// wherever the phone is in the new list, and not when it is gone, not ready, taken, or the
    /// review is of another subject; unbinding only where it is offered again. No key prints.
    #[test]
    fn a_kept_pick_is_found_again_by_its_device_key_only() {
        // A nested fn, not a closure, for the borrowed rows it takes.
        fn single(apps: &[App], usb: &[(System, &str, u32)], alias: &str) -> Parts {
            let read = line(apps, usb, json!({"binding_ticket": ticket("b1:")}));
            review_of(apps, &read, &Ask::Single(alias.into())).expect("a review")
        }
        let apps = [app("alpha", None, Some(1)), app("delta", None, None), app("gamma", None, None)];
        let (a, offline) = (System::Android, "offline");
        let first = single(&apps, &[(a, "device", 1), (a, "device", 2), (a, "device", 3)], "gamma");
        assert_eq!(offered(&first), [1, 2]);
        let kept = first.keep(Choice::Phone(2)).expect("an offered phone is kept");
        assert_eq!(kept.ask(), Ask::Single("gamma".into()));
        assert!(!kept.unbind());
        let printed = format!("{kept:?}");
        assert!(!printed.contains("sha256:") && !printed.contains(&key(3)), "{printed}");
        // Not offered, so not kept: the phone bound elsewhere, a place past the list, unbinding an
        // unbound application.
        assert!(first.keep(Choice::Phone(0)).is_none());
        assert!(first.keep(Choice::Phone(7)).is_none());
        assert!(first.keep(Choice::Unbind).is_none());
        // The same phone at another place of the new list: picked again there.
        let moved = single(&apps, &[(a, "device", 3), (a, "device", 1), (a, "device", 2)], "gamma");
        assert_eq!(moved.again(&kept), Some(Choice::Phone(0)));
        assert_eq!(first.again(&kept), Some(Choice::Phone(2)));
        // Unplugged, or not ready now: not in this read.
        assert_eq!(single(&apps, &[(a, "device", 1), (a, "device", 2)], "gamma").again(&kept), None);
        assert_eq!(single(&apps, &[(a, "device", 1), (a, "device", 2), (a, offline, 3)], "gamma").again(&kept), None);
        // Another application's review never takes it, though it offers the same phone.
        let other = single(&apps, &[(a, "device", 1), (a, "device", 2), (a, "device", 3)], "delta");
        assert_eq!(offered(&other), [1, 2]);
        assert_eq!(other.again(&kept), None);
        // Bound to another application since: not free, so not in this read.
        let taken = [app("alpha", None, Some(3)), app("delta", None, None), app("gamma", None, None)];
        assert_eq!(single(&taken, &[(a, "device", 1), (a, "device", 2), (a, "device", 3)], "gamma").again(&kept), None);
        // Unbinding is kept, and found again only where it is offered.
        let alpha = single(&apps, &[(a, "device", 1), (a, "device", 2)], "alpha");
        let unbind = alpha.keep(Choice::Unbind).expect("unbinding is offered");
        assert!(unbind.unbind());
        assert_eq!(unbind.ask(), Ask::Single("alpha".into()));
        assert_eq!(single(&apps, &[(a, "device", 1), (a, "device", 3)], "alpha").again(&unbind), Some(Choice::Unbind));
        assert_eq!(first.again(&unbind), None);
        // A group's new read asks the group's ticket.
        assert_eq!(pair().ask(), Ask::Group("pair".into()));
    }

    fn envelope(code: &str, category: &str, values: Value) -> Value {
        json!({"schema_version": "actingcommand.outcome.v1", "code": code, "category": category, "values": values})
    }

    fn single() -> Subject {
        Subject::Single { alias: "alpha".into(), instance_id: "id-alpha".into() }
    }

    fn pair() -> Subject {
        Subject::Group { group: "pair".into(), members: vec![("b".into(), "id-b".into()), ("a".into(), "id-a".into())] }
    }

    #[test]
    fn the_answers_of_the_contract_read_as_applied_unchanged_refused_or_unresolved() {
        let done = |operation: &str| envelope(DONE, "success", json!({"operation": operation, "installation_changed": true, "install_operation_id": "op-1"}));
        let applied = json!({"outcome": done(SINGLE_OPERATION), "alias": "alpha", "changed": true, "applied": true,
            "restart_required": false, "operation_id": "op-1", "request_id": "req-1", "correlation_id": "cor-1"});
        assert_eq!(read_reply(Some(0), Some(&applied), &single()), Reply::Applied { operation_id: "op-1".into(), restart_required: false });
        let mut other = applied.clone();
        other["alias"] = json!("beta");
        assert!(matches!(read_reply(Some(0), Some(&other), &single()), Reply::Unknown { .. }));
        assert!(matches!(read_reply(Some(0), Some(&applied), &pair()), Reply::Unknown { .. }));
        let mut half = applied.clone();
        half["applied"] = json!(false);
        assert!(matches!(read_reply(Some(0), Some(&half), &single()), Reply::Unknown { .. }));

        let unchanged = json!({"outcome": envelope(DONE, "success", json!({"operation": SINGLE_OPERATION, "installation_changed": false})),
            "alias": "alpha", "changed": false, "applied": false, "restart_required": false});
        assert_eq!(read_reply(Some(0), Some(&unchanged), &single()), Reply::Unchanged { restart_required: false });

        let members = json!([{"instance_alias": "b", "instance_id": "id-b"}, {"instance_alias": "a", "instance_id": "id-a"}]);
        let moved = json!({"outcome": done(GROUP_OPERATION), "device_group": "pair", "members": members, "changed": true,
            "applied": true, "restart_required": false, "operation_id": "op-1", "request_id": "req-1", "correlation_id": "cor-1"});
        assert_eq!(read_reply(Some(0), Some(&moved), &pair()), Reply::Applied { operation_id: "op-1".into(), restart_required: false });
        let mut reordered = moved.clone();
        reordered["members"] = Value::Array(vec![members[1].clone(), members[0].clone()]);
        assert!(matches!(read_reply(Some(0), Some(&reordered), &pair()), Reply::Unknown { .. }));
        let mut idle = moved.clone();
        for member in ["changed", "applied"] {
            idle[member] = json!(false);
        }
        assert!(idle.as_object_mut().expect("an object").remove("operation_id").is_some());
        assert!(matches!(read_reply(Some(0), Some(&idle), &pair()), Reply::Unknown { .. }));

        let mut cut = envelope(INTERRUPTED, "fatal", json!({"operation": SINGLE_OPERATION, "install_operation_id": "op-2"}));
        cut["causes"] = json!([{"code": "install_command_refused", "category": "error", "relation": "caused_by",
            "values": {"operation": SINGLE_OPERATION, "install_refusal": "binding_outcome_unconfirmed"}}]);
        let unresolved = json!({"outcome": cut, "alias": "alpha", "operation_id": "op-2", "request_id": "req-2",
            "correlation_id": "cor-2", "restart_required": false, "next": {"resume": ["op", "resume", "op-2"]}});
        let words = vec!["op".to_owned(), "resume".to_owned(), "op-2".to_owned()];
        assert_eq!(read_reply(Some(2), Some(&unresolved), &single()), Reply::Unresolved {
            operation_id: Some("op-2".into()), resume: Some(words.clone()), cause: Some("binding_outcome_unconfirmed".into()),
        });
        // Whatever the exit says, an interrupted operation stays unresolved.
        assert!(matches!(read_reply(Some(1), Some(&unresolved), &single()), Reply::Unresolved { .. }));

        let refused = |word: &str, more: Value| {
            let mut values = json!({"operation": SINGLE_OPERATION, "install_refusal": word});
            for (name, value) in more.as_object().expect("an object") {
                values[name.as_str()] = value.clone();
            }
            envelope("install_command_refused", "error", values)
        };
        let changed = json!({"outcome": refused("binding_ticket_changed", json!({}))});
        assert!(matches!(read_reply(Some(1), Some(&changed), &single()), Reply::Refused {
            code, cause: None, operation_id: None, chain, message: None,
        } if code == "binding_ticket_changed" && chain.starts_with("install_command_refused [error]")));
        let mut rejected = refused("config_refused_by_target", json!({"install_operation_id": "op-3"}));
        rejected["causes"] = json!([{"code": "instance_change_refused", "category": "error", "relation": "caused_by",
            "values": {"instance_change_problem": "instance_not_quiet"}}]);
        let rejected = json!({"outcome": rejected, "alias": "alpha", "changed": false, "applied": false, "operation_id": "op-3"});
        assert!(matches!(read_reply(Some(1), Some(&rejected), &single()), Reply::Refused {
            code, cause: Some(cause), operation_id: Some(id), chain, ..
        } if code == "config_refused_by_target" && cause == "instance_not_quiet" && id == "op-3"
            && chain.contains("caused_by: instance_change_refused")));
        assert!(matches!(read_reply(Some(0), Some(&changed), &single()), Reply::Unknown { .. }));
        assert!(matches!(read_reply(Some(1), Some(&applied), &single()), Reply::Unknown { .. }));
        assert!(matches!(read_reply(None, None, &single()), Reply::Unknown { .. }));
    }

    #[test]
    fn an_exit_1_without_its_refusal_word_or_a_broken_outcome_is_result_unknown_never_nothing_written() {
        let what = Said::new("把「alpha」绑定到本次 USB 第 2 台", "bind \"alpha\" to USB 2 in this list");
        let usage = json!({"outcome": envelope("actingctl_usage_invalid", "error", json!({"argument": "--expect", "argument_problem": "unusable"}))});
        let other_row = json!({"outcome": envelope("install_command_refused", "error",
            json!({"operation": GROUP_OPERATION, "install_refusal": "binding_ticket_changed"}))});
        let journalled = json!({"outcome": envelope("install_command_refused", "error",
            json!({"operation": SINGLE_OPERATION, "install_operation_id": "op-5"})), "operation_id": "op-5"});
        let no_category = json!({"outcome": {"code": "install_command_refused"}});
        let values_list = json!({"outcome": {"code": "install_command_refused", "category": "error", "values": ["install_refusal"]}});
        for (given, id) in [(&usage, None), (&other_row, None), (&journalled, Some("op-5")), (&no_category, None), (&values_list, None)] {
            let reply = read_reply(Some(1), Some(given), &single());
            assert!(matches!(&reply, Reply::Unknown { operation_id, .. } if operation_id.as_deref() == id), "{reply:?}");
            let shown = Written::Answered { reply, read_back: None }.shown(&what);
            assert!(shown.failed && shown.sticky);
            assert!(shown.said.zh.contains("结果未知，不会重发"), "{}", shown.said);
            assert!(shown.said.en.contains("result unknown; it will not be sent again"), "{}", shown.said);
            for nothing in ["未更改", "没有写入", "Not changed", "nothing was written"] {
                assert!(!shown.said.zh.contains(nothing) && !shown.said.en.contains(nothing), "{}", shown.said);
            }
            match id {
                Some(id) => {
                    assert!(shown.said.zh.contains(&format!("actinglab op status {id}")), "{}", shown.said);
                    assert!(shown.said.en.contains(&format!("actinglab op resume {id}")), "{}", shown.said);
                }
                None => {
                    assert!(shown.said.zh.contains("actinglab op status"), "{}", shown.said);
                    assert!(shown.said.en.contains("actinglab op resume <operation id>"), "{}", shown.said);
                }
            }
        }
        // No answer at all names the installer's unfinished operation when there is one.
        let lost = Written::NoAnswer { left_running: true, operation_id: Some("op-6".into()) }.shown(&what);
        assert!(lost.said.zh.contains("结果未知，不会重发") && lost.said.zh.contains("actinglab op resume op-6"), "{}", lost.said);
    }

    #[test]
    fn the_log_keeps_codes_and_ids_only_for_a_write_and_a_refusal() {
        let (ticket_text, device_key, serial, salt) =
            (ticket("b1:"), key(7), "NEUTRALSERIAL0001", "neutral-salt-0123456789abcdef");
        let private = [
            ticket_text.as_str(), device_key.as_str(), "sha256:", serial, salt, "alpha", "pair", "id-a", "id-b",
            "device-bindings", "may not be bound",
        ];
        let applied = json!({
            "outcome": envelope(DONE, "success", json!({"operation": SINGLE_OPERATION, "install_operation_id": "op-1", "alias": "alpha"})),
            "alias": "alpha", "changed": true, "applied": true, "restart_required": false,
            "operation_id": "op-1", "request_id": "req-1", "correlation_id": "cor-1",
        });
        let mut outcome = envelope("install_command_refused", "error", json!({
            "operation": SINGLE_OPERATION, "install_refusal": "binding_target_invalid", "alias": "alpha",
            "path": "state/private/device-bindings.json",
        }));
        outcome["causes"] = json!([{"code": "device_binding_reserved", "category": "error", "relation": "caused_by",
            "values": {"device_key": device_key, "serial": serial}}]);
        let refused = json!({"outcome": outcome, "alias": "alpha",
            "message": format!("{serial} may not be bound: {device_key} {ticket_text} {salt}")});
        let wrote = Written::Answered {
            reply: read_reply(Some(0), Some(&applied), &single()),
            read_back: Some(ReadBack::Differs(Said::new("「alpha」生效 本次 USB 第 2 台", "\"alpha\" active USB 2 in this list"))),
        };
        let refusal = Written::Answered { reply: read_reply(Some(1), Some(&refused), &single()), read_back: None };
        let logged = [
            sent_log(&single(), false),
            sent_log(&single(), true),
            sent_log(&pair(), false),
            answer_log(Some(0), Some(&applied)),
            answer_log(Some(1), Some(&refused)),
            answer_log(None, None),
            wrote.log_line(),
            refusal.log_line(),
            Written::NoAnswer { left_running: true, operation_id: Some("op-6".into()) }.log_line(),
            Written::NotSent(Said::new("「alpha」", "\"alpha\"")).log_line(),
        ];
        for line in &logged {
            for word in private {
                assert!(!line.contains(word), "{word:?} in {line:?}");
            }
        }
        // What it does keep: the codes and the ids.
        assert!(logged[3].contains("operation op-1") && logged[3].contains("request req-1") && logged[3].contains("correlation cor-1"), "{}", logged[3]);
        assert!(logged[4].contains("install_refusal=binding_target_invalid") && logged[4].contains("caused_by: device_binding_reserved"), "{}", logged[4]);
        assert!(logged[6].contains("applied") && logged[6].contains("op-1") && logged[6].contains("read back differs"), "{}", logged[6]);
        assert!(logged[7].contains("refused binding_target_invalid") && logged[7].contains("cause device_binding_reserved"), "{}", logged[7]);
        assert!(logged[8].contains("result unknown") && logged[8].contains("op-6"), "{}", logged[8]);
        // The page still shows the Lab's values and message; only the log leaves them out.
        assert!(refusal.shown(&Said::new("", "")).said.en.contains("may not be bound"));
    }

    #[test]
    fn every_refusal_shows_its_code_its_cause_chain_and_the_labs_message_as_given() {
        let what = Said::new("把「alpha」绑定到本次 USB 第 2 台", "bind \"alpha\" to USB 2 in this list");
        let answer = |word: &str, causes: Value, message: Option<&str>| {
            let mut outcome = envelope("install_command_refused", "error", json!({"operation": SINGLE_OPERATION, "install_refusal": word}));
            outcome["causes"] = causes;
            let mut said = json!({"outcome": outcome});
            if let Some(message) = message {
                said["message"] = json!(message);
            }
            said
        };
        let target = answer(
            "binding_target_invalid",
            json!([{"code": "device_binding_reserved", "category": "error", "relation": "caused_by", "values": {"alias": "alpha"},
                    "causes": [{"code": "policy_device_forbidden", "category": "error", "relation": "caused_by"}]}]),
            Some("the phone chosen may not be bound"),
        );
        let unseen = answer("binding_never_seen_before", json!([{"code": "lab_new_problem", "category": "error", "relation": "caused_by"}]), None);
        for (given, code, causes) in [
            (&target, "binding_target_invalid", &["caused_by: device_binding_reserved", "caused_by: policy_device_forbidden"][..]),
            (&unseen, "binding_never_seen_before", &["caused_by: lab_new_problem"][..]),
        ] {
            let reply = read_reply(Some(1), Some(given), &single());
            assert!(matches!(&reply, Reply::Refused { code: found, .. } if found == code), "{reply:?}");
            let shown = Written::Answered { reply, read_back: None }.shown(&what);
            assert!(shown.failed && !shown.sticky);
            for text in [&shown.said.zh, &shown.said.en] {
                assert!(text.contains(code), "{text}");
                for cause in causes {
                    assert!(text.contains(cause), "{text}");
                }
            }
        }
        let shown = Written::Answered { reply: read_reply(Some(1), Some(&target), &single()), read_back: None }.shown(&what);
        assert!(shown.said.zh.contains("Lab 的说明：the phone chosen may not be bound"), "{}", shown.said);
        assert!(shown.said.en.contains("the Lab's message: the phone chosen may not be bound"), "{}", shown.said);
        assert!(shown.said.en.contains(r#"{"alias":"alpha"}"#), "{}", shown.said);
    }

    #[test]
    fn the_page_says_applied_and_restart_required_and_in_effect_only_after_a_matching_read() {
        let what = Said::new("把「alpha」绑定到本次 USB 第 2 台", "bind \"alpha\" to USB 2 in this list");
        let applied = |read_back| Written::Answered {
            reply: Reply::Applied { operation_id: "op-1".into(), restart_required: false },
            read_back,
        };
        let done = applied(Some(ReadBack::Confirmed)).shown(&what);
        assert!(!done.failed && !done.sticky);
        assert!(done.said.zh.starts_with("已生效") && done.said.zh.contains("已应用（applied）是") && done.said.zh.contains("需要重启（restart_required）否"), "{}", done.said);
        assert!(done.said.en.starts_with("In effect") && done.said.en.contains("applied: yes") && done.said.en.contains("restart_required: no"), "{}", done.said);
        for read_back in [Some(ReadBack::Differs(Said::new("「alpha」生效 未绑定", "\"alpha\" active unbound"))),
                          Some(ReadBack::Failed(Said::new("读不到", "unread"))), None] {
            let shown = applied(read_back).shown(&what);
            assert!(shown.failed && shown.sticky);
            assert!(!shown.said.zh.contains("已生效") && !shown.said.en.contains("In effect"), "{}", shown.said);
            assert!(shown.said.zh.contains("applied") && shown.said.en.contains("restart_required: no"), "{}", shown.said);
        }
        let same = Written::Answered { reply: Reply::Unchanged { restart_required: false }, read_back: None }.shown(&what);
        assert!(!same.failed && same.said.zh.contains("已应用（applied）否") && same.said.en.contains("applied: no"), "{}", same.said);

        let words = vec!["op".to_owned(), "resume".to_owned(), "op-2".to_owned()];
        let open = Written::Answered {
            reply: Reply::Unresolved { operation_id: Some("op-2".into()), resume: Some(words), cause: None },
            read_back: None,
        }.shown(&what);
        assert!(open.failed && open.sticky);
        for text in [&open.said.zh, &open.said.en] {
            assert!(text.contains("op-2") && text.contains("actinglab op resume op-2") && text.contains("actinglab op status op-2"), "{text}");
        }
        for left_running in [false, true] {
            let lost = Written::NoAnswer { left_running, operation_id: Some("op-4".into()) }.shown(&what);
            assert!(lost.failed && lost.sticky && lost.said.en.contains("actinglab op resume op-4"), "{}", lost.said);
            assert_eq!(lost.said.zh.contains("仍在运行"), left_running);
        }
        let refused = Written::Answered {
            reply: Reply::Refused {
                code: "binding_ticket_changed".into(), cause: None, operation_id: None,
                chain: "install_command_refused [error]".into(), message: None,
            },
            read_back: None,
        }.shown(&what);
        assert!(refused.failed && !refused.sticky && refused.said.en.contains("binding_ticket_changed"));
        let late = Written::NotSent(lapsed()).shown(&what);
        assert!(late.failed && !late.sticky && late.said.zh.contains("已过 3 分钟") && late.said.en.contains("more than 3 minutes old"), "{}", late.said);
    }

    #[test]
    fn a_review_stays_open_for_its_window_after_its_read_unless_the_clocks_disagree() {
        // A read is accepted only within `status_fresh_seconds`; picking from it is bound by
        // `phones_review_seconds` instead, three minutes unless the settings file says otherwise.
        let tolerance = Duration::from_secs(6);
        let window = review_window();
        assert_eq!(window, Duration::from_secs(180));
        assert_eq!(reread_before(), Duration::from_secs(60));
        let done = ReadTime { at: std::time::Instant::now(), unix_ms: 100_000 };
        let later = |secs: u64, unix_ms: u64| ReadTime { at: done.at + Duration::from_secs(secs), unix_ms };
        assert!(review_open(done, later(7, 107_000), tolerance, window));
        assert!(review_open(done, later(179, 279_000), tolerance, window));
        assert!(!review_open(done, later(180, 280_000), tolerance, window));
        assert!(!review_open(done, later(181, 281_000), tolerance, window));
        // A longer window the file sets holds past three minutes; a shorter one closes before it.
        assert!(review_open(done, later(299, 399_000), tolerance, Duration::from_secs(300)));
        assert!(!review_open(done, later(30, 130_000), tolerance, Duration::from_secs(20)));
        // The wall clock jumped 20 s ahead of the monotonic one, or went back, or reads 0.
        assert!(!review_open(done, later(10, 130_000), tolerance, window));
        assert!(!review_open(done, later(10, 90_000), tolerance, window));
        assert!(!review_open(done, later(10, 0), tolerance, window));
        assert_eq!(review_left(done, later(7, 107_000), tolerance, window), 173);
        let at = ReadTime { at: done.at + Duration::from_millis(7_400), unix_ms: 107_400 };
        assert_eq!(review_left(done, at, tolerance, window), 173);
        assert_eq!(review_left(done, later(7, 107_000), tolerance, Duration::from_secs(90)), 83);
        assert_eq!(review_left(done, later(120, 220_000), tolerance, window), 60);
        assert_eq!(review_left(done, later(180, 280_000), tolerance, window), 0);
        assert_eq!(review_left(done, later(10, 130_000), tolerance, window), 0);
    }

    #[test]
    fn the_window_is_said_as_the_settings_file_sets_it() {
        assert_eq!(window_words(Duration::from_secs(180)), Said::new(" 3 分钟", "3 minutes"));
        assert_eq!(window_words(Duration::from_secs(60)), Said::new("一分钟", "a minute"));
        assert_eq!(window_words(Duration::from_secs(300)), Said::new(" 5 分钟", "5 minutes"));
        assert_eq!(window_words(Duration::from_secs(90)), Said::new(" 90 秒", "90 seconds"));
        let said = lapsed();
        assert_eq!(said.zh, "这次读取已过 3 分钟，或状态已变化，未发送。请重新读取 USB 设备。");
        assert!(said.en.starts_with("This read is more than 3 minutes old"), "{said}");
        let five = window_words(Duration::from_secs(300));
        assert_eq!(format!("这次读取已过{}，", five.zh), "这次读取已过 5 分钟，");
    }

    #[test]
    fn a_read_back_confirms_only_the_chosen_binding_active_and_saved_for_every_member() {
        let row = |alias: &str, active: Value, file: Value, state: &str| json!({
            "instance_alias": alias, "instance_id": format!("id-{alias}"),
            "effective_device_key": active, "file_device_key": file, "state": state,
        });
        let read = |rows: Vec<Value>| json!({"runtime_bindings": {"instances": rows}});
        let (old, new) = (key(1), key(2));
        let bound = read(vec![row("alpha", json!(new), json!(new), "matched")]);
        assert!(verdict(&bound, &single(), Some(new.as_str())));
        assert!(!verdict(&bound, &single(), Some(old.as_str())));
        assert!(!verdict(&bound, &single(), None));
        let half = read(vec![row("alpha", json!(old), json!(new), "different")]);
        assert!(!verdict(&half, &single(), Some(new.as_str())));
        let unbound = read(vec![row("alpha", Value::Null, Value::Null, "matched")]);
        assert!(verdict(&unbound, &single(), None));
        assert!(!verdict(&read(Vec::new()), &single(), None));
        let moved = read(vec![row("a", json!(new), json!(new), "matched"), row("b", json!(new), json!(new), "matched")]);
        assert!(verdict(&moved, &pair(), Some(new.as_str())));
        let split = read(vec![row("a", json!(new), json!(new), "matched"), row("b", json!(old), json!(old), "matched")]);
        assert!(!verdict(&split, &pair(), Some(new.as_str())));
    }

    #[test]
    fn a_write_row_must_be_listed_as_the_table_has_it() {
        let param = |name: &str, form: &str, kind: &str, required: bool, repeat: bool, written: &str| json!({
            "name": name, "form": form, "type": kind, "required": required, "repeat": repeat, "written": written,
        });
        let mut listed = json!({"name": SINGLE_ROW, "writes": true, "runtime": "required", "params": [
            param("alias", "positional", "string", true, false, "<alias>"),
            param("expect", "option", "string", true, false, "--expect <string>"),
            param("device_key", "option", "string", false, false, "--device-key <string>"),
            param("unbind", "switch", "boolean", false, false, "--unbind"),
        ]});
        assert!(write_row(&listed, false));
        assert!(!write_row(&listed, true));
        listed["params"].as_array_mut().expect("params").push(param("hot_only", "switch", "boolean", false, false, "--hot-only"));
        assert!(write_row(&listed, false));
        listed["params"].as_array_mut().expect("params").push(param("reason", "option", "string", true, false, "--reason <string>"));
        assert!(!write_row(&listed, false));
        let mut group = json!({"name": GROUP_ROW, "writes": true, "runtime": "required", "params": [
            param("device_group", "positional", "string", true, false, "<device_group>"),
            param("member", "option", "string", true, true, "--member <string>..."),
            param("expect", "option", "string", true, false, "--expect <string>"),
            param("device_key", "option", "string", true, false, "--device-key <string>"),
        ]});
        assert!(write_row(&group, true));
        group["params"][1]["repeat"] = json!(false);
        assert!(!write_row(&group, true));
        group["params"][1]["repeat"] = json!(true);
        group["writes"] = json!(false);
        assert!(!write_row(&group, true));
        let devices = json!({"params": [
            param("binding_ticket", "switch", "boolean", false, false, "--binding-ticket"),
            param("group_binding_ticket", "option", "string", false, false, "--group-binding-ticket <string>"),
        ]});
        // Without a build that declares the revisions nothing is offered.
        assert_eq!(offers(true, &devices, None), Offers::default());
        assert!(declared(&devices, "binding_ticket", "switch", "boolean", false, false, "--binding-ticket"));
        assert!(ticket_valid(&ticket("b1:"), SINGLE_PREFIX) && !ticket_valid(&ticket("b1:"), GROUP_PREFIX));
        assert!(!ticket_valid(&ticket("b1:").to_uppercase(), SINGLE_PREFIX));
        assert_eq!(list_words(&Ask::Group("pair".into())), lab::words(&["devices", "--with-runtime", "--group-binding-ticket", "pair"]));
        assert_eq!(list_words(&Ask::Single("alpha".into())), lab::words(&["devices", "--with-runtime", "--binding-ticket"]));
    }
}
