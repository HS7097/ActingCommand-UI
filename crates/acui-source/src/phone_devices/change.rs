// SPDX-License-Identifier: GPL-3.0-only
//! #518: the Lab's non-restarting instance device command only. Runtime 874bed01c61
//! contracts/install-cli.md:1770-1829. A group (even a group of one) on either side
//! is refused before assembly (apps/actingd/src/instance_change.rs:597). Existing
//! groups stay read-only.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use acui_host::backends::DEFAULT_BACKEND;
use acui_host::child::{OnHeld, OnTimeout, Spec};
use acui_host::lab::{self, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_host::mumu::MumuInstance;
use acui_host::occupancy;
use acui_host::winpath::same_path;
use acui_host::Said;
use serde_json::Value;

use super::{
    bad_config, busy, guard, read_listing, reason, result_line, stale, Listing, Phone,
    System, FRESH, OPERATION, SALT, TIMEOUT,
};

#[derive(PartialEq, Eq)]
pub(super) struct Registered {
    pub alias: String,
    pub instance_id: String,
    pub epoch: String,
    pub busy: bool,
}

/// Never pass a device key, emulator name or connection to the window.
#[derive(Clone)]
pub struct MoveChoice {
    pub alias: String,
    pub instance_id: String,
    pub epoch: String,
    pub members: Vec<String>,
    pub source: Said,
    pub title: Said,
    pub note: Said,
    route: Route,
}

#[derive(Clone, Copy)]
enum Route {
    ToPhone { row: usize, index: u16 },
    ToEmulator { row: usize, index: u16 },
}

struct Slot {
    instance: MumuInstance,
    owner: Option<String>,
}

/// Only a specific row of this read may be confirmed, once.
pub struct Moves {
    listing: Listing,
    slots: Vec<Slot>,
    choices: Vec<MoveChoice>,
    warnings: Vec<Said>,
}

fn unavailable() -> Said {
    Said::new("此安装不支持免重启换设备", "This installation cannot switch devices without restarting")
}

fn supports_move(command: &Value) -> bool {
    if command["name"] != "instance device" {
        return false;
    }
    let Some(params) = command["params"].as_array() else { return false };
    let names = ["alias", "handset", "device_key", "key_salt_env", "mumu_index", "touch_backend", "capture_backend"];
    names.iter().all(|name| params.iter().any(|p| p["name"] == *name))
        && params.iter().any(|p| {
            p["name"] == "hot_only" && p["form"] == "switch" && p["type"] == "boolean"
                && p["written"] == "--hot-only"
        })
}

/// No device discovery. A declaration of client 46 alone cannot promise a hot-only move:
/// the Lab in that installation has to name the switch (apps/actinglab/src/cli_help.rs).
pub fn can_move(root: &Path, state_root: &Path) -> Result<bool, Said> {
    if crate::runtime_client_revision().map_err(|_| bad_config())? < 46 {
        return Ok(false);
    }
    guard(root, state_root)?;
    let help = lab::lab(
        root, &lab::words(&["help", "instance", "device"]), Duration::from_secs(60), OnTimeout::End,
    ).map_err(|_| Said::new("无法核实免重启换机能力", "Could not verify hot-only support"))?;
    if !help.ok() {
        return Err(unavailable());
    }
    Ok(supports_move(help.member("command").ok_or_else(unavailable)?))
}

fn not_checked() -> Said {
    Said::new("不能确认模拟器身份或其他安装的占用，请重新查找", "Cannot verify emulator identity or use by other installations. Refresh and try again")
}

/// The Lab finds the emulator and its configured application. Check the same index, name
/// and local port against the registrations other installations expose, as on the add panel.
/// Unknown occupancy never means free.
fn slots(list: &Listing) -> Result<Vec<Slot>, Said> {
    let root = &list.root;
    let answer = lab::lab(root, &lab::words(&["emulators"]), TIMEOUT, OnTimeout::End).map_err(|_| not_checked())?;
    let line = answer.line.as_ref().ok_or_else(not_checked)?;
    if !answer.ok() || line["outcome"]["code"] != "install_command_done"
        || line["outcome"]["values"]["operation"] != "install_emulators"
    {
        return Err(not_checked().with(reason(&line["outcome"])));
    }
    let rows = line["report"]["instances"].as_array().ok_or_else(not_checked)?;
    let mut incomplete = false;
    let roots = occupancy::scan(&mut |_| incomplete = true);
    if incomplete || roots.iter().any(|other| other.unknown.is_some() || other.instances.is_none()) {
        return Err(not_checked());
    }
    let (ours, others): (Vec<_>, Vec<_>) = roots.into_iter().partition(|other| {
        other.root.as_ref().is_some_and(|folder| same_path(&folder.to_string_lossy(), &root.to_string_lossy()))
    });
    let [ours] = ours.as_slice() else { return Err(not_checked()) };
    if ours.pid != Some(list.roster.pid) {
        return Err(not_checked());
    }
    let registered = ours.instances.as_ref().ok_or_else(not_checked)?;
    let mut indices = BTreeSet::new();
    let mut owners = BTreeSet::new();
    let mut slots = Vec::new();
    for row in rows {
        let number = |field: &str| row[field].as_u64().and_then(|n| u16::try_from(n).ok()).ok_or_else(not_checked);
        let instance = MumuInstance {
            index: number("instance_index")?,
            name: row["instance_name"].as_str().filter(|name| !name.is_empty()).ok_or_else(not_checked)?.to_owned(),
            running: row["running"].as_bool().ok_or_else(not_checked)?,
            adb_port: if row["adb_port"].is_null() { None } else { Some(number("adb_port")?) },
            android_version: None,
        };
        if !indices.insert(instance.index) {
            return Err(not_checked());
        }
        if occupancy::used_by(&others, &instance).is_some() {
            continue;
        }
        let mut here = registered.iter().filter(|entry| occupancy::binds(entry, &instance));
        let owner = match (here.next(), row.get("bound_alias")) {
            (None, None | Some(Value::Null)) if !instance.running => None,
            (Some(entry), Some(Value::String(alias)))
                if entry.alias == *alias && here.next().is_none()
                    && (entry.index == Some(instance.index) || entry.name.as_ref() == Some(&instance.name))
                    && owners.insert(alias.clone()) => Some(alias.clone()),
            _ => continue,
        };
        slots.push(Slot { instance, owner });
    }
    Ok(slots)
}

fn label(system: System) -> &'static str {
    match system {
        System::Android => "Android",
        System::Ios => "iOS",
    }
}

