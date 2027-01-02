// SPDX-License-Identifier: GPL-3.0-only
//! #518. Read the complete comparison of one listing. Only aliases from the console's
//! own status and positions in its USB list leave this module. Device fingerprints are
//! compared in the borrowed reply, never copied into a view, a diagnostic or a cache.
//! Runtime 3376f110 contracts/device-binding.md:507-535, crates/lab-ops/src/devices.rs:1846-1960.

use std::collections::{BTreeMap, BTreeSet};

use actingcommand_contract::{device_key_valid, validate_instance_alias};
use serde_json::Value;

use super::{Phone, Said, System, Target};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub same: bool,
    pub file_present: bool,
    pub instances: BTreeMap<String, Pair>,
    pub usb: Vec<Usb>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    /// Two different phones can both be absent from the USB list.
    pub same: bool,
    pub effective: Binding,
    pub file: Binding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Unbound,
    NotListed,
    /// Zero-based in the filtered USB list, not the full discovery report.
    Listed(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usb {
    pub same: bool,
    pub effective_aliases: Vec<String>,
}

pub(super) fn incomplete() -> Said {
    Said::new(
        "绑定核对结果不完整或互相矛盾，无法判断是否一致。请重新查找手机。",
        "The binding comparison is incomplete or inconsistent. List phones again to verify it.",
    )
}

fn registration() -> Said {
    Said::new(
        "应用或设备组与读取的配置不符，请重新读取状态。",
        "Applications or groups differ from the configuration read. Refresh the status.",
    )
}

pub(super) fn name(system: System) -> &'static str {
    match system {
        System::Android => "android",
        System::Ios => "ios",
    }
}

fn state(same: bool) -> &'static str {
    if same {
        "matched"
    } else {
        "different"
    }
}

fn binding(row: &Value, key: &str, presence: &str, usb: &[Value]) -> Result<Binding, Said> {
    let (value, word) = match row.get(key) {
        Some(Value::Null) => (Binding::Unbound, "unbound"),
        Some(Value::String(value)) if device_key_valid(value) => {
            let located = usb.iter().position(|phone| {
                phone["system"] == row["system"] && phone["device_key"] == value.as_str()
            });
            match located {
                Some(i) => (Binding::Listed(i), "listed"),
                None => (Binding::NotListed, "not_listed"),
            }
        }
        _ => return Err(incomplete()),
    };
    if row[presence] != word {
        return Err(incomplete());
    }
    Ok(value)
}

/// A multi-member group has one effective phone. A missing file can leave the entire
/// group unbound on the file side, but a partial or cross-group association is invalid.
fn check_group(row: &Value, earlier: &[Value]) -> Result<(), Said> {
    for other in earlier {
        let together =
            !row["device_group"].is_null() && row["device_group"] == other["device_group"];
        if together {
            if row["system"] != other["system"]
                || row["effective_device_key"].is_null()
                || row["effective_device_key"] != other["effective_device_key"]
                || row["file_device_key"] != other["file_device_key"]
            {
                return Err(registration());
            }
        } else if row["system"] == other["system"] {
            for key in ["effective_device_key", "file_device_key"] {
                if !row[key].is_null() && row[key] == other[key] {
                    return Err(registration());
                }
            }
        }
    }
    Ok(())
}

