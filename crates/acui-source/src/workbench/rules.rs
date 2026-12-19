// SPDX-License-Identifier: GPL-3.0-only
//! An account's automatic rules (UI-3e1-b): what the main page's rules panel reads of one
//! instance's quiet times, idle action and emulator start, and the changes of settings it sends of
//! them; and the quiet times of every account (UI-3e1-c), which the settings page reads and
//! changes on the same terms as an account's own ([`QuietOf`] says whose list it is). Nothing out
//! of here names a key, a wire word or a wire type, but for the log.
//!
//! What it reads is all in the slow lane's one `RuntimeFactSnapshot`
//! ([`super::ReadLane::read_config`]), the rows the settings page reads too
//! ([`SettingsRead`]), no read of its own:
//!
//! - an instance's own blackout list (`instance.<instance id>.scheduling.blackout`) and the host's
//!   (`scheduling.blackout.host`), whose entries are read by the Runtime's own parser, the one its
//!   configuration check runs (BX-1, Runtime 0.12.39: `BlackoutEntry::parse_list`). That parser
//!   takes a list whole or refuses it whole: a Runtime that runs holds no list it refuses itself,
//!   so one that does not read here is of a newer Runtime, and is shown, never changed. With no
//!   row (the file names none and no online value is set) the list is empty, from its default:
//!   the instance has none of its own, and the host's default is none at all;
//! - its idle action (`instance.<instance id>.idle.action`), which every instance has a row of;
//!   how long it has no task before that rests it at home is [`super::rest_gap`]'s;
//! - its emulator start (`instance.<instance id>.start_emulator`), reported only of an instance
//!   that names it or that an online value sets: with no row it is off. Settable since 0.12.39
//!   (Workflow #429 R-3), and `true` only on an instance bound by discovery
//!   (`discovery_binding_required`); the daemon's start, the emulator watch and the idle wake read
//!   it in effect at each of their decisions.
//!
//! What it sends is one key, of one instance or the host's list, in one `ConfigureSettings`,
//! based on the snapshot's version, as every change of settings here is ([`super::configure`]).
//! A list goes by the key of whose it is ([`ConfigEdit::quiet_times`]), and whole: its entries as
//! [`BlackoutEntry::list_json`] writes them, so an entry this console did not make goes back as
//! the Runtime's parser read it, in the shape that parser reads (a `weekly` entry written without
//! `kind` comes back with it, which reads as the same entry), whole days of the file's own
//! included, and nothing of the entry's shape is spelled here. Before it goes, the list is read
//! back by the same parser, and its size is held against the contract's bound on one value, which
//! the client would otherwise refuse to send at all. The idle action is set only to nothing, to
//! closing the game or, since Workflow #526, to resting at home ([`IdleChoice`]), of which an
//! instance is offered what does something on its device and what its Runtime takes ([`IdleOffer`]):
//! stopping the emulator cannot be spelled here (the owner's ruling 157), and an instance set to it
//! in the file is shown so until a person picks another. Each goes once, whatever comes back.

use std::fmt;

use actingcommand_contract::{ConfigSettingChange, FactScalar, MAX_CONFIG_SETTING_VALUE_BYTES};
use actingcommand_runtime_config::scheduling::{BLACKOUT_HOST, INSTANCE_BLACKOUT};
use actingcommand_runtime_config::{
    idle, instance_key, scalar_json, BlackoutEntry, BlackoutListKey, BlackoutWindow,
    ConfigFailure, IdleAction, KeyName, ValueType, DEVICE_KIND, START_EMULATOR,
};

use super::backends::Drives;
use super::{
    groups, ConfigEdit, ConfigRead, SettingSource, SettingsRead, ShownParameter, ShownValue,
    IDLE_AUTO, IDLE_CLOSE_APP, IDLE_NONE, IDLE_RETURN_HOME, IDLE_STOP_EMULATOR,
};

/// What [`SettingsRead`] keeps of a blackout list's row: its entries as the Runtime's parser reads
/// them, in their order, or why they do not read, for the log.
pub(super) type ListRead = Result<Vec<BlackoutEntry>, String>;

