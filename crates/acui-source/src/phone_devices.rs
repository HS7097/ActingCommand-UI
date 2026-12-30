// SPDX-License-Identifier: GPL-3.0-only
//! #518. The configured phones come from the UI connection only. Looking for plugged-in
//! devices is a separate, explicit action: it can start the installation's device bridge.
//! A listing owns one fresh salt and one attempt to change a binding. Nothing here names a
//! serial, reads the binding file, restarts the Runtime, or changes a pause.
//!
//! Runtime a32c9b8d: contracts/device-binding.md:506-541,771-809; crates/lab-ops/src/
//! devices.rs:1305,1362,1641,2929. A wizard bind against a candidate is *not* a live bind.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use acui_host::child::{whole_line, OnHeld, OnTimeout, Spec, REDACTED};
use acui_host::digest::sha256_file;
use acui_host::key_salt::KeySalt;
use acui_host::lab::{self, Answer, INITIATOR_VARIABLE, RESCUE_INITIATOR};
pub use acui_host::{Lang, Said};
use acui_rows::{code, EventActor, EventSource};
use actingcommand_contract::{
    config_parameter_fact_section, device_key_valid, FactContent, FactScalar, FactScope, FactValue,
    RuntimeFactScope, CONFIG_INSTANCE_PARAMETERS_FACT_PREFIX, CONFIG_PARAMETERS_FACT_PREFIX,
    CONFIG_SELECTION_FACT_KEY,
};
use actingcommand_runtime_client::{RuntimeChannel, RuntimeClient, RuntimeClientConfig};
use actingcommand_runtime_config::{
    find_row, instance_key, KeyName, CAPTURE_BACKEND, CAPTURE_BACKEND_TOKENS, DEVICE_GROUP, DEVICE_KIND,
    DEVICE_SYSTEM, TOUCH_BACKEND, TOUCH_BACKEND_TOKENS,
};
use serde_json::Value;

use crate::install_guard::{self, InstallState};

mod change;
pub use change::{can_move, moves, MoveChoice, Moves};

const SALT: &str = "ACUI_DEVICE_KEY_SALT";
const TIMEOUT: Duration = Duration::from_secs(180);
const FRESH: Duration = Duration::from_secs(120);
const AVAILABLE: &str = "session.instance.available";
static OPERATION: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Android,
    Ios,
}

/// Application names are from Status, never a phone label supplied by the bridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub epoch: String,
    pub instance_id: String,
    pub alias: String,
    pub system: System,
    pub group: Option<String>,
    pub members: Vec<String>,
    pub health: Said,
    pub backend: Said,
    unbound: bool,
    busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    pub system: System,
    pub model: Option<String>,
    /// The Android link state or "listed": the iOS bridge reports no link state.
    pub state: String,
    pub bound_aliases: Vec<String>,
}

struct Roster {
    targets: Vec<Target>,
    emulators: Vec<change::Registered>,
    pid: u32,
    pauses: BTreeMap<String, u64>,
    selection: String,
    version: Option<u64>,
}

struct Scan {
    phones: Vec<Phone>,
    // Never put these on a display row, in Debug, in an error, or in a log.
    keys: Vec<Option<String>>,
    warnings: Vec<Said>,
}

/// Kept off the event loop except for drawing its public rows and checking a choice.
pub struct Listing {
    root: PathBuf,
    state_root: PathBuf,
    roster: Roster,
    salt: KeySalt,
    scan: Scan,
    at: Instant,
}

fn busy() -> Said {
    Said::new("另一项手机操作还没结束", "Another phone operation is still in progress")
}

fn stale() -> Said {
    Said::new("手机、绑定或应用已变化，请重新查找手机", "The phone, binding or application changed. List phones again")
}

fn unknown() -> Said {
    Said::new("无法核实当前绑定，请重新查找手机", "Cannot verify the current binding. List phones again")
}

fn bad_config() -> Said {
    Said::new("无法核实运行中的手机配置，请检查后重读", "Cannot verify the running phone configuration. Check it and refresh")
}

fn ipc_error(error: impl Into<crate::ClientFailure>) -> Said {
    let failure: crate::ClientFailure = error.into();
    Said::new("没有读到 Runtime 状态", "Could not read Runtime status").with(failure.code)
}

struct Health {
    text: Said,
    unbound: bool,
}

