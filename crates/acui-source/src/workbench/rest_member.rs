// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #526: the member a shared device rests on (Runtime 0.12.193,
//! contracts/device-group.md, "The member the device rests on"). One settings change,
//! never a switch of applications or a change of how the chosen member rests.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use actingcommand_contract::{
    config_parameter_fact_section, validate_instance_alias, ConfigParameterSource,
    ConfigSettingChange, FactScalar, FactValue, RuntimeFactRecord, RuntimeFactScope,
    CONFIG_INSTANCE_PARAMETERS_FACT_PREFIX, CONFIG_INSTANCE_SECTION, CONFIG_PARAMETERS_FACT_PREFIX,
};
use actingcommand_runtime_client::{ConfiguredSettings, RuntimeClient, RuntimeClientError};
use actingcommand_runtime_config::{
    device_state, find_row, idle, instance_key, performance::presets, KeyName, DEVICE_GROUP,
};
use acui_rows::code;

use super::{
    configure_config, configure_failed, setting_source, ConfigEdit, ConfigOutcome, ConfigRead,
    InstanceLive, SettingSource,
};
use crate::connected_build::ConnectedBuild;
use crate::{runtime_connection, ClientFailure, FACT_PREFIX_REVISION};

const REST_REVISION: u64 = 70;

/// A reason the choice cannot be based on what was read, for the technical log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem(String);

impl Problem {
    pub fn line(&self) -> &str {
        &self.0
    }
}