fn phone_title(phone: &Phone) -> Said {
    let system = label(phone.system);
    let description = phone.model.as_deref().map(|model| format!("{system} · {model}")).unwrap_or_else(|| system.to_owned());
    Said::new(description.clone(), description)
}

fn emulator_title(index: u16) -> Said {
    Said::new(format!("模拟器 {index}"), format!("Emulator {index}"))
}

/// The two systems do not report the same link fields. Never pick one of several identical
/// rows by their ordering, or replace a binding of a member of a different device.
fn phone_free(list: &Listing, index: usize) -> bool {
    let row = &list.rows()[index];
    row.bound_aliases.is_empty() && list.scan.keys[index].is_some()
        && matches!(row.state.as_str(), "device" | "listed")
        && list.rows().iter().filter(|p| p.system == row.system && p.model == row.model
            && p.bound_aliases.is_empty()).count() == 1
}

fn movable(alias: &str) -> bool {
    !alias.starts_with('-') && !alias.trim().is_empty()
}

fn choices(list: &Listing, slots: &[Slot]) -> Vec<MoveChoice> {
    let mut choices = Vec::new();
    for app in &list.roster.emulators {
        let Some(source) = slots.iter().find(|slot| slot.owner.as_ref() == Some(&app.alias)) else { continue };
        if app.busy || !movable(&app.alias) {
            continue;
        }
        let index = source.instance.index;
        for (row, phone) in list.rows().iter().enumerate().filter(|(row, _)| phone_free(list, *row)) {
            let mut note = match phone.system {
                System::Android => Said::new("使用 ADB 触控和截图", "Uses ADB touch and capture"),
                System::Ios => Said::new("使用 iOS 触控和截图", "Uses iOS touch and capture"),
            };
            if source.instance.running {
                note = note.with_said(&Said::new("原模拟器仍会运行，Runtime 不再管理它", "The emulator will stay running outside Runtime control"));
            }
            choices.push(MoveChoice {
                alias: app.alias.clone(), instance_id: app.instance_id.clone(), epoch: app.epoch.clone(),
                members: vec![app.alias.clone()], source: emulator_title(index), title: phone_title(phone),
                note, route: Route::ToPhone { row, index },
            });
        }
    }
    for app in list.targets() {
        if !movable(&app.alias) || app.group.is_some() || list.check(&app.alias, None).is_err() {
            continue;
        }
        let Some(row) = list.current(app) else { continue };
        let phone = &list.rows()[row];
        if !matches!(phone.state.as_str(), "device" | "listed") {
            continue;
        }
        for slot in slots.iter().filter(|slot| slot.owner.is_none()) {
            let index = slot.instance.index;
            choices.push(MoveChoice {
                alias: app.alias.clone(), instance_id: app.instance_id.clone(), epoch: app.epoch.clone(),
                members: vec![app.alias.clone()], source: phone_title(phone), title: emulator_title(index),
                note: Said::new(
                    "解除手机绑定，使用模拟器自带的触控和截图；不会恢复此前的模拟器设置。",
                    "Removes the phone binding and uses native emulator touch and capture. Previous emulator settings are not restored.",
                ),
                route: Route::ToEmulator { row, index },
            });
        }
    }
    choices
}