// Read no evidence, and do not turn missing or expired availability into "unbound".
// Runtime a32c9b8d contracts/instance-fact-store.md:324-354.
fn health(client: &RuntimeClient, alias: &str) -> Result<Health, Said> {
    let read = client.instance_fact_snapshot_by_prefix(alias, Some(AVAILABLE)).map_err(ipc_error)?;
    let own = FactScope::Instance { instance_id: alias.to_owned() };
    let record = read.snapshot.records.iter().find(|row| row.key == AVAILABLE && row.scope == own);
    let Some(row) = record else {
        return Ok(Health { text: Said::new("未报告可用状态", "Availability not reported"), unbound: false });
    };
    if row.is_expired(read.source.sampled_completed_at_unix_ms) {
        return Ok(Health { text: Said::new("可用状态已过期", "Availability expired"), unbound: false });
    }
    let FactContent::Inline { value: FactValue::Boolean(available) } = &row.content else {
        return Err(bad_config());
    };
    let source = row.source_snapshot_id.as_str();
    let unbound = !*available && row.source_detector == "runtime.device-link" && source == "device_link:unbound";
    let text = if *available {
        Said::new("可用", "Available")
    } else if unbound {
        Said::new("未绑定", "Unbound")
    } else {
        match source {
            "device_link:absent" => Said::new("未发现设备", "Device absent"),
            "device_link:offline" => Said::new("已离线", "Offline"),
            "device_link:unauthorized" => Said::new("未授权", "Not authorized"),
            "device_link:no_permissions" => Said::new("无连接权限", "Connection not permitted"),
            state if state.starts_with("device_link:") => Said::new("连接不可用", "Link unavailable"),
            state if state.starts_with("device_state:") => Said::new("设备状态限制", "Device state hold"),
            state if state.starts_with("backend_selfcheck:") => Said::new("自检尚未通过", "Self-check not passed"),
            _ => Said::new("目前不可用", "Unavailable"),
        }
    };
    Ok(Health { text, unbound })
}

/// IPC only, including for phones with no backend rows (iOS). No discovery on opening the page.
pub fn configured(state_root: &Path) -> Result<Vec<Target>, Said> {
    Ok(roster(state_root, false)?.targets)
}