/// The entries of the row of `name`, of the instance `instance` when it is an instance's own,
/// whose value `value` reads as the key's type: `None` for a row of any other key.
pub(super) fn list_read(
    name: KeyName,
    instance: Option<&str>,
    value: &FactScalar,
) -> Option<ListRead> {
    let list = match (name, instance) {
        (KeyName::Exact(BLACKOUT_HOST), None) => BlackoutListKey::Host,
        (KeyName::PerInstance(INSTANCE_BLACKOUT), Some(instance)) => {
            BlackoutListKey::Instance(instance)
        }
        _ => return None,
    };
    let Some(json) = scalar_json(ValueType::List, value) else {
        return Some(Err(format!("{} is no list: {value:?}", list.config_key())));
    };
    Some(BlackoutEntry::parse_list(list, &json).map_err(|failure| failure_line(&failure)))
}

/// What the Runtime's parser refused of a blackout list: the key, the code, the problem, the
/// member it points to and the entry's id. For the log only: the Runtime keeps the pointer and
/// the id to its own configuration check, and its refusal of a change names neither.
fn failure_line(failure: &ConfigFailure) -> String {
    let mut line = format!(
        "{} does not pass the Runtime's blackout parser: {}",
        failure.config_key(),
        failure.failure_code().as_str(),
    );
    if let Some(problem) = failure.problem() {
        line.push_str(&format!(" ({})", problem.as_str()));
    }
    if let Some(field) = failure.field() {
        line.push_str(&format!(" at {field:?}"));
    }
    if let Some(id) = failure.blackout_id() {
        line.push_str(&format!(", entry {id:?}"));
    }
    line
}

/// Whose blackout list it is: the host's, which counts for every instance, or an instance's own.
/// It names the key a change of the list sets; nothing out of here holds that key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietOf {
    /// `scheduling.blackout.host`: the quiet times of every account.
    Host,
    /// `instance.<instance id>.scheduling.blackout` of the instance of this id.
    Instance(String),
}

impl QuietOf {
    /// The list as the Runtime's parser names it.
    fn list_key(&self) -> BlackoutListKey<'_> {
        match self {
            Self::Host => BlackoutListKey::Host,
            Self::Instance(instance_id) => BlackoutListKey::Instance(instance_id),
        }
    }

    /// Its key's name in the key table, which says whether a list with no row is settable.
    fn key_name(&self) -> KeyName {
        match self {
            Self::Host => KeyName::Exact(BLACKOUT_HOST),
            Self::Instance(_) => KeyName::PerInstance(INSTANCE_BLACKOUT),
        }
    }
}

/// Whose list it is, for the log: `instance <id>`, or `the host`.
impl fmt::Display for QuietOf {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Host => formatter.write_str("the host"),
            Self::Instance(instance_id) => write!(formatter, "instance {instance_id}"),
        }
    }
}

/// A blackout list, the host's or an instance's own, its entries in the order read. The entries
/// are the Runtime's own type, which goes no further than this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietList {
    of: QuietOf,
    entries: Vec<BlackoutEntry>,
}

/// One quiet time, as an account's rules panel or the settings page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietShown {
    /// Every week, on the days it starts on (`days[0]` Monday, through `days[6]` Sunday), from
    /// `start_minute` to `end_minute` of the day, both of a clock `utc_offset_minutes` east of UTC:
    /// an end at or before its start ends the next day, and one equal to its start makes a whole
    /// day.
    Weekly { days: [bool; 7], start_minute: u16, end_minute: u16, utc_offset_minutes: i16 },
    /// Once, from `from_ms` until `until_ms`, in unix ms.
    Once { from_ms: u64, until_ms: u64 },
}

/// A weekly quiet time a person adds: the days it starts on (`days[0]` Monday, through `days[6]`
/// Sunday) and its start and end minute of the day, of this computer's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewWeekly {
    pub days: [bool; 7],
    pub start_minute: u16,
    pub end_minute: u16,
}

impl NewWeekly {
    /// The whole of each of `days`, from 0:00 to 0:00 the next day: an end equal to its start
    /// makes a whole day (the contract's weekly entry), so both are 0. Only here is that spelled:
    /// a time a person types with its end equal to its start is the form's to stop.
    pub fn whole_days(days: [bool; 7]) -> Self {
        Self { days, start_minute: 0, end_minute: 0 }
    }
}

