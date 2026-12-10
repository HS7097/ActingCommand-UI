// SPDX-License-Identifier: GPL-3.0-only
//! The settings page's table of the instances' own settings (#524 509m, Workflow #509 3.5): one
//! row for each instance the newest `Status` lists, in its order, a device that serves several
//! applications as one device with its applications under it, as the left rail places them
//! ([`super::groups::places`]). Which instances there are is the Runtime's answer, never this
//! console's: no instance is named here.
//!
//! A row holds an instance's three settings the table has a column for (its quiet times, whether
//! the Runtime starts and watches its emulator, and what it does when idle), each the row the
//! Runtime reported, if it did. Every other row stays a row of its group, an instance's own
//! setting of an instance the `Status` does not list too.
//!
//! What the device is doing is the device's, not each application's: a device's line says the
//! newest reading of whether its emulator runs among its members' ([`newest_reading`]).

use super::groups::{places, Place};
use super::{SettingName, SettingRow};

/// One instance's row of the table: its id, and each of its three settings the Runtime reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceSettings {
    pub instance_id: String,
    pub quiet: Option<SettingRow>,
    pub start_emulator: Option<SettingRow>,
    pub idle: Option<SettingRow>,
}

/// The table of `rows` for `instances`, each an instance id with the device group its entry
/// names, in the newest `Status`'s order; and every row the table does not take, in its order.
/// An instance with none of the three still has its row.
pub fn table(
    rows: Vec<SettingRow>,
    instances: &[(String, Option<String>)],
) -> (Vec<Place<InstanceSettings>>, Vec<SettingRow>) {
    let mut settings: Vec<InstanceSettings> = instances
        .iter()
        .map(|(id, _)| InstanceSettings {
            instance_id: id.clone(),
            quiet: None,
            start_emulator: None,
            idle: None,
        })
        .collect();
    let mut rest = Vec::new();
    for row in rows {
        let at = row
            .instance
            .as_deref()
            .and_then(|id| settings.iter().position(|item| item.instance_id == id));
        let slot = at.and_then(|at| {
            let item = &mut settings[at];
            match row.name {
                SettingName::QuietTimes => Some(&mut item.quiet),
                SettingName::StartEmulator => Some(&mut item.start_emulator),
                SettingName::IdleAction => Some(&mut item.idle),
                _ => None,
            }
        });
        match slot {
            // The first the Runtime reported, as a row of the page would be.
            Some(slot) if slot.is_none() => *slot = Some(row),
            _ => rest.push(row),
        }
    }
    let placed: Vec<(InstanceSettings, Option<String>)> = settings
        .into_iter()
        .zip(instances)
        .map(|(item, (_, group))| (item, group.clone()))
        .collect();
    (places(&placed), rest)
}

/// What a `Status` last read of whether an instance's emulator runs, with when, in unix ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Running(u64),
    NotRunning(u64),
    /// It holds no reading.
    None,
}

impl Reading {
    /// An instance's, from its `Status` row's two times, of which it holds at most one.
    pub fn of(running: Option<u64>, not_running: Option<u64>) -> Self {
        match (running, not_running) {
            (Some(on), Some(off)) if off > on => Self::NotRunning(off),
            (Some(on), _) => Self::Running(on),
            (None, Some(off)) => Self::NotRunning(off),
            (None, None) => Self::None,
        }
    }

    fn at(self) -> Option<u64> {
        match self {
            Self::Running(at) | Self::NotRunning(at) => Some(at),
            Self::None => None,
        }
    }
}