fn roster(state_root: &Path, for_change: bool) -> Result<Roster, Said> {
    let config = RuntimeClientConfig::new(state_root, RuntimeChannel::Ui, EventActor::Ui, EventSource::Ui)
        .with_io_timeout(Duration::from_secs(10));
    let client = crate::runtime_connection(config).map_err(ipc_error)?;
    let epoch = code(&client.runtime_info().owner_epoch());
    let status = client.status().map_err(ipc_error)?;
    if code(&status.owner_epoch()) != epoch {
        return Err(stale());
    }
    let read = client.runtime_fact_snapshot_kept(
        &[CONFIG_PARAMETERS_FACT_PREFIX, CONFIG_SELECTION_FACT_KEY],
        crate::asks_fact_prefixes().map_err(|_| bad_config())?,
    ).map_err(ipc_error)?;
    let mut parameters = BTreeMap::new();
    let mut selection = None;
    // A missing instance fact must not make one member of a shared device look
    // independent. Older read-only installations can still have a combined fact.
    let mut reported = BTreeSet::new();
    for record in &read.snapshot.records {
        if record.scope != RuntimeFactScope::Runtime {
            continue;
        }
        let FactValue::RecordList(rows) = &record.value else { return Err(bad_config()) };
        if record.key == CONFIG_SELECTION_FACT_KEY {
            if selection.is_some() || rows.len() != 1 {
                return Err(bad_config());
            }
            let Some(FactScalar::String(digest)) = rows.first().and_then(|row| row.get("config_sha256")) else {
                return Err(bad_config());
            };
            selection = Some(digest.clone());
        } else if let Some(section) = record.key.strip_prefix(CONFIG_PARAMETERS_FACT_PREFIX) {
            if let Some(id) = record.key.strip_prefix(CONFIG_INSTANCE_PARAMETERS_FACT_PREFIX) {
                if !rows.is_empty() && !reported.insert(id) {
                    return Err(bad_config());
                }
            }
            for row in rows {
                let Some(FactScalar::String(key)) = row.get("key") else { return Err(bad_config()) };
                if for_change && config_parameter_fact_section(key) != section {
                    return Err(bad_config());
                }
                if parameters.insert(key.as_str(), row.get("value")).is_some() {
                    return Err(bad_config());
                }
            }
        }
    }
    let mut targets = Vec::new();
    let mut emulators = Vec::new();
    let mut emulator_groups = BTreeSet::new();
    let mut pauses = BTreeMap::new();
    for instance in status.instances() {
        let instance_id = code(&instance.instance_id());
        if for_change && !reported.remove(instance_id.as_str()) {
            return Err(bad_config());
        }
        if let Some(pause) = instance.pause() {
            pauses.insert(instance.instance_alias().to_owned(), pause.revision);
        }
        let occupied = instance.lease_active() || instance.activity().is_some()
            || instance.destructive_step_active() || instance.device_held().is_some()
            || instance.takeover_cooldown_active() || instance.ladder_busy_hold().is_some()
            || instance.pause().is_some_and(|pause| {
                let why = pause.pause_reason.as_str();
                why.starts_with("lab-takeover-") || why == crate::workbench::TAKEOVER_RUNNING_OUT_PAUSE_REASON
            });
        let param = |name: &str| -> Result<Option<&str>, Said> {
            match parameters.get(instance_key(&instance_id, name).as_str()) {
                None => Ok(None),
                Some(Some(FactScalar::String(word))) if !word.is_empty() => Ok(Some(word)),
                _ => Err(bad_config()),
            }
        };
        match param(DEVICE_KIND)? {
            Some("handset") => {}
            Some("emulator") | None => {
                if let Some(group) = param(DEVICE_GROUP)? {
                    emulator_groups.insert(group);
                } else if instance.game_id().is_some() {
                    emulators.push(change::Registered {
                        alias: instance.instance_alias().to_owned(),
                        instance_id,
                        epoch: epoch.clone(),
                        busy: occupied || instance.resource_fence().is_some(),
                    });
                }
                continue;
            }
            _ => return Err(bad_config()),
        }
        let (system, backend) = match param(DEVICE_SYSTEM)? {
            Some("ios") => (System::Ios, Said::new("iOS 专用后端", "iOS device bridge")),
            Some("android") | None => {
                let touch = param(TOUCH_BACKEND)?.filter(|v| TOUCH_BACKEND_TOKENS.contains(v)).ok_or_else(bad_config)?;
                let capture = param(CAPTURE_BACKEND)?.filter(|v| CAPTURE_BACKEND_TOKENS.contains(v)).ok_or_else(bad_config)?;
                (System::Android, Said::new(
                    format!("触控 {touch} · 截图 {capture}"),
                    format!("Touch: {touch} · capture: {capture}"),
                ))
            }
            _ => return Err(bad_config()),
        };
        let group = param(DEVICE_GROUP)?.map(str::to_owned);
        let alias = instance.instance_alias().to_owned();
        let health = health(&client, &alias)?;
        targets.push(Target {
            epoch: epoch.clone(), instance_id, system, backend, group, alias,
            health: health.text, unbound: health.unbound, members: Vec::new(),
            busy: occupied,
        });
    }
    // A missing Status entry must not make a shared phone appear to have just one
    // application: the Lab binds the configuration's full group, not the visible rows.
    for key in parameters.keys() {
        if let Some((row, Some(id))) = find_row(key) {
            if row.name == KeyName::PerInstance(DEVICE_GROUP)
                && !status.instances().iter().any(|app| code(&app.instance_id()) == id)
            {
                return Err(bad_config());
            }
        }
    }
    let mut groups = BTreeMap::new();
    if for_change && (!reported.is_empty() || read.config_version.is_none()) {
        return Err(bad_config());
    }
    for target in &targets {
        if let Some(group) = &target.group {
            if emulator_groups.contains(group.as_str()) {
                return Err(bad_config());
            }
            let (system, members) = groups.entry(group.clone()).or_insert((target.system, Vec::new()));
            if *system != target.system {
                return Err(bad_config());
            }
            members.push(target.alias.clone());
        }
    }
    for target in &mut targets {
        target.members = match target.group.as_ref() {
            Some(group) => groups[group].1.clone(),
            None => vec![target.alias.clone()],
        };
    }
    Ok(Roster {
        targets, emulators, pid: client.runtime_info().pid(), pauses,
        selection: selection.ok_or_else(bad_config)?, version: read.config_version,
    })
}