/// Why a list was not sent: nothing went to the Runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietNotSent {
    /// Written out, it is longer than the contract lets one value be.
    TooBig,
    /// The Runtime's parser does not take it, or does not read it back as it was made: most
    /// likely more entries than a list holds. Why, for the log only.
    NotTaken(String),
}

impl QuietList {
    /// Whose list it is.
    pub fn of(&self) -> &QuietOf {
        &self.of
    }

    /// Its entries as an editor shows them, in its order.
    pub fn entries(&self) -> impl Iterator<Item = QuietShown> + '_ {
        self.entries.iter().map(shown)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The list without its entry at `index`, every other one as it is; `None` when it has no
    /// such entry.
    pub fn without(&self, index: usize) -> Option<Self> {
        (index < self.entries.len()).then(|| {
            let mut entries = self.entries.clone();
            entries.remove(index);
            Self { of: self.of.clone(), entries }
        })
    }

    /// The list with `new` added at its end, of a clock `utc_offset_minutes` east of UTC, every
    /// other entry as it is, a whole day included; `None` when `new` names no day. Its id is `ui-`
    /// and the time it is made, `now_ms`, in base 36, with `-2`, `-3` and so on after it when the
    /// list has that id already. Whether the Runtime takes the list is
    /// [`ConfigEdit::quiet_times`]'s to find out.
    pub fn with_weekly(
        &self,
        new: &NewWeekly,
        utc_offset_minutes: i16,
        now_ms: u64,
    ) -> Option<Self> {
        let weekdays: Vec<u8> =
            (1u8..=7).zip(new.days).filter_map(|(day, on)| on.then_some(day)).collect();
        if weekdays.is_empty() {
            return None;
        }
        let base = format!("ui-{}", base36(now_ms));
        let mut id = base.clone();
        let mut next = 1u32;
        while self.entries.iter().any(|entry| entry.id == id) {
            next += 1;
            id = format!("{base}-{next}");
        }
        let mut entries = self.entries.clone();
        entries.push(BlackoutEntry {
            id,
            window: BlackoutWindow::Weekly {
                weekdays,
                utc_offset_minutes,
                start_minute_of_day: new.start_minute,
                end_minute_of_day: new.end_minute,
            },
        });
        Some(Self { of: self.of.clone(), entries })
    }
}

fn shown(entry: &BlackoutEntry) -> QuietShown {
    match &entry.window {
        BlackoutWindow::Weekly {
            weekdays,
            utc_offset_minutes,
            start_minute_of_day,
            end_minute_of_day,
        } => {
            // The parser takes days 1 to 7 only, Monday first.
            let mut days = [false; 7];
            for day in weekdays {
                if let Some(on) = usize::from(*day).checked_sub(1).and_then(|at| days.get_mut(at)) {
                    *on = true;
                }
            }
            QuietShown::Weekly {
                days,
                start_minute: *start_minute_of_day,
                end_minute: *end_minute_of_day,
                utc_offset_minutes: *utc_offset_minutes,
            }
        }
        BlackoutWindow::Once { from_unix_ms, until_unix_ms } => {
            QuietShown::Once { from_ms: *from_unix_ms, until_ms: *until_unix_ms }
        }
    }
}

