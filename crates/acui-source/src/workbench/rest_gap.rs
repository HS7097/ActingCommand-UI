// SPDX-License-Identifier: GPL-3.0-only
//! How long an instance has no task before it rests at home (Workflow #526): what its account's
//! rules panel shows of `instance.<instance id>.idle.return_home_min_gap_ms`, what a person types
//! there, and the change it sends. As everywhere here, nothing out of this file names a key or a
//! wire type, but for the log.
//!
//! The value is the least gap to the next task at which the Runtime rests the instance: the only
//! step of `return_home`, and the first tier of `auto` (Runtime 0e53af5a
//! `contracts/runtime-config.md:1467, 1496-1504, 1540-1548`). So it counts only while the action in
//! effect is one of these, and `auto` takes no idle step on a phone (1574-1577): [`ConfigRead::rest_gap`]
//! has it then, and nothing otherwise.
//!
//! The Runtime holds it in milliseconds and a person sets it in whole minutes. One that is no whole
//! number of minutes is shown as it is, never rounded ([`gap_shown`]).
//!
//! What a person types is checked before it goes ([`RestGap::typed`]), by the pinned crate and not
//! by rules written here: its range by the key's own row (`parse_value`), and under `auto`, where
//! the Runtime refuses one above `idle.min_gap_ms` (`section_check`, 1477-1481), by the crate's own
//! check of the instance's idle keys with the value in place (`EffectiveConfig::idle`). When the
//! rows do not say that gap, it goes, and the Runtime judges.
//!
//! Only the instance's own key is sent. The section's is `hidden`, and the Runtime refuses it from
//! a console (3205-3208). It refuses the instance's too before `actingd-config` 57, where that was
//! hidden as well, so the gap is then only shown ([`RestGap::takes`]).

use std::collections::BTreeMap;

use actingcommand_contract::{
    ConfigParameter, ConfigParameterSource, ConfigSettingChange, FactScalar, FactValue,
    RuntimeConfigManifest, RuntimeFactRecord, RuntimeFactScope, CONFIG_PARAMETERS_FACT_PREFIX,
};
use actingcommand_runtime_config::performance::presets;
use actingcommand_runtime_config::{
    find_row, idle, instance_key, parse_value, rows, ConfigValueProblem, EffectiveConfig, KeyName,
    KeyRange,
};

use super::backends::Drives;
use super::rules::{IdleNow, RestOffer, RuleSetting, REST_REVISION};
use super::{ConfigEdit, ConfigRead, SettingSource, SettingsRead, ShownValue};

/// The key's unit is the millisecond.
const SECOND_MS: u64 = 1_000;
const MINUTE_MS: u64 = 60 * SECOND_MS;

/// A length of time as it is, nothing rounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GapShown {
    /// A whole number of minutes.
    Minutes(u64),
    /// None: its whole minutes, and the seconds over them, to the millisecond (`30`, `0.5`).
    Exact { minutes: u64, seconds: String },
}

/// `ms` milliseconds as they are shown.
pub fn gap_shown(ms: u64) -> GapShown {
    let (minutes, over) = (ms / MINUTE_MS, ms % MINUTE_MS);
    if over == 0 {
        return GapShown::Minutes(minutes);
    }
    let (seconds, thousandths) = (over / SECOND_MS, over % SECOND_MS);
    let seconds = if thousandths == 0 {
        seconds.to_string()
    } else {
        format!("{seconds}.{thousandths:03}").trim_end_matches('0').to_owned()
    };
    GapShown::Exact { minutes, seconds }
}

/// The least and the most whole minutes within `least..=most` milliseconds; `None` when there is
/// no whole minute in it.
pub fn whole_minutes((least, most): (i64, i64)) -> Option<(u64, u64)> {
    let least = u64::try_from(least).ok()?.div_ceil(MINUTE_MS);
    let most = u64::try_from(most).ok()? / MINUTE_MS;
    (least <= most).then_some((least, most))
}

/// The least and the most whole minutes the pinned key table takes of it.
pub fn gap_bounds() -> Option<(u64, u64)> {
    let name = KeyName::PerInstance(idle::RETURN_HOME_MIN_GAP_MS);
    match rows().find(|row| row.name == name)?.range {
        KeyRange::Integer { min, max } => whole_minutes((min, max)),
        KeyRange::Any | KeyRange::Tokens(_) => None,
    }
}