/// As in installed_start, a linked tools folder must not redirect a press to another root.
fn guard(root: &Path, state_root: &Path) -> Result<(), Said> {
    if install_guard::clear_to_run(root, Duration::from_millis(500)) != InstallState::Idle {
        return Err(Said::new("安装操作尚未完成或无法核实，请稍后重读", "Installation unfinished or busy. Refresh later"));
    }
    check_tool(root, state_root)
}

fn check_tool(root: &Path, state_root: &Path) -> Result<(), Said> {
    if !crate::tool_may_connect(state_root) {
        return Err(Said::new("Runtime 不属于这个安装", "The Runtime does not belong to this installation"));
    }
    let failed = |_| Said::new("无法核对安装工具的位置", "Cannot verify where the installation's tools are");
    let canonical = root.canonicalize().map_err(failed)?;
    if lab::actinglab(root).canonicalize().map_err(failed)? != lab::actinglab(&canonical)
        || canonical.parent().is_some_and(|dir| dir.ends_with("install/builds"))
    {
        return Err(Said::new("Lab 不属于这个安装", "The Lab does not belong to this installation"));
    }
    Ok(())
}

fn unsupported() -> Said {
    Said::new("此安装不支持在线管理手机", "This installation does not support live phone management")
}

fn help(root: &Path, row: &str, required: &[&str]) -> Result<(), Said> {
    let args: Vec<_> = std::iter::once("help").chain(row.split(' ')).map(std::ffi::OsString::from).collect();
    let reply = lab::lab(root, &args, Duration::from_secs(60), OnTimeout::End)?;
    let command = reply.member("command").ok_or_else(unsupported)?;
    let params = command["params"].as_array().ok_or_else(unsupported)?;
    if !reply.ok() || command["name"] != row
        || !required.iter().all(|key| params.iter().any(|param| param["name"] == *key))
    {
        return Err(unsupported().with(row));
    }
    Ok(())
}

fn bad_list() -> Said {
    Said::new("手机列表不完整，请重新查找", "The phone list is incomplete. List phones again")
}

/// Only application aliases already returned on the UI's own Status connection may be shown.
fn aliases(row: &Value, field: &str, roster: &Roster, system: System) -> Result<Vec<String>, Said> {
    let Some(list) = row.get(field) else { return Ok(Vec::new()) };
    let mut names = Vec::<String>::new();
    for value in list.as_array().ok_or_else(bad_list)? {
        let alias = value.as_str().ok_or_else(bad_list)?;
        if !roster.targets.iter().any(|t| t.system == system && t.alias == alias) {
            return Err(unknown());
        }
        if names.iter().any(|name| name.as_str() == alias) {
            return Err(bad_list());
        }
        names.push(alias.to_owned());
    }
    Ok(names)
}

// A device_key never leaves the lookup table: after a replug it still finds the same device,
// unlike a handle. No listing is inferred from a lost answer or a failed command.
fn read_scan(line: &Value, roster: &Roster) -> Result<Scan, Said> {
    let mut warnings = Vec::new();
    if line.get("bindings_unread").is_some() {
        return Err(unknown());
    }
    if line.get("device_keys_unmade").is_some() {
        return Err(Said::new("无法确认手机身份，未作改动", "Could not identify the phones. Nothing changed"));
    }
    let ios_missing = line.get("ios_devices_unlisted").is_some();
    if ios_missing {
        warnings.push(Said::new("没有取得 iOS 手机列表", "The iOS phone list could not be read"));
    }
    let mut phones = Vec::new();
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    for row in line["devices"].as_array().ok_or_else(bad_list)? {
        let system = match row.get("system") {
            None => System::Android,
            Some(value) if value == "ios" && !ios_missing => System::Ios,
            _ => return Err(bad_list()),
        };
        match (system, row["transport"].as_str()) {
            (_, Some("usb")) => {}
            (System::Android, Some("tcp")) | (System::Ios, Some("network" | "unknown")) => continue,
            _ => return Err(bad_list()),
        }
        if row.get("bound_alias").is_some() {
            return Err(unsupported());
        }
        let bound_aliases = aliases(row, "bound_aliases", roster, system)?;
        if bound_aliases.iter().any(|name| !seen.insert(name.clone())) {
            return Err(unknown());
        }
        let state = match system {
            System::Ios => "listed",
            System::Android => match row["state"].as_str() {
                Some(word @ ("device" | "offline" | "no" | "unauthorized")) => word,
                Some(_) => "other",
                None => return Err(bad_list()),
            },
        };
        let key = match row.get("device_key") {
            Some(value) => {
                let key = value.as_str().filter(|s| device_key_valid(s)).ok_or_else(bad_list)?;
                if keys.iter().any(|k: &Option<String>| k.as_deref() == Some(key)) {
                    return Err(unknown());
                }
                Some(key.to_owned())
            }
            None => None,
        };
        // Only the bridge's short model word. In particular no label, name, serial or endpoint.
        let model = row["model"].as_str().filter(|word| {
            system == System::Android && !word.is_empty() && word.len() <= 64
                && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_ .".contains(&b))
        }).map(str::to_owned);
        phones.push(Phone { system, model, state: state.to_owned(), bound_aliases });
        keys.push(key);
    }
    Ok(Scan { phones, keys, warnings })
}