/// `number` in base 36, lower case.
fn base36(mut number: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut digits = Vec::new();
    loop {
        digits.push(char::from(DIGITS[(number % 36) as usize]));
        number /= 36;
        if number == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

/// What an instance does when it has no task soon, as a person may set it here: never stopping
/// its emulator, which this console does not offer (the owner's ruling 157). Which of them an
/// instance is offered is [`IdleOffer`]'s to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleChoice {
    /// `none`.
    Nothing,
    /// `close_app`: the game's application is stopped inside the emulator.
    CloseGame,
    /// `return_home` (Workflow #526 A1): with no task near, or none at all, the instance goes to
    /// its game's home page, once each time it falls idle, and nothing is ever closed or stopped
    /// (Runtime 0e53af5a `contracts/runtime-config.md:1540-1548`).
    RestAtHome,
}

impl IdleChoice {
    /// Every choice, in the order the panel has them.
    pub const ALL: [Self; 3] = [Self::Nothing, Self::CloseGame, Self::RestAtHome];

    /// The action whose word is sent; the threshold a rest is built with here changes no word.
    fn action(self) -> IdleAction {
        match self {
            Self::Nothing => IdleAction::None,
            Self::CloseGame => IdleAction::CloseApp,
            Self::RestAtHome => IdleAction::ReturnHome(0),
        }
    }
}

/// The first `actingd-config` revision that has `return_home`, from which a console may set the
/// rest's gap too ([`super::rest_gap`]), and the first that takes the action of a member of a device
/// group of several (Runtime 0e53af5a `contracts/component-interfaces.md:158, 159`): a Runtime that
/// declares less refuses the change (`out_of_range`, `channel_request_refused`, `section_check`).
pub(super) const REST_REVISION: u64 = 57;
const MEMBER_REST_REVISION: u64 = 58;

/// Whether resting at home is offered, or a change of its gap, or why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestOffer {
    Offered,
    /// The Runtime declares a revision that does not take it of this instance.
    RuntimeBefore,
    /// What the Runtime declares does not read.
    Unknown,
}

impl RestOffer {
    /// What a Runtime that declares `declared` at most, `None` when that does not read, offers of
    /// what came with the revision `needed`.
    pub(super) fn of(declared: Option<u64>, needed: u64) -> Self {
        match declared {
            Some(revision) if revision >= needed => Self::Offered,
            Some(_) => Self::RuntimeBefore,
            None => Self::Unknown,
        }
    }
}

/// Which idle actions an instance is offered (Workflow #526).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleOffer {
    /// What it drives; `None` when that is not known. On a phone only resting at home does
    /// anything: `close_app`, the default, and `auto` are taken there and take no idle step
    /// (Runtime 0e53af5a `contracts/runtime-config.md:1574-1577`).
    pub drives: Option<Drives>,
    /// It is a member of a device group of several, whose device rests by the member in front and
    /// takes no action that closes or stops anything: the Runtime refuses each of a member
    /// (Runtime 0e53af5a `contracts/device-group.md:1223`).
    pub member: bool,
    pub rest: RestOffer,
}

impl IdleOffer {
    /// What an instance is offered by what it drives, `None` when that is not known, `member` when
    /// it is one of a device group of several, and by the highest `actingd-config` revision its
    /// Runtime declares, `None` when that does not read.
    pub fn of(drives: Option<Drives>, member: bool, declared: Option<u64>) -> Self {
        let needed = if member { MEMBER_REST_REVISION } else { REST_REVISION };
        Self { drives, member, rest: RestOffer::of(declared, needed) }
    }

    /// Whether `choice` can be picked: closing the game only of an emulator of its own, where it
    /// is known to do something.
    pub fn offers(self, choice: IdleChoice) -> bool {
        match choice {
            IdleChoice::Nothing => true,
            IdleChoice::CloseGame => !self.member && self.drives == Some(Drives::Emulator),
            IdleChoice::RestAtHome => self.rest == RestOffer::Offered,
        }
    }

    /// Whether `now`, the action in effect, does nothing here though its word says otherwise: one
    /// that closes the game, always or by the idle time, of an application alone on a phone.
    pub fn inert(self, now: &IdleNow) -> bool {
        !self.member
            && self.drives == Some(Drives::Phone)
            && matches!(now, IdleNow::CloseGame | IdleNow::Auto)
    }
}

/// An instance's idle action in effect, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdleNow {
    Nothing,
    CloseGame,
    RestAtHome,
    /// `stop_emulator`: only shown. Any [`IdleChoice`] replaces it.
    StopEmulator,
    /// `auto` (IDLE-2: a tier by the idle time, up to stopping the emulator): only shown too.
    Auto,
    /// A word of the key's range this file has no name for, as written.
    Other(String),
}

impl IdleNow {
    fn of(word: &str) -> Self {
        match word {
            IDLE_NONE => Self::Nothing,
            IDLE_CLOSE_APP => Self::CloseGame,
            IDLE_RETURN_HOME => Self::RestAtHome,
            IDLE_STOP_EMULATOR => Self::StopEmulator,
            IDLE_AUTO => Self::Auto,
            other => Self::Other(other.to_owned()),
        }
    }