/// What a person typed asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapTyped {
    /// Nothing typed: the configuration file's value.
    Empty,
    /// Whole minutes the pinned crate takes, in milliseconds.
    Whole(u64),
    /// Not sent.
    Not(GapProblem),
}

/// Why what a person typed is not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapProblem {
    /// No whole number.
    NotWhole,
    /// Outside [`gap_bounds`].
    OutOfRange,
    /// Under `auto`, longer than the gap from which the game is closed, `close_ms`.
    PastClose { close_ms: u64 },
}

/// What the field shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapField {
    /// What a person typed, else the value in effect in whole minutes; empty when it is none.
    pub text: String,
    /// The value in effect, where the field does not say it.
    pub now: Option<GapShown>,
}

/// An instance's gap before it rests at home, while the idle action in effect uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestGap {
    /// The value in effect, in milliseconds, where it comes from and whether the Runtime takes a
    /// change of it while it runs; `None` when it does not read.
    pub now: Option<RuleSetting<u64>>,
    /// Whether the Runtime, by the revision it declares, takes a change of it from a console.
    pub takes: RestOffer,
    /// Under `auto`, the gap from which the game is closed, in milliseconds, which this one cannot
    /// exceed, or why that does not read, for the log; `None` under `return_home`, which closes
    /// nothing.
    pub close: Option<Result<u64, String>>,
    instance_id: String,
    /// The instance's idle keys in effect, which the pinned crate's check reads.
    rows: Vec<ConfigParameter>,
}

impl RestGap {
    /// Whether a change of it can be sent at all.
    pub fn changeable(&self) -> bool {
        self.takes == RestOffer::Offered && self.now.as_ref().is_some_and(|now| now.settable)
    }

    /// Whether the value in effect is an online one, which going back to the file drops.
    pub fn online(&self) -> bool {
        self.now.as_ref().is_some_and(|now| now.source == SettingSource::Online)
    }

    /// The field, holding `draft` when a person typed in it.
    pub fn field(&self, draft: Option<&str>) -> GapField {
        let now = self.now.as_ref().map(|now| gap_shown(now.value));
        match (draft, now) {
            (Some(draft), now) => GapField { text: draft.to_owned(), now },
            (None, Some(GapShown::Minutes(minutes))) => {
                GapField { text: minutes.to_string(), now: None }
            }
            (None, now) => GapField { text: String::new(), now },
        }
    }

    /// What `text` asks for, checked as the Runtime would check it.
    pub fn typed(&self, text: &str) -> GapTyped {
        let text = text.trim();
        if text.is_empty() {
            return GapTyped::Empty;
        }
        let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return GapTyped::Not(GapProblem::NotWhole);
        }
        // A number below none, or past what the milliseconds hold, is out of any range.
        let ms = text.parse::<u64>().ok().and_then(|minutes| minutes.checked_mul(MINUTE_MS));
        match ms.filter(|ms| self.in_range(*ms)) {
            None => GapTyped::Not(GapProblem::OutOfRange),
            Some(ms) => match self.past_close(ms) {
                Some(close_ms) => GapTyped::Not(GapProblem::PastClose { close_ms }),
                None => GapTyped::Whole(ms),
            },
        }
    }

    /// Whether "save" with `text` in the field does anything: nothing typed only drops an online
    /// value, and whole minutes only when they are not the value in effect. What is not sent may be
    /// pressed, to be told why.
    pub fn changes(&self, text: &str) -> bool {
        match self.typed(text) {
            GapTyped::Empty => self.online(),
            GapTyped::Whole(ms) => self.now.as_ref().map(|now| now.value) != Some(ms),
            GapTyped::Not(_) => true,
        }
    }

    /// Whether the key's row of the pinned table takes `ms`.
    fn in_range(&self, ms: u64) -> bool {
        let key = gap_key(&self.instance_id);
        find_row(&key)
            .is_some_and(|(row, _)| parse_value(row, &key, &serde_json::Value::from(ms)).is_ok())
    }

    /// The gap from which the game is closed, when the pinned crate's check of the instance's idle
    /// keys refuses `ms` as longer than it. Any other refusal is not of this value.
    fn past_close(&self, ms: u64) -> Option<u64> {
        let Some(Ok(close_ms)) = &self.close else {
            return None;
        };
        let key = gap_key(&self.instance_id);
        let mut parameters: Vec<ConfigParameter> =
            self.rows.iter().filter(|row| row.key != key).cloned().collect();
        parameters.push(ConfigParameter {
            key: key.clone(),
            value: FactScalar::DurationMs(ms),
            source: ConfigParameterSource::Instruction,
            settable: true,
        });
        let manifest = RuntimeConfigManifest { subsystems: Vec::new(), parameters };
        let refused = EffectiveConfig::from_manifest(&manifest)
            .and_then(|config| config.idle(&self.instance_id))
            .err()?;
        let this = refused.config_key() == key
            && refused.problem() == Some(ConfigValueProblem::SectionCheck);
        this.then_some(*close_ms)
    }
}