fn scan(root: &Path, salt: &KeySalt, roster: &Roster) -> Result<Scan, Said> {
    let args = lab::words(&["devices", "--key-salt-env", SALT]);
    let reply = lab::lab_salted(root, &args, salt, SALT, TIMEOUT, OnTimeout::End, OnHeld::Take)
        .map_err(|failed| failed.reason)?;
    let line = result_line(&reply).ok_or_else(bad_list)?;
    if !reply.ok() || line["outcome"]["code"] != "device_list_reported"
        || line["outcome"]["category"] != "success"
    {
        return Err(Said::new("未能列出手机", "Could not list phones").with(reason(&line["outcome"])));
    }
    let mut scan = read_scan(&line, roster)?;
    if reply.held || !reply.stderr.trim().is_empty() {
        scan.warnings.push(Said::new("设备桥返回了诊断信息或输出管道仍被占用", "Bridge diagnostics or a pipe held open after the list"));
    }
    Ok(scan)
}

fn result_line(reply: &Answer) -> Option<Value> {
    if reply.held {
        whole_line(&reply.stdout)
    } else {
        reply.line.clone()
    }
}

/// Never include free-form output, paths or the device key from a Lab error.
fn reason(outcome: &Value) -> &str {
    outcome["code"].as_str().filter(|s| !s.is_empty() && s.len() <= 80
        && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit()))
        .unwrap_or("unknown")
}

/// Only on request. Each invocation uses a new salt; two lists cannot trade selections.
pub fn list(root: &Path, state_root: &Path) -> Result<Listing, Said> {
    let _operation = OPERATION.try_lock().map_err(|_| busy())?;
    read_listing(root, state_root)
}

fn read_listing(root: &Path, state_root: &Path) -> Result<Listing, Said> {
    guard(root, state_root)?;
    if crate::runtime_client_revision().map_err(|_| bad_config())? < 46 {
        return Err(unsupported());
    }
    let roster = roster(state_root, true)?;
    help(root, "devices", &["key_salt_env"])?;
    help(root, "devices bind", &["instance", "device_key", "key_salt_env", "bound_via"])?;
    help(root, "devices unbind", &["instance"])?;
    let salt = KeySalt::mint()?;
    let scan = scan(root, &salt, &roster)?;
    Ok(Listing { root: root.to_owned(), state_root: state_root.to_owned(), roster, salt, scan, at: Instant::now() })
}

impl Listing {
    pub fn rows(&self) -> &[Phone] {
        &self.scan.phones
    }

    pub fn targets(&self) -> &[Target] {
        &self.roster.targets
    }

    pub fn warnings(&self) -> &[Said] {
        &self.scan.warnings
    }

    fn target(&self, alias: &str) -> Result<&Target, Said> {
        self.targets().iter().find(|target| target.alias == alias).ok_or_else(stale)
    }

    fn current(&self, target: &Target) -> Option<usize> {
        self.rows().iter().position(|row| row.bound_aliases.contains(&target.alias))
    }