    /// The choice it is; none for one only shown.
    pub fn choice(&self) -> Option<IdleChoice> {
        match self {
            Self::Nothing => Some(IdleChoice::Nothing),
            Self::CloseGame => Some(IdleChoice::CloseGame),
            Self::RestAtHome => Some(IdleChoice::RestAtHome),
            Self::StopEmulator | Self::Auto | Self::Other(_) => None,
        }
    }
}

/// One of an instance's rules in effect: its value, where that comes from, and whether the
/// Runtime takes a change of it while it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSetting<T> {
    pub value: T,
    pub source: SettingSource,
    pub settable: bool,
}

/// What a snapshot says of a blackout list, the host's or an instance's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietRead {
    /// Its list in effect: with no row an empty one, from its default, settable as the key
    /// table says.
    Read { list: QuietList, source: SettingSource, settable: bool },
    /// It does not read, so it is shown, never changed: its row does not (the settings' unread
    /// rows count it, `SettingsRead::unread`), a row or a section naming no key may be it
    /// (`None`), or the Runtime's parser does not take its entries (why, for the log).
    Unread(Option<String>),
}

impl SettingsRead {
    /// The quiet times of the instance of `instance_id`, its own list.
    pub fn quiet(&self, instance_id: &str) -> QuietRead {
        self.list_of(QuietOf::Instance(instance_id.to_owned()))
    }

    /// The quiet times of every instance, the host's list, read as an instance's own is: the
    /// Runtime's default names it, so it has a row but where it does not read.
    pub fn host_quiet(&self) -> QuietRead {
        self.list_of(QuietOf::Host)
    }

    /// The list of `of` as the snapshot has it.
    fn list_of(&self, of: QuietOf) -> QuietRead {
        let key = of.list_key().config_key();
        if self.may_be_unread(&key) {
            return QuietRead::Unread(None);
        }
        let Some(shown) = self.parameters.get(&key) else {
            let settable = self.unreported_settable(&key, of.key_name());
            return QuietRead::Read {
                list: QuietList { of, entries: Vec::new() },
                source: SettingSource::Default,
                settable,
            };
        };
        match self.quiet.get(&key) {
            Some(Ok(entries)) => QuietRead::Read {
                list: QuietList { of, entries: entries.clone() },
                source: shown.source,
                settable: shown.settable,
            },
            Some(Err(line)) => QuietRead::Unread(Some(line.clone())),
            // `take` reads a list's entries wherever it keeps its row.
            None => QuietRead::Unread(Some(format!("{key} has a row whose entries were not read"))),
        }
    }

    /// The idle action in effect of the instance of `instance_id`: every instance has a row of it.
    /// `None` when that does not read: its row does not, or a row or a section naming no key may
    /// be it, or there is none.
    pub fn idle(&self, instance_id: &str) -> Option<RuleSetting<IdleNow>> {
        let key = instance_key(instance_id, idle::ACTION);
        if self.may_be_unread(&key) {
            return None;
        }
        let shown = self.parameters.get(&key)?;
        let ShownValue::Word(word) = &shown.value else {
            return None;
        };
        Some(RuleSetting { value: IdleNow::of(word), source: shown.source, settable: shown.settable })
    }

    /// Whether the instance of `instance_id` has `start_emulator` on in effect, from where, and
    /// whether the Runtime takes a change of it. With no row it is off, from its default, and
    /// settable as `unreported_settable` reckons. `None` when that does not read, as
    /// [`SettingsRead::start_emulator`] has it.
    pub fn start_row(&self, instance_id: &str) -> Option<RuleSetting<bool>> {
        let key = instance_key(instance_id, START_EMULATOR);
        if self.may_be_unread(&key) {
            return None;
        }
        match self.parameters.get(&key) {
            Some(ShownParameter { value: ShownValue::Flag(on), source, settable }) => {
                Some(RuleSetting { value: *on, source: *source, settable: *settable })
            }
            Some(_) => None,
            None => Some(RuleSetting {
                value: false,
                source: SettingSource::Default,
                settable: self.unreported_settable(&key, KeyName::PerInstance(START_EMULATOR)),
            }),
        }
    }