fn pairs(
    rows: &[Value],
    targets: &[Target],
    epoch: &str,
    file_present: bool,
    usb: &[Value],
) -> Result<BTreeMap<String, Pair>, Said> {
    let mut pairs = BTreeMap::new();
    let mut ids = BTreeSet::new();
    if rows.len() != targets.len() {
        return Err(registration());
    }
    for (i, (row, target)) in rows.iter().zip(targets).enumerate() {
        let members = targets
            .iter()
            .filter(|other| {
                other.alias == target.alias
                    || (target.group.is_some() && other.group == target.group)
            })
            .map(|member| &member.alias);
        let group_matches = match (row.get("device_group"), target.group.as_deref()) {
            (Some(Value::Null), None) => true,
            (Some(Value::String(group)), Some(expected)) => {
                group.len() <= 64
                    && validate_instance_alias(group).is_ok()
                    && group.as_str() == expected
            }
            _ => false,
        };
        if target.epoch != epoch
            || target.alias.is_empty()
            || target.instance_id.is_empty()
            || !ids.insert(&target.instance_id)
            || (i > 0 && targets[i - 1].alias >= target.alias)
            || row["instance_alias"] != target.alias.as_str()
            || row["instance_id"] != target.instance_id.as_str()
            || row["system"] != name(target.system)
            || !group_matches
            || !members.eq(&target.members)
        {
            return Err(registration());
        }
        let effective = binding(row, "effective_device_key", "effective_usb", usb)?;
        let file = binding(row, "file_device_key", "file_usb", usb)?;
        let same = row["effective_device_key"] == row["file_device_key"];
        if (!file_present && file != Binding::Unbound) || row["state"] != state(same) {
            return Err(incomplete());
        }
        check_group(row, &rows[..i])?;
        pairs.insert(
            target.alias.clone(),
            Pair {
                same,
                effective,
                file,
            },
        );
    }
    Ok(pairs)
}

fn aliases_match(value: &Value, expected: &[&str]) -> bool {
    value.as_array().is_some_and(|rows| {
        rows.len() == expected.len()
            && rows
                .iter()
                .zip(expected)
                .all(|(row, name)| row.as_str() == Some(*name))
    })
}

/// The original list's aliases are in file order. The two USB projections are in
/// strict alias order and must each be exactly the inverse of the instance rows.
fn usb_rows(
    devices: &[Value],
    rows: &[Value],
    phones: &[Phone],
    pairs: &BTreeMap<String, Pair>,
) -> Result<Vec<Usb>, Said> {
    if rows.len() != phones.len() {
        return Err(incomplete());
    }
    let mut checked = Vec::new();
    for device in devices {
        let system = match device.get("system") {
            None => System::Android,
            Some(value) if value == "ios" => System::Ios,
            _ => return Err(incomplete()),
        };
        match (system, device["transport"].as_str()) {
            (_, Some("usb")) => {}
            (System::Android, Some("tcp")) | (System::Ios, Some("network" | "unknown")) => continue,
            _ => return Err(incomplete()),
        }
        let i = checked.len();
        let row = rows.get(i).ok_or_else(incomplete)?;
        let phone = &phones[i];
        let link = match system {
            System::Ios => "listed",
            System::Android => match device["state"].as_str() {
                Some(word @ ("device" | "offline" | "no" | "unauthorized")) => word,
                Some(word) if !word.is_empty() => "other",
                _ => return Err(incomplete()),
            },
        };
        if phone.system != system
            || phone.state != link
            || row["system"] != name(system)
            || !row["device_key"].as_str().is_some_and(device_key_valid)
            || row["device_key"] != device["device_key"]
            || rows[..i].iter().any(|other| {
                row["system"] == other["system"] && row["device_key"] == other["device_key"]
            })
        {
            return Err(incomplete());
        }
        let mut effective = Vec::new();
        let mut file = Vec::new();
        for (alias, pair) in pairs {
            if pair.effective == Binding::Listed(i) {
                effective.push(alias.as_str());
            }
            if pair.file == Binding::Listed(i) {
                file.push(alias.as_str());
            }
        }
        let same = effective == file;
        let mut shown: Vec<_> = phone.bound_aliases.iter().map(String::as_str).collect();
        let listed = match device.get("bound_aliases") {
            Some(value) => aliases_match(value, &shown),
            None => shown.is_empty(),
        };
        shown.sort_unstable();
        if !listed
            || device.get("bound_alias").is_some()
            || shown != file
            || !aliases_match(&row["effective_aliases"], &effective)
            || !aliases_match(&row["file_aliases"], &file)
            || row["state"] != state(same)
        {
            return Err(incomplete());
        }
        checked.push(Usb {
            same,
            effective_aliases: effective.into_iter().map(str::to_owned).collect(),
        });
    }
    if checked.len() != rows.len() {
        return Err(incomplete());
    }
    Ok(checked)
}