    /// A local check for the confirmation UI. None denotes an unbind, never an absent choice
    /// on the bind button. Shared phones stay read-only until whole-group hot apply is available.
    pub fn check(&self, alias: &str, selected: Option<usize>) -> Result<(), Said> {
        if self.at.elapsed() >= FRESH {
            return Err(Said::new("列表已过期，请重新查找手机", "The list has expired. List phones again"));
        }
        let target = self.target(alias)?;
        if alias.starts_with('-') || alias.trim().is_empty() {
            return Err(bad_config());
        }
        single_member(target)?;
        let current = self.current(target);
        if target.busy {
            return Err(Said::new("手机正被占用，请稍后重读", "The phone is in use. Refresh later"));
        }
        if target.unbound != current.is_none() {
            return Err(unknown());
        }
        if let Some(index) = current {
            let before = &self.rows()[index];
            if before.system != target.system || self.scan.keys[index].is_none()
                || before.bound_aliases.iter().any(|name| !target.members.contains(name))
            {
                return Err(unknown());
            }
        } else if selected.is_none() {
            return Err(unknown());
        }
        if let Some(index) = selected {
            let row = self.rows().get(index).ok_or_else(stale)?;
            if row.system != target.system {
                return Err(Said::new("手机系统与应用不符", "The phone and application use different systems"));
            }
            if !matches!(row.state.as_str(), "listed" | "device") || self.scan.keys[index].is_none() {
                return Err(Said::new("尚未取得这台手机的授权或身份", "The phone is not authorized or cannot be identified"));
            }
            if current == selected {
                return Err(Said::new("已经绑定到这台手机", "Already bound to this phone"));
            }
            if !row.bound_aliases.is_empty() {
                return Err(Said::new("另一应用或设备组正在使用这台手机", "This phone belongs to another application or group"));
            }
            if self.rows().iter().filter(|p| p.system == row.system && p.model == row.model
                && p.bound_aliases.is_empty()).count() > 1
            {
                return Err(Said::new("有多台手机无法区分，请只接上要绑定的那台并重读", "Multiple phones look alike. Connect only the intended new phone and refresh"));
            }
        }
        Ok(())
    }

    /// Neither write takes a preview token. Match each confirmed application and both sides
    /// of the move again, with the same salt, just before sending it.
    fn recheck(&self, members: &[String]) -> Result<(), Said> {
        guard(&self.root, &self.state_root)?;
        let fresh = scan(&self.root, &self.salt, &self.roster)?;
        if fresh.keys != self.scan.keys || fresh.phones != self.scan.phones || fresh.warnings != self.scan.warnings {
            return Err(stale());
        }
        let now = roster(&self.state_root, true)?;
        if self.roster.pid != now.pid || self.roster.version != now.version || self.roster.selection != now.selection
            || members.iter().any(|name| {
                if self.roster.pauses.get(name) != now.pauses.get(name) {
                    return true;
                }
                if let Some(before) = self.targets().iter().find(|t| &t.alias == name) {
                    !now.targets.contains(before)
                } else {
                    !self.roster.emulators.iter().any(|item| &item.alias == name && now.emulators.contains(item))
                }
            })
        {
            return Err(stale());
        }
        Ok(())
    }

    /// Last local checks after any slow discovery. No sleep, device command or separate
    /// Lab query between these and sending the reviewed change.
    fn before_write(&self) -> Result<(), Said> {
        check_tool(&self.root, &self.state_root)?;
        if install_guard::install_state(&self.root) != InstallState::Idle {
            return Err(busy());
        }
        let config = self.root.join("actingd.config.json");
        let (hash, _) = sha256_file(&config, &mut |_| {}).map_err(|_| bad_config())?;
        if self.roster.selection != format!("sha256:{hash}") {
            return Err(Said::new("文件与运行中的配置不同，未改绑定", "The file differs from the running configuration. No binding changed"));
        }
        Ok(())
    }

    /// Consumes this confirmation. Never issue a second bind or unbind after a lost answer.
    pub fn apply(self, alias: &str, selected: Option<usize>) -> Result<Said, Said> {
        let _operation = OPERATION.try_lock().map_err(|_| busy())?;
        self.check(alias, selected)?;
        let target = self.target(alias)?;
        self.recheck(&target.members)?;
        self.before_write()?;
        self.check(alias, selected)?;
        let mut spec = Spec::new(&lab::actinglab(&self.root)).arg("--json").arg("devices")
            .env(INITIATOR_VARIABLE, RESCUE_INITIATOR).cwd(&self.root);
        if let Some(index) = selected {
            let key = self.scan.keys[index].as_deref().ok_or_else(unknown)?;
            spec = self.salt.pass_in_env(
                spec.arg("bind").arg(alias).arg("--device-key").secret_arg(key)
                    .arg("--key-salt-env").arg(SALT).arg("--bound-via").arg("ui"),
                SALT,
            );
        } else {
            spec = spec.arg("unbind").arg(alias);
        }
        let answer = lab::answer_or_left(&spec, TIMEOUT, OnTimeout::Leave, OnHeld::Take)
            .map_err(|failed| unconfirmed().with_said(&failed.reason))?;
        let line = result_line(&answer).ok_or_else(unconfirmed)?;
        let mut said = receipt(&line, answer.code, target, selected.is_some())?;
        if answer.held || !answer.stderr.trim().is_empty() {
            said = said.with_said(&Said::new("Lab 另有诊断信息或输出管道仍被占用", "Lab diagnostics or a pipe held open"));
        }
        Ok(said)
    }
}