/// The separate "find phones and emulators" action. This is the only entry that offers
/// a move, and the first point at which the console checks other installations' occupancy.
pub fn moves(root: &Path, state_root: &Path) -> Result<Moves, Said> {
    let _operation = OPERATION.try_lock().map_err(|_| busy())?;
    if !can_move(root, state_root)? {
        return Err(unavailable());
    }
    let listing = read_listing(root, state_root)?;
    let slots = slots(&listing)?;
    let choices = choices(&listing, &slots);
    let mut warnings = listing.warnings().to_vec();
    if listing.targets().iter().any(|app| app.group.is_some()) {
        warnings.push(Said::new(
            "当前版本不支持免重启加入或离开设备组，组内应用未列出。",
            "Joining or leaving a device group requires a restart. Group members are not listed.",
        ));
    }
    if choices.is_empty() {
        warnings.push(Said::new(
            "没有可切换的组合。请确认应用空闲、手机可区分且连接正常，目标模拟器已关闭且没有被占用。",
            "No eligible pair. Check that the application is idle, the phone is identifiable and connected, and the target emulator is off and unassigned.",
        ));
    }
    Ok(Moves { listing, slots, choices, warnings })
}

impl Moves {
    pub fn choices(&self) -> &[MoveChoice] {
        &self.choices
    }

    pub fn warnings(&self) -> &[Said] {
        &self.warnings
    }

    pub fn check(&self, index: usize) -> Result<(), Said> {
        if self.listing.at.elapsed() >= FRESH || index >= self.choices.len() {
            return Err(Said::new("更换选项已过期，请重新查找", "These choices expired. Search again"));
        }
        Ok(())
    }