/// The key of the instance of `instance_id`: its own, never the section's.
fn gap_key(instance_id: &str) -> String {
    instance_key(instance_id, idle::RETURN_HOME_MIN_GAP_MS)
}

/// Whether `key`, which a refusal names, is this gap's: an instance's own, or the section's.
pub(super) fn is_gap_key(key: &str) -> bool {
    find_row(key).is_some_and(|(row, _)| {
        matches!(
            row.name,
            KeyName::PerInstance(idle::RETURN_HOME_MIN_GAP_MS)
                | KeyName::Exact(idle::RETURN_HOME_MIN_GAP_MS)
        )
    })
}

/// Whether an instance that drives `drives` rests at home under `now`, the action in effect: under
/// `return_home` on any device, and under `auto` only where it is known to be an emulator.
fn rests(now: &IdleNow, drives: Option<Drives>) -> bool {
    match now {
        IdleNow::RestAtHome => true,
        IdleNow::Auto => drives == Some(Drives::Emulator),
        IdleNow::Nothing | IdleNow::CloseGame | IdleNow::StopEmulator | IdleNow::Other(_) => false,
    }
}

/// Each instance's own idle keys as the snapshot reports them, by instance id: every row of the
/// `idle` section's members, most of which the console's tiers hide. A row that does not read is
/// left out.
pub(super) fn idle_rows(records: &[RuntimeFactRecord]) -> BTreeMap<String, Vec<ConfigParameter>> {
    let parameters = records
        .iter()
        .filter(|record| {
            record.scope == RuntimeFactScope::Runtime
                && record.key.starts_with(CONFIG_PARAMETERS_FACT_PREFIX)
        })
        .filter_map(|record| match &record.value {
            FactValue::RecordList(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .filter_map(presets::parameter_of_row);
    let mut by_instance: BTreeMap<String, Vec<ConfigParameter>> = BTreeMap::new();
    for parameter in parameters {
        let instance = match find_row(&parameter.key) {
            Some((row, Some(instance))) if is_idle_member(row.name) => instance.to_owned(),
            _ => continue,
        };
        by_instance.entry(instance).or_default().push(parameter);
    }
    by_instance
}

/// Whether `name` is an instance's own key of the `idle` section.
fn is_idle_member(name: KeyName) -> bool {
    match name {
        KeyName::PerInstance(member) => {
            member.strip_prefix(idle::SECTION).is_some_and(|rest| rest.starts_with('.'))
        }
        KeyName::Exact(_) => false,
    }
}

/// The gap from which the game of the instance of `instance_id` is closed, by its own `rows`; why
/// it does not read otherwise, for the log.
fn close_gap(rows: &[ConfigParameter], instance_id: &str) -> Result<u64, String> {
    let key = instance_key(instance_id, idle::MIN_GAP_MS);
    match rows.iter().find(|row| row.key == key).map(|row| &row.value) {
        Some(FactScalar::DurationMs(ms)) => Ok(*ms),
        Some(other) => Err(format!("{key} is no length of time: {other:?}")),
        None => Err(format!("no row of {key} reads")),
    }
}

impl SettingsRead {
    /// The gap in effect of the instance of `instance_id`, by its row: `None` when that does not
    /// read, or there is none.
    fn rest_gap_row(&self, instance_id: &str) -> Option<RuleSetting<u64>> {
        let key = gap_key(instance_id);
        if self.may_be_unread(&key) {
            return None;
        }
        let shown = self.parameters.get(&key)?;
        let ShownValue::Duration(ms) = &shown.value else {
            return None;
        };
        Some(RuleSetting { value: *ms, source: shown.source, settable: shown.settable })
    }
}

impl ConfigRead {
    /// How long the instance of `instance_id` has no task before it rests at home; `None` while
    /// the idle action in effect does not use it, or does not read.
    pub fn rest_gap(&self, instance_id: &str) -> Option<RestGap> {
        let settings = self.settings.as_ref()?;
        let action = settings.idle(instance_id)?.value;
        if !rests(&action, self.drives(instance_id).ok()) {
            return None;
        }
        let rows = self.idle_rows.get(instance_id).cloned().unwrap_or_default();
        Some(RestGap {
            now: settings.rest_gap_row(instance_id),
            takes: RestOffer::of(self.config_revision.as_ref().ok().copied(), REST_REVISION),
            close: (action == IdleNow::Auto).then(|| close_gap(&rows, instance_id)),
            instance_id: instance_id.to_owned(),
            rows,
        })
    }
}

impl ConfigEdit {
    /// How long the instance has no task before it rests at home, in milliseconds
    /// ([`GapTyped::Whole`]), as an online value.
    pub fn rest_gap(instance_id: &str, ms: u64) -> Self {
        Self(vec![ConfigSettingChange { key: gap_key(instance_id), value: Some(ms.into()) }])
    }

    /// The same back to the configuration file's value, or to the section's when the file names
    /// none of the instance's own.
    pub fn rest_gap_back_to_file(instance_id: &str) -> Self {
        Self(vec![ConfigSettingChange { key: gap_key(instance_id), value: None }])
    }
}

#[cfg(test)]
mod tests {
    use actingcommand_contract::{ConfigParameterSource, FactScalar, RuntimeFactRecord};
    use actingcommand_runtime_config::{idle, ui_tier, UiTier};

    use super::super::tests::{parameter, parameters, read_of};
    use super::{
        gap_bounds, gap_key, gap_shown, is_gap_key, whole_minutes, ConfigEdit, ConfigRead, GapField,
        GapProblem, GapShown, GapTyped, RestGap, RestOffer, SettingSource,
    };

    const ID: &str = "i1";
    const GAP: &str = "instance.i1.idle.return_home_min_gap_ms";
    const CLOSE: &str = "instance.i1.idle.min_gap_ms";

    fn word(text: &str) -> FactScalar {
        FactScalar::String(text.to_owned())
    }

    /// The instance's idle keys as a Runtime reports them: `action`, the gap `gap_ms` and the gap
    /// `close_ms` from which the game is closed.
    fn records(action: &str, gap_ms: u64, close_ms: u64) -> Vec<RuntimeFactRecord> {
        let own = |member: &str, value| parameter(&format!("instance.{ID}.{member}"), value);
        vec![parameters(
            "instance",
            vec![
                own(idle::ACTION, word(action)),
                own(idle::MIN_GAP_MS, FactScalar::DurationMs(close_ms)),
                own(idle::CLOSE_APP_WAKE_LEAD_MS, FactScalar::DurationMs(0)),
                own(idle::STOP_EMULATOR_WAKE_LEAD_MS, FactScalar::DurationMs(0)),
                own(idle::RETURN_HOME_MIN_GAP_MS, FactScalar::DurationMs(gap_ms)),
                own(idle::STOP_EMULATOR_MIN_GAP_MS, FactScalar::DurationMs(86_400_000)),
            ],
        )]
    }

    /// `records` without the row of `key`, or with `value` in it.
    fn with_row(
        mut records: Vec<RuntimeFactRecord>,
        key: &str,
        value: Option<FactScalar>,
    ) -> Vec<RuntimeFactRecord> {
        use actingcommand_contract::FactValue;
        for record in &mut records {
            let FactValue::RecordList(rows) = &mut record.value else { panic!("rows") };
            rows.retain(|row| row.get("key") != Some(&word(key)));
            rows.extend(value.clone().map(|value| parameter(key, value)));
        }
        records
    }

    fn gap_of(read: &ConfigRead) -> RestGap {
        read.rest_gap(ID).expect("the action in effect rests")
    }

    /// The gap under `action`, of 10 minutes, the game closed from `close_ms` on.
    fn gap(action: &str, close_ms: u64) -> RestGap {
        gap_of(&read_of(records(action, 600_000, close_ms)))
    }

    #[test]
    fn it_shows_only_while_the_action_in_effect_uses_it() {
        let table = [
            // The action, then whether it shows on an emulator, a phone and a device not known.
            ("none", false, false, false),
            ("close_app", false, false, false),
            ("stop_emulator", false, false, false),
            ("auto", true, false, false),
            ("return_home", true, true, true),
            ("later", false, false, false),
        ];
        for known in idle::ACTION_TOKENS {
            assert!(table.iter().any(|(action, ..)| action == known), "{known}");
        }
        for (action, emulator, phone, unknown) in table {
            for (kind, shows) in [
                (None, emulator),
                (Some("emulator"), emulator),
                (Some("handset"), phone),
                (Some("tablet"), unknown),
            ] {
                let mut records = records(action, 600_000, 1_800_000);
                if let Some(kind) = kind {
                    let row = parameter("instance.i1.device_kind", word(kind));
                    records.push(parameters("instance", vec![row]));
                }
                let read = read_of(records);
                assert_eq!(read.rest_gap(ID).is_some(), shows, "{action} on {kind:?}");
                assert_eq!(read.rest_gap("i2"), None);
            }
        }
    }

    #[test]
    fn a_length_of_time_is_shown_as_it_is() {
        let exact = |minutes, seconds: &str| GapShown::Exact { minutes, seconds: seconds.to_owned() };
        for (ms, shown) in [
            (0, GapShown::Minutes(0)),
            (60_000, GapShown::Minutes(1)),
            (600_000, GapShown::Minutes(10)),
            (86_400_000, GapShown::Minutes(1_440)),
            (59_999, exact(0, "59.999")),
            (60_001, exact(1, "0.001")),
            (90_000, exact(1, "30")),
            (90_500, exact(1, "30.5")),
            (100_000, exact(1, "40")),
            (610_010, exact(10, "10.01")),
        ] {
            assert_eq!(gap_shown(ms), shown, "{ms}");
        }
    }

    #[test]
    fn the_bounds_are_the_whole_minutes_of_a_range() {
        for (range, minutes) in [
            ((60_000, 86_400_000), Some((1, 1_440))),
            ((0, 59_999), Some((0, 0))),
            ((60_001, 179_999), Some((2, 2))),
            ((60_001, 119_999), None),
            ((-1, 60_000), None),
        ] {
            assert_eq!(whole_minutes(range), minutes, "{range:?}");
        }
        assert!(gap_bounds().is_some());
    }

    #[test]
    fn what_is_typed_is_whole_minutes_within_the_pinned_range() {
        let gap = gap("return_home", 1_800_000);
        let not = GapTyped::Not;
        for (text, typed) in [
            ("", GapTyped::Empty),
            ("  ", GapTyped::Empty),
            ("15", GapTyped::Whole(900_000)),
            (" +15 ", GapTyped::Whole(900_000)),
            ("1.5", not(GapProblem::NotWhole)),
            ("1 5", not(GapProblem::NotWhole)),
            ("ten", not(GapProblem::NotWhole)),
            ("-", not(GapProblem::NotWhole)),
            ("-5", not(GapProblem::OutOfRange)),
            ("0", not(GapProblem::OutOfRange)),
            ("18446744073709551615", not(GapProblem::OutOfRange)),
            ("99999999999999999999999", not(GapProblem::OutOfRange)),
        ] {
            assert_eq!(gap.typed(text), typed, "{text:?}");
        }
        // Each end of the pinned table's own range is taken, and nothing past it.
        let (least, most) = gap_bounds().expect("a range");
        for (minutes, taken) in [(least, true), (most, true), (least - 1, false), (most + 1, false)] {
            let typed = gap.typed(&minutes.to_string());
            let expected = if taken {
                GapTyped::Whole(minutes * 60_000)
            } else {
                not(GapProblem::OutOfRange)
            };
            assert_eq!(typed, expected, "{minutes}");
        }
    }

    /// Under `auto` one longer than the gap from which the game is closed is not sent, one as long
    /// is; `return_home` asks nothing of that gap; and when it does not read, the Runtime judges.
    #[test]
    fn only_under_auto_it_cannot_exceed_the_gap_the_game_is_closed_from() {
        let past = |close_ms| GapTyped::Not(GapProblem::PastClose { close_ms });
        for (action, close_ms, text, typed) in [
            ("auto", 1_800_000, "29", GapTyped::Whole(1_740_000)),
            ("auto", 1_800_000, "30", GapTyped::Whole(1_800_000)),
            ("auto", 1_800_000, "31", past(1_800_000)),
            ("auto", 90_500, "1", GapTyped::Whole(60_000)),
            ("auto", 90_500, "2", past(90_500)),
            ("auto", 1_800_000, "1441", GapTyped::Not(GapProblem::OutOfRange)),
            ("return_home", 1_800_000, "31", GapTyped::Whole(1_860_000)),
        ] {
            let gap = gap(action, close_ms);
            assert_eq!(gap.close, (action == "auto").then_some(Ok(close_ms)), "{action}");
            assert_eq!(gap.typed(text), typed, "{action}, {close_ms}, {text}");
        }
        for value in [None, Some(word("30"))] {
            let read = read_of(with_row(records("auto", 600_000, 1_800_000), CLOSE, value));
            let gap = gap_of(&read);
            assert!(matches!(gap.close, Some(Err(_))), "{:?}", gap.close);
            assert_eq!(gap.typed("31"), GapTyped::Whole(1_860_000));
        }
    }

    #[test]
    fn it_is_changed_only_where_the_declared_revision_and_its_row_allow() {
        let mut read = read_of(records("auto", 600_000, 1_800_000));
        for (declared, takes) in [
            (Err("no manifest".to_owned()), RestOffer::Unknown),
            (Ok(56), RestOffer::RuntimeBefore),
            (Ok(57), RestOffer::Offered),
            (Ok(58), RestOffer::Offered),
        ] {
            read.config_revision = declared;
            let gap = gap_of(&read);
            assert_eq!(gap.takes, takes, "{:?}", read.config_revision);
            assert_eq!(gap.changeable(), takes == RestOffer::Offered);
            // Shown either way.
            assert_eq!(gap.now.map(|now| now.value), Some(600_000));
        }
        // A row that is none, or whose value is no length of time, is not shown as another value.
        for value in [None, Some(FactScalar::Integer(600_000))] {
            let gap = gap_of(&read_of(with_row(records("auto", 600_000, 1_800_000), GAP, value)));
            assert_eq!(gap.now, None);
            assert!(!gap.changeable());
        }
        let mut gap = gap("auto", 1_800_000);
        if let Some(now) = &mut gap.now {
            now.settable = false;
        }
        assert!(!gap.changeable());
    }

    #[test]
    fn the_field_holds_what_is_typed_or_the_whole_minutes_in_effect() {
        let half = || GapShown::Exact { minutes: 1, seconds: "30".to_owned() };
        for (gap_ms, draft, text, now) in [
            (600_000, None, "10", None),
            (600_000, Some("12"), "12", Some(GapShown::Minutes(10))),
            (600_000, Some(""), "", Some(GapShown::Minutes(10))),
            (90_000, None, "", Some(half())),
            (90_000, Some("2"), "2", Some(half())),
        ] {
            let gap = gap_of(&read_of(records("return_home", gap_ms, 1_800_000)));
            let field = GapField { text: text.to_owned(), now };
            assert_eq!(gap.field(draft), field, "{gap_ms}, {draft:?}");
        }
    }

    #[test]
    fn save_is_pressed_only_for_a_change_or_to_be_told_why_not() {
        for (online, text, changes) in [
            (false, "", false),
            (true, "", true),
            (false, "10", false),
            (true, "10", false),
            (false, "11", true),
            (false, "ten", true),
            (false, "0", true),
        ] {
            let mut gap = gap("return_home", 1_800_000);
            if let (Some(now), true) = (&mut gap.now, online) {
                now.source = SettingSource::Online;
            }
            assert_eq!(gap.online(), online);
            assert_eq!(gap.changes(text), changes, "{online}, {text:?}");
        }
        // An instruction's row is an online value.
        let mut row = parameter(GAP, FactScalar::DurationMs(600_000));
        row.insert("source".to_owned(), word(ConfigParameterSource::Instruction.as_str()));
        let mut records = with_row(records("return_home", 600_000, 1_800_000), GAP, None);
        records.push(parameters("instance", vec![row]));
        assert!(gap_of(&read_of(records)).online());
    }

    /// Only the instance's own key goes out, which a console may set; the section's is hidden.
    #[test]
    fn only_the_instances_own_key_is_sent() {
        assert_eq!(gap_key(ID), GAP);
        assert_eq!(ConfigEdit::rest_gap(ID, 900_000).line(), format!("{GAP} = 900000"));
        assert_eq!(ConfigEdit::rest_gap_back_to_file(ID).line(), format!("{GAP} back to the file"));
        assert_eq!(ui_tier(GAP), UiTier::Daily);
        assert_eq!(ui_tier(idle::RETURN_HOME_MIN_GAP_MS), UiTier::Hidden);
        for (key, is) in
            [(GAP, true), (idle::RETURN_HOME_MIN_GAP_MS, true), (CLOSE, false), ("other", false)]
        {
            assert_eq!(is_gap_key(key), is, "{key}");
        }
    }
}