// Runtime a32c9b8d contracts/device-binding.md:526-535. A group bind writes all
// members before asking the Runtime. Reject it before constructing either write.
fn single_member(target: &Target) -> Result<(), Said> {
    match target.members.as_slice() {
        [alias] if alias == &target.alias => Ok(()),
        [_, _, ..] => Err(Said::new(
            "换绑会影响整组，需等下次启动才能生效，也不能单独解绑。此处仅供查看。",
            "Rebinding affects the entire group and takes effect at the next start. Members cannot be unbound separately. View only.",
        )),
        _ => Err(unknown()),
    }
}

fn unconfirmed() -> Said {
    Said::new("绑定结果未确认，请重读核对，不要重复提交", "Binding not confirmed. Refresh and verify before sending anything else")
}

fn refusal(line: &Value) -> Said {
    let message = match line["binding_file"].as_str() {
        Some("new") => Said::new("新绑定文件已保留，生效情况未确认，请重读", "New binding file kept; effect unconfirmed. Refresh to check"),
        Some("restored") => Said::new("Runtime 拒绝了改动，原绑定已恢复", "The Runtime refused the change. The previous binding was restored"),
        Some("changed_elsewhere") => Said::new("绑定已被别处更改，未覆盖，请重读", "Bindings changed elsewhere and were not overwritten. Refresh to check"),
        _ if line["outcome"]["values"]["device_binding_problem"] == "group_member_unbound" => {
            Said::new("共用手机的应用不能单独解绑", "An application on a shared phone cannot be unbound separately")
        }
        _ => unconfirmed(),
    };
    message.with(reason(&line["outcome"]))
}

// An exit code cannot distinguish a file change from a live one (Runtime a32c9b8d
// crates/lab-ops/src/devices.rs:2930-2986). No second write or restart follows any receipt.
fn receipt(line: &Value, exit: Option<i32>, target: &Target, binding: bool) -> Result<Said, Said> {
    // Lab warnings wrap the outcome. The separate not_applied member is an outcome itself.
    let mut verdict = verdict(line, exit, target, binding);
    if let Some(warnings) = line.get("warnings") {
        for warning in warnings.as_array().ok_or_else(unconfirmed)? {
            let cause = reason(&warning["outcome"]);
            verdict = match verdict {
                Ok(message) => Ok(message.with(cause)),
                Err(message) => Err(message.with(cause)),
            };
        }
    }
    verdict
}