/// A device's reading: the newest of its members', the first of them when two are as new; none
/// when none holds one.
pub fn newest_reading(members: impl IntoIterator<Item = Reading>) -> Reading {
    members.into_iter().fold(Reading::None, |newest, reading| match (newest.at(), reading.at()) {
        (_, None) => newest,
        (None, Some(_)) => reading,
        (Some(was), Some(now)) if now > was => reading,
        (Some(_), Some(_)) => newest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::{SettingSource, SettingTier, ShownValue};

    fn row(name: SettingName, instance: Option<&str>, value: ShownValue) -> SettingRow {
        SettingRow {
            name,
            tier: SettingTier::Daily,
            instance: instance.map(str::to_owned),
            value,
            source: SettingSource::File,
            settable: true,
        }
    }

    fn instance(id: &str, group: Option<&str>) -> (String, Option<String>) {
        (id.to_owned(), group.map(str::to_owned))
    }

    fn ids(place: &Place<InstanceSettings>) -> Vec<&str> {
        match place {
            Place::Alone(item) => vec![item.instance_id.as_str()],
            Place::Device { members, .. } => {
                members.iter().map(|item| item.instance_id.as_str()).collect()
            }
        }
    }

    #[test]
    fn each_instance_has_its_row_in_the_status_order_and_a_device_holds_its_members() {
        let instances = [
            instance("i3", None),
            instance("i1", Some("phone")),
            instance("i2", None),
            instance("i4", Some("phone")),
        ];
        let (table, rest) = table(Vec::new(), &instances);
        assert!(rest.is_empty());
        let placed: Vec<Vec<&str>> = table.iter().map(ids).collect();
        assert_eq!(placed, vec![vec!["i3"], vec!["i1", "i4"], vec!["i2"]]);
        assert!(matches!(&table[1], Place::Device { name, .. } if name == "phone"));
        // A row with no setting reported is still there, with none of them.
        let Place::Alone(first) = &table[0] else { panic!("i3 is alone") };
        assert_eq!((&first.quiet, &first.start_emulator, &first.idle), (&None, &None, &None));
    }

    #[test]
    fn the_three_columns_are_taken_and_every_other_row_stays() {
        let rows = vec![
            row(SettingName::QuietTimesHost, None, ShownValue::Set),
            row(SettingName::QuietTimes, Some("i1"), ShownValue::Set),
            row(SettingName::IdleAction, Some("i1"), ShownValue::Word("auto".to_owned())),
            row(SettingName::StartEmulator, Some("i2"), ShownValue::Flag(true)),
            row(SettingName::Unnamed("x".to_owned()), Some("i1"), ShownValue::Number(3)),
            // Of an instance the Status does not list: a row of its group as before.
            row(SettingName::IdleAction, Some("gone"), ShownValue::Unset),
            row(SettingName::MumuRoot, None, ShownValue::Unset),
        ];
        let instances = [instance("i1", None), instance("i2", None)];
        let (table, rest) = table(rows, &instances);
        let Place::Alone(i1) = &table[0] else { panic!("i1 is alone") };
        assert_eq!(i1.quiet.as_ref().map(|row| &row.value), Some(&ShownValue::Set));
        assert_eq!(
            i1.idle.as_ref().map(|row| &row.value),
            Some(&ShownValue::Word("auto".to_owned()))
        );
        assert_eq!(i1.start_emulator, None);
        let Place::Alone(i2) = &table[1] else { panic!("i2 is alone") };
        assert_eq!(
            i2.start_emulator.as_ref().map(|row| &row.value),
            Some(&ShownValue::Flag(true))
        );
        let left: Vec<&SettingName> = rest.iter().map(|row| &row.name).collect();
        assert_eq!(
            left,
            vec![
                &SettingName::QuietTimesHost,
                &SettingName::Unnamed("x".to_owned()),
                &SettingName::IdleAction,
                &SettingName::MumuRoot,
            ]
        );
    }

    #[test]
    fn a_second_row_of_one_cell_stays_a_row() {
        let rows = vec![
            row(SettingName::IdleAction, Some("i1"), ShownValue::Word("auto".to_owned())),
            row(SettingName::IdleAction, Some("i1"), ShownValue::Word("none".to_owned())),
        ];
        let (table, rest) = table(rows, &[instance("i1", None)]);
        let Place::Alone(i1) = &table[0] else { panic!("i1 is alone") };
        assert_eq!(
            i1.idle.as_ref().map(|row| &row.value),
            Some(&ShownValue::Word("auto".to_owned()))
        );
        assert_eq!(rest.len(), 1);
    }

    #[test]
    fn a_reading_is_the_time_the_status_holds() {
        assert_eq!(Reading::of(Some(5), None), Reading::Running(5));
        assert_eq!(Reading::of(None, Some(7)), Reading::NotRunning(7));
        assert_eq!(Reading::of(None, None), Reading::None);
        // Never both; were they, the newer.
        assert_eq!(Reading::of(Some(5), Some(7)), Reading::NotRunning(7));
        assert_eq!(Reading::of(Some(9), Some(7)), Reading::Running(9));
    }

    #[test]
    fn a_device_says_its_newest_reading() {
        let readings = [Reading::NotRunning(3), Reading::None, Reading::Running(8)];
        assert_eq!(newest_reading(readings), Reading::Running(8));
        assert_eq!(newest_reading([Reading::None, Reading::None]), Reading::None);
        assert_eq!(
            newest_reading([Reading::Running(4), Reading::NotRunning(4)]),
            Reading::Running(4)
        );
        assert_eq!(newest_reading(Vec::new()), Reading::None);
    }
}