    /// Whether the row of `key` may be among those that do not read: one of that key is, or one
    /// that names no key, or a section that is no list of rows.
    pub(super) fn may_be_unread(&self, key: &str) -> bool {
        self.unread.iter().any(|row| row.key().map_or(true, |unread| unread == key))
    }
}

impl ConfigRead {
    /// What the instance of `instance_id` drives: its `device_kind` row's word, and an emulator
    /// with no such row (Runtime 0e53af5a `contracts/runtime-config.md:3243-3244`). Why it is not
    /// known, for the log: the row's word or value, or a row or a section that does not read and
    /// may be it.
    pub fn drives(&self, instance_id: &str) -> Result<Drives, String> {
        if let Some(read) = self.device_kinds.get(instance_id) {
            return read.clone();
        }
        let key = instance_key(instance_id, DEVICE_KIND);
        match &self.settings {
            Some(settings) if !settings.may_be_unread(&key) => Ok(Drives::Emulator),
            _ => Err("no such row, and some of the settings do not read".to_owned()),
        }
    }

    /// Which idle actions the instance of `instance_id` is offered, by what it drives, the device
    /// groups the configuration names and what the Runtime declares.
    pub fn idle_offer(&self, instance_id: &str) -> IdleOffer {
        let member = groups::of_several(&self.device_groups, instance_id);
        let declared = self.config_revision.as_ref().ok().copied();
        IdleOffer::of(self.drives(instance_id).ok(), member, declared)
    }

    /// Whether the idle action in effect of the instance of `instance_id` does nothing on its
    /// device ([`IdleOffer::inert`]); not when it does not read.
    pub fn idle_inert(&self, instance_id: &str) -> bool {
        let now = self.settings.as_ref().and_then(|settings| settings.idle(instance_id));
        now.is_some_and(|now| self.idle_offer(instance_id).inert(&now.value))
    }
}

impl ConfigEdit {
    /// The blackout list as `list` has it, as an online value of the key of whose it is, the
    /// host's or an instance's own: its entries as the Runtime's parser reads them, each written as
    /// that parser reads it back, a whole day as well as any other. Not when the parser does not
    /// take it as made, or it is longer than one value may be: nothing is sent then.
    pub fn quiet_times(list: &QuietList) -> Result<Self, QuietNotSent> {
        let key = list.of.list_key();
        let value = BlackoutEntry::list_json(&list.entries);
        match BlackoutEntry::parse_list(key, &value) {
            Ok(read) if read == list.entries => {}
            Ok(_) => {
                return Err(QuietNotSent::NotTaken(format!(
                    "{} reads back as other entries than were made",
                    key.config_key(),
                )));
            }
            Err(failure) => return Err(QuietNotSent::NotTaken(failure_line(&failure))),
        }
        // The contract's bound is on the value written out compactly, as `Display` writes it.
        if value.to_string().len() > MAX_CONFIG_SETTING_VALUE_BYTES {
            return Err(QuietNotSent::TooBig);
        }
        Ok(Self(vec![ConfigSettingChange { key: key.config_key(), value: Some(value) }]))
    }

    /// The blackout list of `of` set online to none at all: an empty list, whatever the file
    /// names.
    pub fn quiet_times_none(of: &QuietOf) -> Self {
        let key = of.list_key().config_key();
        Self(vec![ConfigSettingChange { key, value: Some(BlackoutEntry::list_json(&[])) }])
    }

    /// The blackout list of `of` back to the configuration file's: the online one is dropped,
    /// which leaves an instance none of its own when the file names none, and the host its
    /// default, none at all.
    pub fn quiet_times_back_to_file(of: &QuietOf) -> Self {
        let key = of.list_key().config_key();
        Self(vec![ConfigSettingChange { key, value: None }])
    }

    /// The instance's idle action, as an online value.
    pub fn idle_action(instance_id: &str, choice: IdleChoice) -> Self {
        Self(vec![ConfigSettingChange {
            key: instance_key(instance_id, idle::ACTION),
            value: Some(choice.action().as_str().into()),
        }])
    }