fn verdict(line: &Value, exit: Option<i32>, target: &Target, binding: bool) -> Result<Said, Said> {
    if exit != Some(0) || line["outcome"]["code"] != "device_binding_changed"
        || line["outcome"]["category"] != "success"
    {
        return Err(refusal(line));
    }
    if line["alias"] != target.alias.as_str() || line.get("config").is_some() {
        return Err(unconfirmed());
    }
    if binding {
        // secret_arg replaces only the key we submitted in the child's output.
        let system_matches = match target.system {
            System::Android => line.get("system").is_none(),
            System::Ios => line["system"] == "ios",
        };
        if !system_matches || line["device_key"] != REDACTED {
            return Err(unconfirmed());
        }
        let expected: BTreeSet<_> = target.members.iter().map(String::as_str).collect();
        match line.get("changed_aliases") {
            Some(Value::Array(rows)) if rows.len() == expected.len()
                && rows.iter().filter_map(Value::as_str).collect::<BTreeSet<_>>() == expected => {}
            None if expected.len() == 1 => {}
            _ => return Err(unconfirmed()),
        }
    } else if line["unbound"] == false && line["restart_required"] == false {
        return Err(Said::new("未找到原绑定，未作改动，请重读", "No existing binding was found. Nothing changed. Refresh to check"));
    } else if line["unbound"] != true {
        return Err(unconfirmed());
    }
    let result = match (line.get("applied"), line["restart_required"].as_bool(), line.get("binding_file")) {
        (Some(Value::Bool(true)), Some(false), Some(file)) if file == "new" && line.get("not_applied").is_none() => {
            if binding {
                Said::new("已绑定，Runtime 已采用", "Bound and applied by the Runtime")
            } else {
                Said::new("已解绑，Runtime 已采用", "Unbound and applied by the Runtime")
            }
        }
        (Some(Value::Bool(false)), Some(true), Some(file)) if file == "new" && line["not_applied"].is_object() => {
            Said::new("文件已改，本次未生效，等待下次启动", "File changed, not applied live. Pending the next start")
                .with(reason(&line["not_applied"]))
        }
        (None, Some(true), None) => {
            Said::new("文件已改，未确认在线生效，等待下次启动", "File changed; no live confirmation. Pending the next start")
        }
        _ => return Err(unconfirmed()),
    };
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ios_does_not_claim_a_link_state_and_old_bindings_are_not_a_free_phone() {
        let roster = Roster {
            targets: Vec::new(), emulators: Vec::new(), pid: 1, pauses: BTreeMap::new(),
            selection: String::new(), version: None,
        };
        let line = json!({"devices": [
            {"transport":"tcp", "state":"device"},
            {"system":"ios", "transport":"usb", "label":"not a model"},
            {"transport":"usb", "state":"unauthorized"}
        ]});
        let read = read_scan(&line, &roster).unwrap();
        assert_eq!(read.phones.len(), 2);
        assert_eq!(read.phones[0].system, System::Ios);
        assert_eq!(read.phones[0].state, "listed");
        assert!(read.phones[0].model.is_none());
        assert_eq!(read.phones[1].state, "unauthorized");
        let old = json!({"devices": [{"transport":"usb", "state":"device", "bound_aliases":["old"]}]});
        assert!(read_scan(&old, &roster).is_err());
    }

    #[test]
    fn both_binding_operations_require_a_single_identified_member() {
        let mut target = Target {
            alias: "alpha".into(), instance_id: "one".into(), epoch: "first".into(),
            system: System::Ios, members: vec!["alpha".into(), "beta".into()], group: Some("group".into()),
            health: Said::new("", ""), backend: Said::new("", ""), unbound: false, busy: false,
        };
        assert!(single_member(&target).is_err());
        target.members.remove(0);
        assert!(single_member(&target).is_err());
        target.members = vec!["alpha".into()];
        assert!(single_member(&target).is_ok());
    }

    #[test]
    fn binding_success_needs_the_expected_group_and_an_explicit_live_verdict() {
        let target = Target {
            alias: "alpha".into(), instance_id: "one".into(), epoch: "first".into(),
            system: System::Android, members: vec!["alpha".into(), "beta".into()], group: Some("group".into()),
            health: Said::new("", ""), backend: Said::new("", ""), unbound: false, busy: false,
        };
        let mut answer = json!({
            "alias":"alpha", "outcome":{"code":"device_binding_changed", "category":"success"},
            "device_key": REDACTED, "binding_file":"new", "restart_required":false, "applied":true,
        });
        assert!(receipt(&answer, Some(0), &target, true).is_err());
        answer["changed_aliases"] = json!(["alpha","beta"]);
        let live = receipt(&answer, Some(0), &target, true).unwrap();
        answer["restart_required"] = json!(true);
        assert!(receipt(&answer, Some(0), &target, true).is_err());
        answer["applied"] = json!(false);
        answer["not_applied"] = json!({"code":"unsupported_change"});
        let later = receipt(&answer, Some(0), &target, true).unwrap();
        assert_ne!(live, later);
        let restored = refusal(&json!({"binding_file":"restored"}));
        assert_ne!(restored, refusal(&json!({"binding_file":"new"})));
        assert_ne!(restored, refusal(&json!({"binding_file":"changed_elsewhere"})));
        let noop = json!({
            "alias":"alpha", "outcome":{"code":"device_binding_changed", "category":"success"},
            "unbound":false, "restart_required":false,
            "warnings":[{"outcome":{"code":"config_unreadable","values":{"path":"not-for-display"}}}]
        });
        let note = receipt(&noop, Some(0), &target, false).unwrap_err();
        assert!(note.en.contains("config_unreadable"));
        assert!(!note.en.contains("not-for-display"));
    }
}