    /// The exact applications, identities and availability seen for this move are checked
    /// again. A changed phone order or a renamed emulator cancels this confirmation.
    pub fn apply(self, index: usize) -> Result<Said, Said> {
        let _operation = OPERATION.try_lock().map_err(|_| busy())?;
        self.check(index)?;
        let list = &self.listing;
        if !can_move(&list.root, &list.state_root)? {
            return Err(unavailable());
        }
        let choice = &self.choices[index];
        let (row, number) = match choice.route {
            Route::ToPhone { row, index } | Route::ToEmulator { row, index } => (row, index),
        };
        let before = self.slots.iter().find(|s| s.instance.index == number).ok_or_else(stale)?;
        list.recheck(&choice.members)?;
        // An emulator is addressed by index. Recheck its name, state and occupancy
        // after the slower phone scan, not before a second capability query.
        let after = slots(list)?.into_iter().find(|s| s.instance.index == number).ok_or_else(stale)?;
        if after.instance != before.instance || after.owner != before.owner {
            return Err(stale());
        }
        list.before_write()?;
        self.check(index)?;
        let phone = &list.rows()[row];
        let mut spec = Spec::new(&lab::actinglab(&list.root))
            .env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(&list.root)
            .arg("--json").arg("instance").arg("device").arg(&choice.alias).arg("--hot-only");
        match choice.route {
            Route::ToPhone { .. } => {
                let key = list.scan.keys[row].as_deref().ok_or_else(stale)?;
                let system = match phone.system {
                    System::Android => "android",
                    System::Ios => "ios",
                };
                spec = list.salt.pass_in_env(
                    spec.arg("--handset").arg(system).arg("--device-key").secret_arg(key).arg("--key-salt-env").arg(SALT),
                    SALT,
                );
                if phone.system == System::Android {
                    spec = spec.arg("--touch-backend").arg("adb_shell_input").arg("--capture-backend").arg("adb");
                }
            }
            Route::ToEmulator { index, .. } => {
                spec = spec.arg("--mumu-index").arg(index.to_string())
                    .arg("--touch-backend").arg(DEFAULT_BACKEND)
                    .arg("--capture-backend").arg(DEFAULT_BACKEND);
            }
        }
        // The command owns both swaps. Do not terminate it at the timeout, replay it or
        // interpret its suggested recovery commands as permission to send anything else.
        let answer = lab::answer_or_left(&spec, Duration::from_secs(15 * 60), OnTimeout::Leave, OnHeld::Take)
            .map_err(|failed| {
                if failed.left_running {
                    Said::new("更换仍可能在进行，请核对安装操作，不要重复提交", "The move may still be running. Check the installation operation; do not resubmit")
                } else {
                    unconfirmed()
                }
            })?;
        let line = result_line(&answer).ok_or_else(unconfirmed)?;
        let mut outcome = receipt(&line, answer.code, choice, phone.system, &before.instance);
        if answer.held || !answer.stderr.trim().is_empty() {
            let note = Said::new("Lab 另有诊断信息或输出管道仍被占用", "Lab diagnostics or a pipe held open");
            outcome = outcome.map(|m| m.with_said(&note)).map_err(|m| m.with_said(&note));
        }
        outcome
    }
}

fn unconfirmed() -> Said {
    Said::new("换机未确认，请先核对操作和暂停状态，不要重复提交", "Move unconfirmed. Check the operation and pause before submitting anything else")
}

