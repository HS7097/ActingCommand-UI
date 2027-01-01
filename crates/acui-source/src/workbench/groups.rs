// SPDX-License-Identifier: GPL-3.0-only
//! Which instances share one device (#524 509d): the left rail shows a device that serves several
//! applications as one device with its applications under it.
//!
//! An `instances[]` entry's `device_group` names the device the instances giving one value share
//! (Workflow #437 MAPP-1, Runtime 0.12.56). The Runtime reads it once at assembly and does not
//! set it online, and its manifest reports it as `instance.<instance id>.device_group`, only for
//! an entry that names it (Runtime `crates/runtime-config/src/device_group.rs` 1-38 at
//! 9a35798f), so it is in the same `config.parameters` rows of the `RuntimeFactSnapshot` the
//! slow lane reads already ([`super::ReadLane::read_config`]). A value one entry names alone is a
//! group of one, which behaves as an entry without it, and shows as one. Which groups there are
//! is the configuration's, never this console's: no group is named here.

use std::collections::BTreeMap;

use actingcommand_contract::{
    FactScalar, FactValue, RuntimeFactRecord, RuntimeFactScope, CONFIG_PARAMETERS_FACT_PREFIX,
};
use actingcommand_runtime_config::performance::presets;
use actingcommand_runtime_config::{find_row, KeyName, DEVICE_GROUP};

use super::ROW_KEY;

/// The device group each instance's entry names, by instance id: every row of
/// `instance.<instance id>.device_group` whose value is text. A row that is not is left out, so
/// its instance shows on its own.
pub(super) fn read(records: &[RuntimeFactRecord]) -> BTreeMap<String, String> {
    let rows = records
        .iter()
        .filter(|record| {
            record.scope == RuntimeFactScope::Runtime
                && record.key.starts_with(CONFIG_PARAMETERS_FACT_PREFIX)
        })
        .filter_map(|record| match &record.value {
            FactValue::RecordList(rows) => Some(rows),
            _ => None,
        })
        .flatten();
    let mut named = BTreeMap::new();
    for row in rows {
        let Some(FactScalar::String(key)) = row.get(ROW_KEY) else {
            continue;
        };
        let Some((key_row, Some(instance))) = find_row(key) else {
            continue;
        };
        if key_row.name != KeyName::PerInstance(DEVICE_GROUP) {
            continue;
        }
        if let Some(FactScalar::String(group)) =
            presets::parameter_of_row(row).map(|parameter| parameter.value)
        {
            named.insert(instance.to_owned(), group);
        }
    }
    named
}

/// Whether the instance of `instance_id` is a member of a device group of several, by the group
/// each instance names ([`read`]): another instance names the same one.
pub fn of_several(named: &BTreeMap<String, String>, instance_id: &str) -> bool {
    named
        .get(instance_id)
        .is_some_and(|group| named.values().filter(|other| *other == group).count() >= 2)
}

/// A picture may fall back to another card. An open device page or a rules edit must
/// keep its original (id, alias) and, for a shared device, every member of the group.
pub fn keeps_focus<'a>(
    alias: &str,
    page: Option<&str>,
    old: impl Iterator<Item = (&'a str, &'a str)> + Clone,
    next: impl Iterator<Item = (&'a str, &'a str)> + Clone,
    before: Option<&BTreeMap<String, String>>,
    after: Option<&BTreeMap<String, String>>,
) -> bool {
    let Some(focus) = old.clone().find(|(_, name)| *name == alias) else {
        return false;
    };
    let listed = |member| next.clone().any(|row| row == member);
    if !listed(focus) {
        return false;
    }
    let Some(before) = before else {
        // An application's rules may still be waiting for their first snapshot.
        return page.is_none();
    };
    let Some(after) = after else {
        return false;
    };
    let group = before.get(focus.0);
    if group != after.get(focus.0) {
        return false;
    }
    let Some(name) = group else {
        return page.is_none();
    };
    if page.is_some_and(|page| page != name.as_str()) {
        return false;
    }
    let mut count = 0;
    for (id, group) in before {
        if group == name {
            count += 1;
            let member = old.clone().find(|(key, _)| *key == id.as_str());
            if after.get(id) != Some(name) || !member.is_some_and(listed) {
                return false;
            }
        }
    }
    (page.is_none() || count >= 2) && count == after.values().filter(|group| *group == name).count()
}