    /// The instance's idle action back to the configuration file's, or to the section's when the
    /// file names none of its own.
    pub fn idle_action_back_to_file(instance_id: &str) -> Self {
        Self(vec![ConfigSettingChange { key: instance_key(instance_id, idle::ACTION), value: None }])
    }

    /// Whether the Runtime starts and watches the instance's emulator, as an online value. On
    /// only for an instance bound by discovery: the Runtime refuses it of any other
    /// (`discovery_binding_required`).
    pub fn start_emulator(instance_id: &str, on: bool) -> Self {
        Self(vec![ConfigSettingChange {
            key: instance_key(instance_id, START_EMULATOR),
            value: Some(on.into()),
        }])
    }

    /// The same back to the configuration file's value, or to off when the file names none.
    pub fn start_emulator_back_to_file(instance_id: &str) -> Self {
        Self(vec![ConfigSettingChange {
            key: instance_key(instance_id, START_EMULATOR),
            value: None,
        }])
    }
}

#[cfg(test)]
mod tests {
    use actingcommand_runtime_config::idle;

    use super::{Drives, IdleChoice, IdleNow, IdleOffer, RestOffer};

    /// The words `offer` lets a person pick, in the panel's order.
    fn offered(offer: IdleOffer) -> Vec<&'static str> {
        IdleChoice::ALL
            .into_iter()
            .filter(|choice| offer.offers(*choice))
            .map(|choice| choice.action().as_str())
            .collect()
    }

    /// One row for each kind of device, alone or shared: whether closing the game is offered, the
    /// first revision resting is offered from, and the words in effect that do nothing there.
    #[test]
    fn what_is_offered_goes_by_the_device_its_group_and_the_runtime() {
        let none: &[&str] = &[];
        let closing: &[&str] = &["close_app", "auto"];
        for (drives, member, closes, rests_from, inert) in [
            (Some(Drives::Emulator), false, true, 57, none),
            (Some(Drives::Emulator), true, false, 58, none),
            (Some(Drives::Phone), false, false, 57, closing),
            (Some(Drives::Phone), true, false, 58, none),
            (None, false, false, 57, none),
            (None, true, false, 58, none),
        ] {
            for declared in [None, Some(0), Some(56), Some(57), Some(58), Some(70)] {
                let case = format!("{drives:?}, member {member}, {declared:?}");
                let rest = match declared {
                    None => RestOffer::Unknown,
                    Some(revision) if revision < rests_from => RestOffer::RuntimeBefore,
                    Some(_) => RestOffer::Offered,
                };
                let offer = IdleOffer::of(drives, member, declared);
                assert_eq!(offer, IdleOffer { drives, member, rest }, "{case}");
                let mut words = vec!["none"];
                if closes {
                    words.push("close_app");
                }
                if rest == RestOffer::Offered {
                    words.push("return_home");
                }
                assert_eq!(offered(offer), words, "{case}");
                let does_nothing: Vec<&str> = idle::ACTION_TOKENS
                    .iter()
                    .copied()
                    .filter(|word| offer.inert(&IdleNow::of(word)))
                    .collect();
                assert_eq!(does_nothing, inert, "{case}");
            }
        }
    }

    /// What a member of several is offered is what the pinned Runtime takes of one.
    #[test]
    fn a_member_is_offered_only_what_closes_nothing() {
        let offer = IdleOffer::of(Some(Drives::Emulator), true, Some(58));
        assert_eq!(offered(offer), idle::NEVER_CLOSING_TOKENS);
    }

    #[test]
    fn every_action_of_the_pinned_runtime_has_a_name_and_only_three_are_choices() {
        for choice in IdleChoice::ALL {
            assert_eq!(IdleNow::of(choice.action().as_str()).choice(), Some(choice));
        }
        let only_shown: Vec<&str> = idle::ACTION_TOKENS
            .iter()
            .copied()
            .filter(|word| IdleNow::of(word).choice().is_none())
            .collect();
        assert_eq!(only_shown, ["stop_emulator", "auto"]);
        for word in idle::ACTION_TOKENS {
            assert!(!matches!(IdleNow::of(word), IdleNow::Other(_)), "{word}");
        }
        assert_eq!(IdleNow::of("later").choice(), None);
    }
}