impl From<RuntimeClientError> for Problem {
    fn from(error: RuntimeClientError) -> Self {
        Self(format!(
            "rest member read: {:?}",
            ClientFailure::from(error)
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    pub alias: String,
    /// None only for a complete entry that does not name the key (false).
    pub source: Option<SettingSource>,
}

/// The whole choice shown for confirmation. Compare it again before sending: a Runtime
/// restart can keep the same configuration version, and a setting's source matters too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub members: Vec<Member>,
    pub selected: Option<String>,
    pub protected: bool,
    protection_source: SettingSource,
    build: ConnectedBuild,
    version: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Entry {
    group: Option<String>,
    rest: Option<(bool, SettingSource)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rows {
    version: u64,
    entries: BTreeMap<String, Entry>,
    protection: (bool, SettingSource),
    owner: Option<Result<ConnectedBuild, Problem>>,
}

/// The rail can leave an unreadable group out. A write must not turn a broken or
/// misplaced row into a missing one. Runtime config 70 already has one parameter
/// fact per instance; removed instances can still have an empty fact (client 29).
pub(super) fn read(records: &[RuntimeFactRecord], version: Option<u64>) -> Result<Rows, Problem> {
    let version = version.ok_or_else(|| Problem("missing config_version".into()))?;
    let mut entries = BTreeMap::new();
    let mut protection = None;
    let mut seen = BTreeSet::new();
    for record in records
        .iter()
        .filter(|record| record.scope == RuntimeFactScope::Runtime)
    {
        let Some(section) = record.key.strip_prefix(CONFIG_PARAMETERS_FACT_PREFIX) else {
            continue;
        };
        let id = record
            .key
            .strip_prefix(CONFIG_INSTANCE_PARAMETERS_FACT_PREFIX);
        if id.is_none() && section != device_state::SECTION && section != CONFIG_INSTANCE_SECTION {
            // A misplaced choice is not an absent choice. Ignore unrelated settings
            // here, including unknown ones from newer sections.
            if let FactValue::RecordList(rows) = &record.value {
                for row in rows {
                    let Some(FactScalar::String(key)) = row.get(super::ROW_KEY) else {
                        continue;
                    };
                    if key == device_state::IN_USE_GATE
                        || find_row(key).is_some_and(|(row, _)| {
                            matches!(
                                row.name,
                                KeyName::PerInstance(DEVICE_GROUP | idle::REST_DEVICE_HERE)
                            )
                        })
                    {
                        return Err(Problem(format!("misplaced parameter: {key}")));
                    }
                }
            }
            continue;
        }
        if !seen.insert(section) {
            return Err(Problem(format!("duplicate fact: {}", record.key)));
        }
        let FactValue::RecordList(rows) = &record.value else {
            return Err(Problem(format!("not a parameter list: {}", record.key)));
        };
        if rows.is_empty() {
            continue;
        }
        if section == CONFIG_INSTANCE_SECTION {
            return Err(Problem("unexpected combined instance parameters".into()));
        }
        let group_key = id.map(|id| instance_key(id, DEVICE_GROUP));
        let rest_key = id.map(|id| instance_key(id, idle::REST_DEVICE_HERE));
        let mut entry = Entry::default();
        let mut keys = BTreeSet::new();
        for row in rows {
            let Some(FactScalar::String(key)) = row.get(super::ROW_KEY) else {
                return Err(Problem(format!("keyless parameter of {}", record.key)));
            };
            if config_parameter_fact_section(key) != section || !keys.insert(key) {
                return Err(Problem(format!("misplaced or duplicate parameter: {key}")));
            }
            let is_group = group_key.as_ref() == Some(key);
            let is_rest = rest_key.as_ref() == Some(key);
            if !is_group && !is_rest && key != device_state::IN_USE_GATE {
                continue;
            }
            let parameter = presets::parameter_of_row(row)
                .ok_or_else(|| Problem(format!("unreadable parameter: {key}")))?;
            let source = setting_source(parameter.source);
            match parameter.value {
                FactScalar::String(name)
                    if is_group
                        && !parameter.settable
                        && source == SettingSource::File
                        && name.len() <= 64
                        && validate_instance_alias(&name).is_ok() =>
                {
                    entry.group = Some(name);
                }
                FactScalar::Boolean(value)
                    if is_rest
                        && parameter.settable
                        && matches!(source, SettingSource::File | SettingSource::Online) =>
                {
                    entry.rest = Some((value, source));
                }
                FactScalar::Boolean(value)
                    if key == device_state::IN_USE_GATE
                        && parameter.settable
                        && source != SettingSource::Discovered =>
                {
                    protection = Some((value, source));
                }
                _ => {
                    return Err(Problem(format!(
                        "invalid type, source or permission: {key}"
                    )))
                }
            }
        }
        if let Some(id) = id {
            entries.insert(id.to_owned(), entry);
        }
    }
    let protection =
        protection.ok_or_else(|| Problem("missing device_state.in_use_gate".into()))?;
    Ok(Rows {
        version,
        entries,
        protection,
        owner: None,
    })
}

impl Rows {
    /// On the slow lane only. A single application needs no device-wide choice.
    pub(super) fn check_owner(
        &mut self,
        client: &RuntimeClient,
        revision: &Result<u64, String>,
        cache: &mut Option<ConnectedBuild>,
    ) {
        if !matches!(revision, Ok(value) if *value >= REST_REVISION) {
            return;
        }
        let mut names = BTreeSet::new();
        if self
            .entries
            .values()
            .filter_map(|e| e.group.as_ref())
            .any(|name| !names.insert(name))
        {
            let verified = ConnectedBuild::verify(client, cache.as_ref()).map_err(Problem);
            *cache = verified.as_ref().ok().cloned();
            self.owner = Some(verified);
        }
    }

    fn group<'a>(
        &self,
        epoch: &str,
        revision: u64,
        instances: impl Iterator<Item = (String, &'a str)>,
        id: &str,
    ) -> Result<Option<Group>, Problem> {
        let entry = self
            .entries
            .get(id)
            .ok_or_else(|| Problem("missing instance fact".into()))?;
        let Some(name) = &entry.group else {
            return Ok(None);
        };
        let mut ids = BTreeSet::new();
        let mut aliases = BTreeSet::new();
        let mut members = Vec::new();
        let mut selected = None;
        for (id, alias) in instances {
            let row = self
                .entries
                .get(&id)
                .ok_or_else(|| Problem("status has an instance without parameters".into()))?;
            if id.is_empty()
                || !ids.insert(id.clone())
                || validate_instance_alias(alias).is_err()
                || !aliases.insert(alias)
            {
                return Err(Problem("ambiguous status instance or alias".into()));
            }
            if row.group.as_ref() == Some(name) {
                if matches!(row.rest, Some((true, _))) && selected.replace(id.clone()).is_some() {
                    return Err(Problem("several selected rest members".into()));
                }
                members.push(Member {
                    id,
                    alias: alias.to_owned(),
                    source: row.rest.map(|(_, source)| source),
                });
            }
        }
        if ids.len() != self.entries.len() || epoch.is_empty() {
            return Err(Problem(
                "incomplete status for these instance parameters".into(),
            ));
        }
        if members.len() < 2 {
            return Ok(None);
        }
        let build = self
            .owner
            .as_ref()
            .ok_or_else(|| Problem("unverified Runtime build".into()))?
            .as_ref()
            .map_err(Clone::clone)?;
        if build.epoch() != epoch || build.config != revision || build.config < REST_REVISION {
            return Err(Problem(
                "Runtime owner or configuration capability changed".into(),
            ));
        }
        members.sort_by(|a, b| a.alias.cmp(&b.alias));
        Ok(Some(Group {
            name: name.clone(),
            members,
            selected,
            protected: self.protection.0,
            protection_source: self.protection.1,
            build: build.clone(),
            version: self.version,
        }))
    }
}

/// The application's whole group, under the current Status of this snapshot's owner.
/// Nothing to choose for an older Runtime or an application alone on its device.
pub fn group(
    read: &ConfigRead,
    instances: &[InstanceLive],
    id: &str,
) -> Result<Option<Group>, Problem> {
    let revision = *read
        .config_revision
        .as_ref()
        .map_err(|why| Problem(why.clone()))?;
    if revision < REST_REVISION {
        return Ok(None);
    }
    let rows = read.rest_members.as_ref().map_err(Clone::clone)?;
    if read.version != Some(rows.version) {
        return Err(Problem("settings rows behind a write".into()));
    }
    let listed = instances
        .iter()
        .map(|i| (i.instance_id.clone(), i.alias.as_str()));
    rows.group(&read.epoch, revision, listed, id)
}

impl Group {
    pub fn version(&self) -> u64 {
        self.version
    }

    fn read_again(&self, client: &RuntimeClient) -> Result<Self, Problem> {
        if code(&client.runtime_info().owner_epoch()) != self.build.epoch() {
            return Err(Problem("Runtime owner changed".into()));
        }
        let build = ConnectedBuild::verify(client, None).map_err(Problem)?;
        if self.build != build || build.config < REST_REVISION {
            return Err(Problem("Runtime executable or manifest changed".into()));
        }
        let by_prefixes = build.client >= FACT_PREFIX_REVISION;
        let status = client.status()?;
        if code(&status.owner_epoch()) != build.epoch() {
            return Err(Problem("Status owner changed".into()));
        }
        let facts =
            client.runtime_fact_snapshot_kept(&[CONFIG_PARAMETERS_FACT_PREFIX], by_prefixes)?;
        let mut rows = read(&facts.snapshot.records, facts.config_version)?;
        rows.owner = Some(ConnectedBuild::verify(client, Some(&build)).map_err(Problem));
        let listed = status
            .instances()
            .iter()
            .map(|i| (code(&i.instance_id()), i.instance_alias()));
        let first = self
            .members
            .first()
            .ok_or_else(|| Problem("empty device group".into()))?;
        rows.group(build.epoch(), build.config, listed, &first.id)?
            .ok_or_else(|| Problem("device group no longer shared".into()))
    }

    /// Follow the foreground by explicitly setting the old member false. Clearing
    /// its instruction could make the file select it again.
    fn edit(&self, target: Option<&str>) -> Result<Option<ConfigEdit>, Problem> {
        if self.selected.as_deref() == target {
            return Ok(None);
        }
        if self.protected && target.is_some() {
            return Err(Problem("device_state.in_use_gate is on".into()));
        }
        let mut changes = Vec::new();
        for (id, value) in [(self.selected.as_deref(), false), (target, true)] {
            if let Some(id) = id {
                if !self.members.iter().any(|member| member.id == id) {
                    return Err(Problem("not a member of this device".into()));
                }
                changes.push(ConfigSettingChange {
                    key: instance_key(id, idle::REST_DEVICE_HERE),
                    value: Some(value.into()),
                });
            }
        }
        Ok(Some(ConfigEdit(changes)))
    }

    /// A completed reply gives the effective settings in request order. Only a fresh
    /// read at its version confirms that this exact group now has the requested values.
    fn verify(
        &self,
        target: Option<&str>,
        edit: &ConfigEdit,
        answer: &ConfiguredSettings,
        after: &Group,
    ) -> Result<u64, Problem> {
        let version = answer
            .config_version
            .ok_or_else(|| Problem("no config_version in settings receipt".into()))?;
        if version == self.version
            || answer.settings.len() != edit.0.len()
            || !answer.settings.iter().zip(&edit.0).all(|(got, sent)| {
                got.key == sent.key
                    && got.source == ConfigParameterSource::Instruction
                    && matches!(got.value, FactScalar::Boolean(value)
                        if Some(value) == sent.value.as_ref().and_then(serde_json::Value::as_bool))
            })
        {
            return Err(Problem("unexpected rest member receipt".into()));
        }
        let mut expected = self.clone();
        expected.version = version;
        expected.selected = target.map(str::to_owned);
        for member in &mut expected.members {
            let id = Some(member.id.as_str());
            if self.selected.as_deref() == id || target == id {
                member.source = Some(SettingSource::Online);
            }
        }
        if &expected != after {
            return Err(Problem(
                "rest member read does not match the settings receipt".into(),
            ));
        }
        Ok(version)
    }
}

#[derive(Debug, Clone)]
pub enum Outcome {
    /// The configuration alone; the idle check may switch applications later.
    Confirmed {
        version: u64,
    },
    /// The Runtime answered success, but its reply or the read after it did not verify.
    Unverified(Problem),
    /// The basis of the choice changed or could no longer be read. Nothing was sent.
    Changed(Problem),
    /// Keep the original distinction between refused, conflict, not sent and uncertain.
    Rejected(ConfigOutcome),
    Unchanged,
}

/// Off the event loop. Ask only the Runtime the user confirmed, once, on the same
/// connection as both reads. Never retry a write, including one with no receipt.
pub fn save(root: &Path, group: &Group, target: Option<&str>) -> Outcome {
    let edit = match group.edit(target) {
        Ok(Some(edit)) => edit,
        Ok(None) => return Outcome::Unchanged,
        Err(problem) => return Outcome::Changed(problem),
    };
    let client = match runtime_connection(configure_config(root)) {
        Ok(client) => client,
        Err(error) => return Outcome::Rejected(ConfigOutcome::NotSent(ClientFailure::from(error))),
    };
    match group.read_again(&client) {
        Ok(now) if &now == group => {}
        Ok(_) => return Outcome::Changed(Problem("rest member choice changed".into())),
        Err(problem) => return Outcome::Changed(problem),
    }
    let answer = match client.configure_settings(edit.0.clone(), Some(group.version)) {
        Ok(answer) => answer,
        Err(error) => return Outcome::Rejected(configure_failed(error, false)),
    };
    match group
        .read_again(&client)
        .and_then(|after| group.verify(target, &edit, &answer, &after))
    {
        Ok(version) => Outcome::Confirmed { version },
        Err(problem) => Outcome::Unverified(Problem(format!(
            "settings answered at {:?}, {} changed keys: {}",
            answer.config_version,
            answer.settings.len(),
            problem.line()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{parameter, parameters, read_of};
    use super::*;
    use actingcommand_contract::ConfiguredSetting;

    fn member(id: &str, name: &str, rest: Option<(bool, &str)>) -> RuntimeFactRecord {
        let mut group = parameter(
            &instance_key(id, DEVICE_GROUP),
            FactScalar::String(name.into()),
        );
        group.insert("source".into(), FactScalar::String("explicit".into()));
        group.insert("settable".into(), FactScalar::Boolean(false));
        let mut rows = vec![group];
        if let Some((value, source)) = rest {
            let mut row = parameter(
                &instance_key(id, idle::REST_DEVICE_HERE),
                FactScalar::Boolean(value),
            );
            row.insert("source".into(), FactScalar::String(source.into()));
            rows.push(row);
        }
        parameters(&format!("instance.{id}"), rows)
    }

    fn gate(value: bool) -> RuntimeFactRecord {
        parameters(
            "device_state",
            vec![parameter(
                device_state::IN_USE_GATE,
                FactScalar::Boolean(value),
            )],
        )
    }

    fn listed() -> impl Iterator<Item = (String, &'static str)> {
        [("i1".to_owned(), "first"), ("i2".to_owned(), "second")].into_iter()
    }

    fn choice(records: &[RuntimeFactRecord], version: u64) -> Result<Option<Group>, Problem> {
        let mut rows = read(records, Some(version))?;
        rows.owner = Some(Ok(ConnectedBuild::sample("owner", REST_REVISION)));
        rows.group("owner", REST_REVISION, listed(), "i1")
    }

    #[test]
    fn a_choice_requires_a_report_for_every_live_member_and_only_one_selected() {
        let a = member("i1", "shared", Some((true, "explicit")));
        let b = member("i2", "shared", None);
        let mut old = read_of(vec![]);
        old.config_revision = Ok(69);
        assert_eq!(group(&old, &[], "i1"), Ok(None));
        assert!(choice(&[a.clone(), b.clone()], 1).is_err());
        assert!(choice(&[gate(false), a.clone()], 1).is_err());
        let mut misplaced = member("i2", "shared", Some((true, "explicit")));
        misplaced.key = super::super::config_parameters_fact_key("idle");
        assert!(choice(&[gate(false), a.clone(), b.clone(), misplaced], 1).is_err());
        assert!(choice(
            &[
                gate(false),
                a.clone(),
                b.clone(),
                member("i3", "shared", None)
            ],
            1
        )
        .is_err());
        assert!(choice(
            &[
                gate(false),
                a.clone(),
                member("i2", "shared", Some((true, "instruction")))
            ],
            1
        )
        .is_err());
        assert!(choice(
            &[
                gate(false),
                a.clone(),
                member("i2", "shared", Some((false, "unknown")))
            ],
            1
        )
        .is_err());
        assert_eq!(
            choice(&[gate(false), a.clone(), member("i2", "other", None)], 1),
            Ok(None)
        );
        let alone = parameters(
            "instance.i1",
            vec![parameter(
                "instance.i1.idle.action",
                FactScalar::String("none".into()),
            )],
        );
        assert_eq!(choice(&[gate(false), alone, b.clone()], 1), Ok(None));
        let records = [gate(false), a, b, parameters("instance.removed", vec![])];
        assert!(read(&records, None).is_err());
        let shared = choice(&records, 1).unwrap().unwrap();
        assert_eq!(shared.members[1].source, None);
        let mut rows = read(&records, Some(1)).unwrap();
        assert!(rows.group("owner", 70, listed(), "i1").is_err());
        rows.owner = Some(Ok(ConnectedBuild::sample("owner", 70)));
        assert!(rows.group("new owner", 70, listed(), "i1").is_err());
        assert!(rows.group("owner", 71, listed(), "i1").is_err());
        assert_eq!(
            rows.group("owner", 70, listed(), "i1").unwrap(),
            Some(shared)
        );
        let mut behind = read_of(vec![]);
        behind.config_revision = Ok(70);
        behind.rest_members = Ok(rows);
        behind.version = Some(2);
        assert!(group(&behind, &[], "i1")
            .unwrap_err()
            .line()
            .contains("behind"));
    }

    #[test]
    fn following_the_foreground_overrides_a_file_selection_and_never_disables_protection() {
        let a = member("i1", "shared", None);
        let b = member("i2", "shared", None);
        let protected = choice(&[gate(true), a, b.clone()], 1).unwrap().unwrap();
        assert!(protected.edit(Some("i1")).is_err());
        assert!(protected.edit(None).unwrap().is_none());
        let a = member("i1", "shared", Some((true, "explicit")));
        let current = choice(&[gate(false), a, b], 1).unwrap().unwrap();
        assert!(current.edit(Some("i1")).unwrap().is_none());
        assert!(current.edit(Some("not-a-member")).is_err());
        let edit = current.edit(None).unwrap().unwrap();
        assert_eq!(edit.0.len(), 1);
        assert_eq!(edit.0[0].key, "instance.i1.idle.rest_device_here");
        assert_eq!(edit.0[0].value, Some(false.into()));
    }

    #[test]
    fn a_move_is_one_change_and_only_its_confirming_read_counts() {
        let a = member("i1", "shared", Some((true, "explicit")));
        let before = choice(&[gate(false), a, member("i2", "shared", None)], 8)
            .unwrap()
            .unwrap();
        let target = Some("i2");
        let edit = before.edit(target).unwrap().unwrap();
        let changed = |id, flag| ConfiguredSetting {
            key: instance_key(id, idle::REST_DEVICE_HERE),
            value: FactScalar::Boolean(flag),
            source: ConfigParameterSource::Instruction,
        };
        let mut receipt = ConfiguredSettings {
            settings: vec![changed("i1", false), changed("i2", true)],
            config_version: Some(4),
        };
        let a = member("i1", "shared", Some((false, "instruction")));
        let b = member("i2", "shared", Some((true, "instruction")));
        let after = choice(&[gate(false), a, b], 4).unwrap().unwrap();
        assert_eq!(before.verify(target, &edit, &receipt, &after), Ok(4));
        let mut wrong = after.clone();
        wrong.members[0].source = Some(SettingSource::File);
        assert!(before.verify(target, &edit, &receipt, &wrong).is_err());
        receipt.config_version = Some(9);
        assert!(before.verify(target, &edit, &receipt, &after).is_err());
        receipt.config_version = Some(4);
        receipt.settings.truncate(1);
        assert!(before.verify(target, &edit, &receipt, &after).is_err());
    }
}