/// One place on the left rail: an instance on its own, or a device that serves several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place<T> {
    Alone(T),
    /// A device group of several: its name, as the configuration gives it, and its members.
    Device { name: String, members: Vec<T> },
}

/// The rail's places of `items`, each with the device group its instance names, if any, in their
/// order: a group two or more of them name is one device, at the place of its first member, with
/// its members in their order under it; every other item is on its own.
pub fn places<T: Clone>(items: &[(T, Option<String>)]) -> Vec<Place<T>> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, group) in items {
        if let Some(group) = group {
            *counts.entry(group.as_str()).or_default() += 1;
        }
    }
    let mut places = Vec::new();
    let mut placed: Vec<&str> = Vec::new();
    for (item, group) in items {
        match group.as_deref() {
            Some(group) if counts.get(group).copied().unwrap_or(0) >= 2 => {
                if placed.contains(&group) {
                    continue;
                }
                placed.push(group);
                let members = items
                    .iter()
                    .filter(|(_, other)| other.as_deref() == Some(group))
                    .map(|(member, _)| member.clone())
                    .collect();
                places.push(Place::Device { name: group.to_owned(), members });
            }
            _ => places.push(Place::Alone(item.clone())),
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(alias: &'static str, group: Option<&str>) -> (&'static str, Option<String>) {
        (alias, group.map(str::to_owned))
    }

    #[test]
    fn a_group_of_several_is_one_device_at_its_first_member() {
        let items = [
            item("alpha", None),
            item("bravo", Some("phone")),
            item("charlie", None),
            item("delta", Some("phone")),
            item("echo", Some("phone")),
        ];
        assert_eq!(
            places(&items),
            vec![
                Place::Alone("alpha"),
                Place::Device { name: "phone".to_owned(), members: vec!["bravo", "delta", "echo"] },
                Place::Alone("charlie"),
            ]
        );
    }

    #[test]
    fn a_group_of_one_shows_on_its_own() {
        let items = [item("alpha", Some("solo")), item("bravo", None)];
        assert_eq!(places(&items), vec![Place::Alone("alpha"), Place::Alone("bravo")]);
    }

    #[test]
    fn a_member_of_several_shares_its_device_with_another() {
        let named: BTreeMap<String, String> = [("i1", "phone"), ("i2", "phone"), ("i3", "solo")]
            .into_iter()
            .map(|(instance, group)| (instance.to_owned(), group.to_owned()))
            .collect();
        for (instance, several) in [("i1", true), ("i2", true), ("i3", false), ("i4", false)] {
            assert_eq!(of_several(&named, instance), several, "{instance}");
        }
        let [a, b, c] = [("i1", "first"), ("i2", "second"), ("i3", "third")];
        let keeps = |next: &[(&str, &str)], groups: &BTreeMap<String, String>| {
            keeps_focus(
                "first", Some("phone"), [a, b, c].into_iter(), next.iter().copied(),
                Some(&named), Some(groups),
            )
        };
        assert!(keeps(&[c, b, a], &named));
        assert!(!keeps(&[c], &named)); // the picture fell back to the only remaining app
        assert!(!keeps(&[a, c], &named));
        assert!(!keeps(&[a, ("i2", "renamed"), c], &named));
        assert!(!keeps(&[("i4", "first"), b, c], &named));
        let mut moved = named.clone();
        moved.insert("i3".into(), "phone".into());
        assert!(!keeps(&[a, b, c], &moved));
        moved.remove("i2");
        assert!(!keeps(&[a, b, c], &moved));
    }

    #[test]
    fn two_devices_keep_apart() {
        let items = [
            item("alpha", Some("one")),
            item("bravo", Some("two")),
            item("charlie", Some("one")),
            item("delta", Some("two")),
        ];
        assert_eq!(
            places(&items),
            vec![
                Place::Device { name: "one".to_owned(), members: vec!["alpha", "charlie"] },
                Place::Device { name: "two".to_owned(), members: vec!["bravo", "delta"] },
            ]
        );
    }
}