fn operation_id(line: &Value) -> Option<&str> {
    let next = &line["next"]["resume"];
    let id = line["outcome"]["values"]["install_operation_id"].as_str()
        .or_else(|| line["operation_id"].as_str())
        .or_else(|| (next[0] == "op" && next[1] == "resume").then(|| next[2].as_str()).flatten())?;
    let digits = id.strip_prefix("op-")?;
    (!digits.is_empty() && digits.len() <= 20 && digits.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

fn refused(line: &Value) -> Said {
    let outcome = &line["outcome"];
    let code = reason(outcome);
    let problem = outcome["values"]["install_refusal"].as_str();
    let step = |name: &str| line["steps"].as_array()?.iter().find(|step| step["step"] == name);
    let apply = step("apply").map(|row| &row["result"]["evidence"]);
    let said = if code == "install_operation_interrupted" || line["next"]["resume"][0] == "op" {
        Said::new(
            "换机被中断，配置或暂停可能已经变化，请按操作号核对，勿重复提交",
            "Move interrupted. Files or pauses may have changed. Check the operation by ID; do not resubmit",
        )
    } else if line.get("waiting_for").is_some() || line["next"].get("handback").is_some() {
        Said::new("设备仍被占用，请等待当前操作结束并核对状态", "The device is busy. Wait for the current operation to end and check the state")
    } else if problem == Some("post_check_failed") || line["next"].get("pause_changed").is_some() {
        Said::new("换机后核对未通过，请核对设备和暂停状态", "Verification failed after the move. Check the device and pause")
    } else if problem == Some("interface_edge") {
        unavailable()
    } else if problem == Some("config_refused_by_target")
        && apply.is_some_and(|row| row["refused"].is_object() && row["put_back"] == true)
    {
        Said::new(
            "Runtime 拒绝了更换，文件已还原。请核对应用的暂停状态",
            "The Runtime refused the move and the files were restored. Check the application's pause",
        )
    } else if problem == Some("config_refused_by_target") && operation_id(line).is_none() {
        Said::new("Runtime 未接受免重启切换", "The Runtime did not accept this hot-only move")
    } else if line["hold"]["kept"] == true {
        Said::new("更换未完成，仍有暂停，请先核对操作", "Move incomplete. A pause remains. Check the operation first")
    } else {
        unconfirmed()
    };
    let mut said = said.with(code);
    if let Some(problem) = problem.filter(|s| s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')) {
        said = said.with(problem);
    }
    if let Some(dry) = step("dry_run") {
        if dry["outcome"]["category"] != "success" {
            said = said.with(reason(&dry["outcome"]));
        }
    }
    if let Some(refused) = apply.and_then(|row| row.get("refused")).filter(|value| value.is_object()) {
        said = said.with(reason(refused));
        if let Some(why) = refused["values"]["instance_change_problem"].as_str()
            .filter(|s| s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
        {
            said = said.with(why);
        }
    }
    said
}

// Runtime 874bed01c61 crates/lab-rescue/src/rescue.rs:3317-3386 and
// install/instance_change.rs:2293-2352. Preserve an operation ID on failures too.
fn receipt(
    line: &Value, exit: Option<i32>, choice: &MoveChoice, system: System, emulator: &MumuInstance,
) -> Result<Said, Said> {
    let id = operation_id(line);
    let tag = |said: Said| match id {
        Some(id) => said.with(id),
        None => said,
    };
    if line["runtime_restarted"] == true {
        return Err(tag(Said::new(
            "Lab 报告发生了重启，与免重启请求不符，立即核对状态",
            "The Lab reported a restart despite the hot-only request. Check the Runtime immediately",
        )));
    }
    if exit != Some(0) || line["outcome"]["code"] != "install_command_done" || line["outcome"]["category"] != "success" {
        return Err(tag(refused(line)));
    }
    let changed = &line["changed"];
    let device = &line["device"];
    let (phone, machine, to) = match choice.route {
        Route::ToPhone { .. } => (&device["to"], &device["from"], "handset"),
        Route::ToEmulator { .. } => (&device["from"], &device["to"], "emulator"),
    };
    let held = line["hold"]["kept"] == true && line["hold"]["reason"] == "instance.device_changed";
    // A reason other than the command's is the one seen at verification, not proof
    // that the same party still holds the original pause.
    let paused = device["pause_reason"].as_str().is_some_and(|s| !s.is_empty());
    if id.is_none() || line["runtime_restarted"] != false || line["runtime_running"] != true
        || line["outcome"]["values"]["operation"] != "install_instance_device"
        || changed["alias"] != choice.alias.as_str() || changed["instance_id"] != choice.instance_id.as_str()
        || changed["to"] != to || device["alias"] != choice.alias.as_str()
        || machine["kind"] != "emulator" || machine["instance_index"].as_u64() != Some(u64::from(emulator.index))
        || machine["instance_name"] != emulator.name.as_str() || phone["kind"] != "handset"
        || phone["system"] != match system { System::Android => "android", System::Ios => "ios" }
        || held == paused || device.get("due_at_unix_ms").is_some()
        || (paused && line.get("hold").is_some()) || (held && device.get("pause_reason").is_some())
        || line["next"].get("pause_changed").is_some()
    {
        return Err(tag(unconfirmed()));
    }
    let mut message = if held {
        Said::new("已换设备，应用保持暂停。核对新设备后再恢复调度", "Device changed. The application is paused. Check it before resuming")
    } else {
        Said::new("已换设备，核对时应用处于暂停状态。恢复前请先确认暂停原因", "Device changed. The application was paused at verification. Check why before resuming")
    };
    if device["from"]["running"] == true {
        message = message.with_said(&Said::new("原模拟器仍在运行", "The previous emulator is still running"));
    }
    if line.get("kept_members").is_some() {
        message = message.with_said(&Said::new(
            "原屏幕设置仍保留，请核对缩放、安全区和执行设置",
            "The previous display settings remain. Review scaling, insets and execution settings",
        ));
    }
    Ok(tag(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_lab_itself_must_offer_the_hot_only_switch() {
        let mut command = json!({"name":"instance device","params":[
            {"name":"alias"}, {"name":"handset"}, {"name":"device_key"}, {"name":"key_salt_env"},
            {"name":"mumu_index"}, {"name":"touch_backend"}, {"name":"capture_backend"}
        ]});
        assert!(!supports_move(&command));
        command["params"].as_array_mut().unwrap().push(json!({
            "name":"hot_only", "form":"switch", "type":"boolean", "written":"--hot-only"
        }));
        assert!(supports_move(&command));
        command["params"][7]["form"] = json!("option");
        assert!(!supports_move(&command));
    }

    #[test]
    fn a_move_requires_a_matching_device_pair_and_a_retained_pause_even_on_exit_zero() {
        let app = MoveChoice {
            alias: "alpha".into(), instance_id: "one".into(), epoch: "first".into(), members: vec!["alpha".into()],
            source: emulator_title(2), title: Said::new("", ""), note: Said::new("", ""),
            route: Route::ToPhone { row: 0, index: 2 },
        };
        let emulator = MumuInstance {
            index: 2, name: "test".into(), running: false, adb_port: None, android_version: None,
        };
        let judge = |line: &Value| receipt(line, Some(0), &app, System::Ios, &emulator);
        let mut line = json!({
            "outcome":{"code":"install_command_done", "category":"success",
                "values":{"operation":"install_instance_device","install_operation_id":"op-1"}},
            "runtime_running":true, "runtime_restarted":false,
            "changed":{"instance_id":"one", "alias":"alpha", "to":"handset"},
            "device":{"alias":"alpha","from":{"kind":"emulator","instance_name":"test","instance_index":2},
                "to":{"kind":"handset","system":"ios"}}
        });
        assert!(judge(&line).is_err());
        line["device"]["pause_reason"] = json!("original");
        assert!(judge(&line).is_ok());
        let mut ambiguous = line.clone();
        ambiguous["hold"] = json!({"kept":true, "reason":"instance.device_changed"});
        assert!(judge(&ambiguous).is_err());
        let mut expiring = line.clone();
        expiring["device"]["due_at_unix_ms"] = json!(12345);
        assert!(judge(&expiring).is_err());
        line["runtime_restarted"] = Value::Null;
        assert!(judge(&line).is_err());
        line["runtime_restarted"] = json!(false);
        line["device"]["from"]["instance_index"] = json!(1);
        assert!(judge(&line).is_err());
        let interrupted = json!({
            "outcome":{"code":"install_operation_interrupted"},
            "next":{"resume":["op","resume","op-2"]}
        });
        assert!(judge(&interrupted).unwrap_err().en.contains("op-2"));
        let mut denied = json!({
            "outcome":{"code":"install_command_refused","values":{"install_operation_id":"op-3",
                "install_refusal":"config_refused_by_target"}},
            "runtime_restarted":false,
            "steps":[{"step":"apply","result":{"evidence":{"put_back":true,
                "refused":{"code":"instance_change_refused","values":{"instance_change_problem":"unsupported_change"}}}}}]
        });
        let note = judge(&denied).unwrap_err();
        assert!(note.en.contains("files were restored") && note.en.contains("unsupported_change"));
        denied["steps"][0]["result"]["evidence"]["put_back"] = json!(false);
        assert!(!judge(&denied).unwrap_err().en.contains("files were restored"));
    }
}