pub(super) fn parse(
    line: &Value,
    epoch: &str,
    targets: &[Target],
    phones: &[Phone],
) -> Result<Comparison, Said> {
    if line["outcome"]["code"] != "device_list_reported"
        || line["outcome"]["category"] != "success"
        || line.get("bindings_unread").is_some()
        || line.get("device_keys_unmade").is_some()
        || line.get("ios_devices_unlisted").is_some()
        || line.get("command").is_some()
        || line.get("truncated").is_some_and(|flag| flag.as_bool() != Some(false))
        || line["runtime_bindings"].get("truncated").is_some_and(|flag| flag.as_bool() != Some(false))
    {
        return Err(incomplete());
    }
    let report = &line["runtime_bindings"];
    if report["state"] == "unavailable" {
        // Explain the failure without copying device data into a message.
        return Err(match report["why"].as_str() {
            Some("runtime_selection_changed" | "binding_inputs_changed" | "runtime_files_changed") => Said::new(
                "读取过程中配置、绑定或运行程序发生了变化，本次无法核对。",
                "The configuration, bindings or running build changed during the read. Comparison unavailable.",
            ),
            Some("runtime_process_mismatch" | "runtime_listener_mismatch" | "runtime_image_mismatch"
                | "runtime_process_unavailable" | "runtime_listener_unavailable") => Said::new(
                "无法确认当前连接属于这次安装，本次只显示文件关联。",
                "The running process could not be tied to this installation. Only file associations are shown.",
            ),
            Some("instance_registry_mismatch" | "handset_registry_mismatch" | "binding_group_mismatch") => registration(),
            // A ticket asked of a group that cannot move whole, or of a Runtime without its revision
            // (Runtime 70ec0553 contracts/device-binding.md:791-793, 856-859).
            Some("binding_source_invalid") => Said::new(
                "这个设备组现在不能整组换手机：须是具名组，且全部成员已绑定到同一台手机。本次不显示核对结果。",
                "This device group cannot move as a whole now: it must be a named group with every member bound to one phone. No comparison is shown.",
            ),
            Some("runtime_operation_unsupported") => Said::new(
                "运行中的 Runtime 不支持所请求的核对票。本次不显示核对结果。",
                "The running Runtime does not support the review ticket asked. No comparison is shown.",
            ),
            None | Some("") => incomplete(),
            Some(_) => Said::new(
                "本次没有取得可核实的运行中绑定，不能从文件推断在线状态。",
                "Live bindings could not be verified. File associations do not establish live status.",
            ),
        });
    }
    if epoch.is_empty() || report["owner_epoch"] != epoch {
        return Err(Said::new(
            "无法确认核对结果属于当前 Runtime，请重新读取状态。",
            "The comparison cannot be tied to this Runtime session. Refresh the status.",
        ));
    }
    let file_present = match report["file_state"].as_str() {
        Some("present") => true,
        Some("absent") => false,
        _ => return Err(incomplete()),
    };
    let devices = line["devices"].as_array().ok_or_else(incomplete)?;
    let rows = report["instances"].as_array().ok_or_else(incomplete)?;
    let usb = report["usb"].as_array().ok_or_else(incomplete)?;
    let instances = pairs(rows, targets, epoch, file_present, usb)?;
    let same = instances.values().all(|pair| pair.same);
    if report["state"] != state(same) || report.get("why").is_some() {
        return Err(incomplete());
    }
    let usb = usb_rows(devices, usb, phones, &instances)?;
    Ok(Comparison {
        same,
        file_present,
        instances,
        usb,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn target(alias: &str, system: System) -> Target {
        Target {
            alias: alias.to_owned(),
            instance_id: format!("id-{alias}"),
            epoch: "current".to_owned(),
            system,
            group: None,
            members: vec![alias.to_owned()],
            health: Said::new("", ""),
            backend: Said::new("", ""),
        }
    }

    #[test]
    fn an_unavailable_answer_cannot_leak_identifiers_or_leave_a_partial_match() {
        let mut line = json!({
            "outcome":{"category":"success","code":"device_list_reported"}, "devices":[],
            "runtime_bindings":{"state":"unavailable","why":"private-example","instances":[],"usb":[]}
        });
        let problem = parse(&line, "current", &[], &[]).unwrap_err();
        assert!(!problem.to_string().contains("private-example"));
        line["runtime_bindings"]["state"] = json!("matched");
        assert!(parse(&line, "current", &[], &[]).is_err());
    }

    #[test]
    fn even_unused_usb_rows_must_be_complete_unique_and_in_discovery_order() {
        let mut line = json!({
            "outcome":{"category":"success","code":"device_list_reported"},
            "devices":[],
            "runtime_bindings":{
                "owner_epoch":"current","file_state":"absent","state":"matched","instances":[],"usb":[]
            }
        });
        let empty = parse(&line, "current", &[], &[]).unwrap();
        assert!(empty.same && !empty.file_present && empty.instances.is_empty());
        let mut truncated = line.clone();
        truncated["runtime_bindings"]["truncated"] = json!(true);
        assert!(parse(&truncated, "current", &[], &[]).is_err());
        truncated["runtime_bindings"]["truncated"] = Value::Null;
        assert!(parse(&truncated, "current", &[], &[]).is_err());
        let phone = Phone {
            system: System::Ios,
            model: None,
            state: "listed".into(),
            bound_aliases: Vec::new(),
        };
        let phones = [phone.clone(), phone];
        for n in 1..=2 {
            let key = format!("sha256:{n:064x}");
            line["devices"].as_array_mut().unwrap().push(json!({
                "transport":"usb","system":"ios","device_key":key
            }));
            line["runtime_bindings"]["usb"].as_array_mut().unwrap().push(json!({
                "system":"ios","device_key":key,"state":"matched","file_aliases":[],"effective_aliases":[]
            }));
        }
        let check = |line: &Value| parse(line, "current", &[], &phones);
        assert!(check(&line).is_ok());
        line["runtime_bindings"]["usb"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
        assert!(check(&line).is_err());
        line["runtime_bindings"]["usb"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
        line["runtime_bindings"]["usb"][1]["effective_aliases"] = Value::Null;
        assert!(check(&line).is_err());
        line["runtime_bindings"]["usb"][1] = line["runtime_bindings"]["usb"][0].clone();
        line["devices"][1] = line["devices"][0].clone();
        assert!(check(&line).is_err());
    }

    #[test]
    fn two_off_usb_phones_can_differ_and_a_missing_member_is_not_an_unbound_phone() {
        let app = target("a", System::Ios);
        let mut line = json!({
            "outcome": {"category":"success", "code":"device_list_reported"},
            "devices": [],
            "runtime_bindings": {
                "state":"different", "owner_epoch":"current", "file_state":"present", "usb":[],
                "instances":[{
                    "instance_id":"id-a", "instance_alias":"a", "system":"ios", "device_group":null,
                    "state":"different", "effective_usb":"not_listed", "file_usb":"not_listed",
                    "effective_device_key":format!("sha256:{:064x}",1),
                    "file_device_key":format!("sha256:{:064x}",2)
                }]
            }
        });
        let check = |line: &Value| parse(line, "current", std::slice::from_ref(&app), &[]);
        let read = check(&line).unwrap();
        assert!(!read.same);
        assert_eq!(
            read.instances["a"],
            Pair {
                same: false,
                effective: Binding::NotListed,
                file: Binding::NotListed,
            }
        );
        let report = &mut line["runtime_bindings"];
        report["file_state"] = json!("absent");
        assert!(check(&line).is_err());
        let row = &mut line["runtime_bindings"]["instances"][0];
        row["file_device_key"] = Value::Null;
        row["file_usb"] = json!("unbound");
        let absent = check(&line).unwrap();
        assert!(!absent.file_present && !absent.same);
        assert_eq!(absent.instances["a"].effective, Binding::NotListed);
        assert_eq!(absent.instances["a"].file, Binding::Unbound);
        let row = &mut line["runtime_bindings"]["instances"][0];
        row["effective_device_key"] = Value::Null;
        row["effective_usb"] = json!("unbound");
        row["state"] = json!("matched");
        // The global verdict is still "different".
        assert!(check(&line).is_err());
        line["runtime_bindings"]["state"] = json!("matched");
        assert!(check(&line).unwrap().same);
        assert!(line["runtime_bindings"]["instances"][0]
            .as_object_mut()
            .unwrap()
            .remove("file_device_key")
            .is_some());
        assert!(check(&line).is_err());
    }

    #[test]
    fn group_and_usb_projections_are_cross_checked_even_for_an_offline_row() {
        let mut apps = [target("a", System::Android), target("b", System::Android)];
        for app in &mut apps {
            app.group = Some("shared".to_owned());
            app.members = vec!["a".into(), "b".into()];
        }
        let phone = Phone {
            system: System::Android,
            state: "offline".into(),
            model: None,
            bound_aliases: vec!["b".into(), "a".into()],
        };
        let registered = apps
            .iter()
            .map(|app| {
                json!({
                    "instance_id":app.instance_id, "instance_alias":app.alias, "system":"android",
                    "device_group":"shared", "effective_device_key":format!("sha256:{:064x}",7),
                    "file_device_key":format!("sha256:{:064x}",8), "effective_usb":"not_listed",
                    "file_usb":"listed", "state":"different"
                })
            })
            .collect::<Vec<_>>();
        let mut line = json!({
            "outcome":{"category":"success", "code":"device_list_reported"},
            "devices":[
                {"transport":"tcp","state":"device"},
                {"transport":"usb","state":"offline","bound_aliases":["b","a"],"device_key":format!("sha256:{:064x}",8)}
            ],
            "runtime_bindings":{
                "owner_epoch":"current", "file_state":"present", "state":"different", "instances":registered,
                "usb":[{"system":"android","device_key":format!("sha256:{:064x}",8),"state":"different",
                        "file_aliases":["a","b"],"effective_aliases":[]}]
            }
        });
        let check = |line: &Value| parse(line, "current", &apps, std::slice::from_ref(&phone));
        let read = check(&line).unwrap();
        assert_eq!(read.instances["b"].file, Binding::Listed(0));
        assert!(read.usb[0].effective_aliases.is_empty());
        assert!(parse(&line, "old", &apps, std::slice::from_ref(&phone)).is_err());
        let mut matching = line.clone();
        let report = &mut matching["runtime_bindings"];
        for app in report["instances"].as_array_mut().unwrap() {
            app["effective_device_key"] = app["file_device_key"].clone();
            app["effective_usb"] = json!("listed");
            app["state"] = json!("matched");
        }
        report["state"] = json!("matched");
        report["usb"][0]["state"] = json!("matched");
        report["usb"][0]["effective_aliases"] = json!(["a", "b"]);
        let read = check(&matching).unwrap();
        assert!(read.same && read.usb[0].same);
        assert_eq!(read.instances["a"].effective, Binding::Listed(0));
        assert_eq!(read.usb[0].effective_aliases, ["a", "b"]);
        assert!(!format!("{read:?}").contains("sha256:"));
        line["runtime_bindings"]["instances"][0]["effective_device_key"] =
            json!(format!("sha256:{:064x}", 9));
        assert!(check(&line).is_err()); // split group, both phones off USB
        line["runtime_bindings"]["instances"][0]["effective_device_key"] =
            json!(format!("sha256:{:064x}", 7));
        line["runtime_bindings"]["usb"][0]["file_aliases"] = json!(["b", "a"]);
        assert!(check(&line).is_err()); // only the ordinary listing may be in file order
        line["runtime_bindings"]["usb"][0]["file_aliases"] = json!(["a", "b"]);
        line["runtime_bindings"]["usb"][0]["effective_aliases"] = json!(["a"]);
        assert!(check(&line).is_err());
        line["runtime_bindings"]["usb"][0]["effective_aliases"] = json!([]);
        line["runtime_bindings"]["instances"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
        assert!(check(&line).is_err());
    }
}
