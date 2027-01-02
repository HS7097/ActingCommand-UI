// SPDX-License-Identifier: GPL-3.0-only
//! #518. The configured phones come from the UI connection only. Looking for plugged-in
//! devices is a separate, explicit action: it can start the installation's device bridge.
//! The ordinary Lab rows name only file associations. An explicit read with
//! a verified revision 50 Runtime can compare those with effective bindings.
//! Neither read grants write access. No device key is displayed; only a review
//! (`binding`, G1a and G1b) keeps one, in memory, for its one write, and a pick kept for one
//! new read of the same review (`Kept`), to find the same phone there.
//! Runtime 3376f110 contracts/device-binding.md:500-535 and
//! crates/lab-ops/src/devices.rs:1655-1782,1846-1960; the tickets and the writes at
//! Runtime 70ec0553 (`binding`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use acui_host::child::{whole_line, OnHeld, OnTimeout};
use acui_host::key_salt::KeySalt;
use acui_host::lab::{self, Answer};
pub use acui_host::{Lang, Said};
use acui_rows::{code, EventActor, EventSource};
use actingcommand_contract::{
    config_parameter_fact_section, FactContent, FactScalar, FactScope, FactValue,
    RuntimeFactScope, CONFIG_INSTANCE_PARAMETERS_FACT_PREFIX, CONFIG_PARAMETERS_FACT_PREFIX,
};
use actingcommand_runtime_client::{RuntimeChannel, RuntimeClient, RuntimeClientConfig};
use actingcommand_runtime_config::{
    find_row, instance_key, KeyName, CAPTURE_BACKEND, CAPTURE_BACKEND_TOKENS, DEVICE_GROUP, DEVICE_KIND,
    DEVICE_SYSTEM, TOUCH_BACKEND, TOUCH_BACKEND_TOKENS,
};
use serde_json::Value;

use crate::connected_build::ConnectedBuild;
use crate::install_guard::{self, InstallState};
use crate::workbench::backends::Drives;
use crate::RuntimeFacts;

mod binding;
mod comparison;
pub use binding::{
    change, interrupted, read_reply, reread_before, review_left, shared_models, review_open, review_window, window_words, Ask,
    Candidate, Choice, Kept, Offers, ReadBack, Reply, Review, Shown, Subject, Written, GROUP_REVISION,
    SINGLE_REVISION,
};
pub use comparison::{Binding, Comparison, Pair, Usb};

const COMPARE_REVISION: u64 = 50;
const SALT: &str = "ACUI_DEVICE_KEY_SALT";
const TIMEOUT: Duration = Duration::from_secs(180);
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    pub system: System,
    pub model: Option<String>,
    /// The Android link state or "listed": the iOS bridge reports no link state.
    pub state: String,
    /// File associations only. An empty list is not evidence of a free or idle phone.
    pub bound_aliases: Vec<String>,
}

/// Both reads start from the same workbench evidence, even if the phone
/// subset is empty. A missing version on an old installation stays missing.
#[derive(Clone, PartialEq, Eq)]
pub struct ScanSource {
    pub owner: RuntimeFacts,
    pub instances: Vec<(String, String, Drives)>,
    pub groups: BTreeMap<String, String>,
    pub version: Option<u64>,
}

/// A wall-clock label and its local monotonic observation travel together.
#[derive(Clone, Copy)]
pub struct ReadTime {
    pub at: Instant,
    pub unix_ms: u64,
}

impl ReadTime {
    pub fn valid(self) -> bool {
        self.unix_ms != 0 && self.unix_ms != u64::MAX
    }

    pub fn elapsed(self, now: Self, tolerance: Duration) -> Option<Duration> {
        if !self.valid() || !now.valid() {
            return None;
        }
        let age = now.at.checked_duration_since(self.at)?;
        let wall = Duration::from_millis(now.unix_ms.checked_sub(self.unix_ms)?);
        (age.abs_diff(wall) < tolerance).then_some(age.max(wall))
    }

    pub fn fresh(self, now: Self, limit: Duration) -> bool {
        self.elapsed(now, limit).is_some_and(|age| age < limit)
    }
}

impl ScanSource {
    pub fn accepts(
        &self, current: Option<&Self>, started: ReadTime, completed: ReadTime,
        now: ReadTime, limit: Duration,
    ) -> bool {
        current == Some(self) && started.fresh(now, limit)
            && started.elapsed(completed, limit).is_some() && completed.elapsed(now, limit).is_some()
    }
}

pub struct Listing {
    targets: Vec<Target>,
    phones: Vec<Phone>,
    warnings: Vec<Said>,
    comparison: Option<(String, Comparison)>,
    offers: Offers,
    review: Option<Review>,
}

impl Listing {
    /// What this read found the build and the Lab to offer: a way to ask a review, no more.
    pub fn offers(&self) -> Offers {
        self.offers
    }

    /// The review a ticket read gave, if any.
    pub fn review(&self) -> Option<&Review> {
        self.review.as_ref()
    }

    /// The review, taken out: one hold sends it once, and a cancel drops it.
    pub fn take_review(&mut self) -> Option<Review> {
        self.review.take()
    }

    pub fn rows(&self) -> &[Phone] {
        &self.phones
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn warnings(&self) -> &[Said] {
        &self.warnings
    }

    pub fn comparison(&self) -> Option<&(String, Comparison)> {
        self.comparison.as_ref()
    }
}

fn busy() -> Said {
    Said::new("另一项手机操作还没结束", "Another phone operation is still in progress")
}

fn stale() -> Said {
    Said::new(
        "运行实例、应用名单或配置与当前状态不符，请刷新应用状态",
        "The Runtime, application list or configuration no longer matches. Refresh application status",
    )
}

fn unknown() -> Said {
    Said::new("绑定文件的关联无法核实，请重新查找手机", "Cannot verify the associations in the binding file. List phones again")
}

fn bad_config() -> Said {
    Said::new("无法核实运行中的手机配置，请检查后重读", "Cannot verify the running phone configuration. Check it and refresh")
}

fn ipc_error(error: impl Into<crate::ClientFailure>) -> Said {
    let failure: crate::ClientFailure = error.into();
    Said::new("没有读到 Runtime 状态", "Could not read Runtime status").with(failure.code)
}

// Read no evidence, and do not turn missing or expired availability into "unbound".
// Runtime a32c9b8d contracts/instance-fact-store.md:324-354.
fn health(client: &RuntimeClient, alias: &str) -> Result<Said, Said> {
    let read = client.instance_fact_snapshot_by_prefix(alias, Some(AVAILABLE)).map_err(ipc_error)?;
    let own = FactScope::Instance { instance_id: alias.to_owned() };
    let record = read.snapshot.records.iter().find(|row| row.key == AVAILABLE && row.scope == own);
    let Some(row) = record else {
        return Ok(Said::new("未报告可用状态", "Availability not reported"));
    };
    if row.is_expired(read.source.sampled_completed_at_unix_ms) {
        return Ok(Said::new("可用状态已过期", "Availability expired"));
    }
    let FactContent::Inline { value: FactValue::Boolean(available) } = &row.content else {
        return Err(bad_config());
    };
    let source = row.source_snapshot_id.as_str();
    let unbound = !*available && row.source_detector == "runtime.device-link" && source == "device_link:unbound";
    let text = if *available {
        Said::new("可用", "Available")
    } else if unbound {
        Said::new("Runtime 报告未绑定", "Runtime reports unbound")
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
    Ok(text)
}

/// IPC only, including for phones with no backend rows (iOS). No discovery on opening the page.
pub fn configured(state_root: &Path, expected: &ScanSource) -> Result<Vec<Target>, Said> {
    let (_, targets, client) = read_config(state_root, expected)?;
    client.verify_current_owner(state_root).map_err(ipc_error)?;
    Ok(targets)
}

fn read_config(
    state_root: &Path, expected: &ScanSource,
) -> Result<(String, Vec<Target>, RuntimeClient), Said> {
    let config = RuntimeClientConfig::new(state_root, RuntimeChannel::Ui, EventActor::Ui, EventSource::Ui)
        .with_io_timeout(acui_model::tuning::get().io_phone());
    let client = crate::runtime_connection(config).map_err(ipc_error)?;
    let owner = RuntimeFacts::of(client.runtime_info());
    if expected.owner != owner {
        return Err(stale());
    }
    let epoch = owner.owner_epoch;
    let status = client.status().map_err(ipc_error)?;
    if code(&status.owner_epoch()) != epoch
        || !status.instances().iter().map(|i| (code(&i.instance_id()), i.instance_alias()))
            .eq(expected.instances.iter().map(|(id, alias, _)| (id.clone(), alias.as_str())))
    {
        return Err(stale());
    }
    let read = client.runtime_fact_snapshot_kept(
        &[CONFIG_PARAMETERS_FACT_PREFIX],
        crate::asks_fact_prefixes().map_err(|_| bad_config())?,
    ).map_err(ipc_error)?;
    if read.config_version != expected.version {
        return Err(stale());
    }
    let mut parameters = BTreeMap::new();
    // A missing instance fact must not make one member of a shared device look
    // independent. Older read-only installations can still have a combined fact.
    let mut reported = BTreeSet::new();
    for record in &read.snapshot.records {
        if record.scope != RuntimeFactScope::Runtime {
            continue;
        }
        if let Some(section) = record.key.strip_prefix(CONFIG_PARAMETERS_FACT_PREFIX) {
            let FactValue::RecordList(rows) = &record.value else { return Err(bad_config()) };
            if let Some(id) = record.key.strip_prefix(CONFIG_INSTANCE_PARAMETERS_FACT_PREFIX) {
                if !rows.is_empty() && !reported.insert(id) {
                    return Err(bad_config());
                }
            }
            for row in rows {
                let Some(FactScalar::String(key)) = row.get("key") else { return Err(bad_config()) };
                let actual = config_parameter_fact_section(key);
                if section == "instance" {
                    reported.insert(actual.strip_prefix("instance.").ok_or_else(bad_config)?);
                } else if actual != section {
                    return Err(bad_config());
                }
                if parameters.insert(key.as_str(), row.get("value")).is_some() {
                    return Err(bad_config());
                }
            }
        }
    }
    let mut targets = Vec::new();
    let mut emulator_groups = BTreeSet::new();
    let mut groups_seen = 0;
    for (instance, (_, _, drives)) in status.instances().iter().zip(&expected.instances) {
        let instance_id = code(&instance.instance_id());
        if !reported.remove(instance_id.as_str()) {
            return Err(bad_config());
        }
        let param = |name: &str| -> Result<Option<&str>, Said> {
            match parameters.get(instance_key(&instance_id, name).as_str()) {
                None => Ok(None),
                Some(Some(FactScalar::String(word))) if !word.is_empty() => Ok(Some(word)),
                _ => Err(bad_config()),
            }
        };
        let group = param(DEVICE_GROUP)?;
        if group != expected.groups.get(&instance_id).map(String::as_str) {
            return Err(stale());
        }
        groups_seen += usize::from(group.is_some());
        match (param(DEVICE_KIND)?, *drives) {
            (Some("handset"), Drives::Phone) => {}
            (Some("emulator") | None, Drives::Emulator) => {
                if let Some(group) = group {
                    emulator_groups.insert(group);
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
        let group = group.map(str::to_owned);
        let alias = instance.instance_alias().to_owned();
        let health = health(&client, &alias)?;
        targets.push(Target {
            epoch: epoch.clone(), instance_id, system, backend, group, alias,
            health, members: Vec::new(),
        });
    }
    // A missing Status entry must not make a shared phone appear to have just one
    // application. The group's membership is the configuration's, not the USB listing's.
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
    if !reported.is_empty() || groups_seen != expected.groups.len() {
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
    Ok((epoch, targets, client))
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
    Said::new("此安装不支持读取手机列表", "This installation does not support listing phones")
}

/// `help devices`: its `command`, for the comparison switch and the ticket asks.
fn list_command(root: &Path) -> Result<Value, Said> {
    let args = lab::words(&["help", "devices"]);
    let reply = lab::lab(root, &args, Duration::from_secs(60), OnTimeout::End)
        .map_err(|_| Said::new("无法核实手机列举功能", "Could not verify phone listing support"))?;
    if !reply.ok() {
        return Err(unsupported());
    }
    reply.member("command").cloned().ok_or_else(unsupported)
}

fn can_compare(command: &Value) -> Result<bool, Said> {
    let params = command["params"].as_array().ok_or_else(unsupported)?;
    if command["name"] != "devices" || command["writes"] != false
        || !params.iter().any(|p| p["name"] == "key_salt_env" && p["form"] == "option")
    {
        return Err(unsupported());
    }
    let mut flags = params.iter().filter(|p| p["name"] == "with_runtime");
    match flags.next() {
        None => Ok(false),
        Some(p) if p["form"] == "switch" && p["type"] == "boolean"
            && p["required"] == false && p["repeat"] == false
            && p["written"] == "--with-runtime" && flags.next().is_none() => Ok(true),
        Some(_) => Err(unsupported()),
    }
}

fn bad_list() -> Said {
    Said::new("手机列表不完整，请重新查找", "The phone list is incomplete. List phones again")
}

/// Only application aliases already returned on the UI's own Status connection may be shown.
fn aliases(row: &Value, targets: &[Target], system: System) -> Result<Vec<String>, Said> {
    let Some(list) = row.get("bound_aliases") else { return Ok(Vec::new()) };
    let mut names = Vec::<String>::new();
    for value in list.as_array().ok_or_else(bad_list)? {
        let alias = value.as_str().ok_or_else(bad_list)?;
        if !targets.iter().any(|t| t.system == system && t.alias == alias) {
            return Err(unknown());
        }
        if names.iter().any(|name| name.as_str() == alias) {
            return Err(bad_list());
        }
        names.push(alias.to_owned());
    }
    Ok(names)
}

fn read_scan(line: &Value, targets: Vec<Target>) -> Result<Listing, Said> {
    let mut warnings = Vec::new();
    if line.get("bindings_unread").is_some() {
        return Err(unknown());
    }
    if line.get("device_keys_unmade").is_some() {
        return Err(Said::new("设备桥未能识别手机", "The device bridge could not identify the phones"));
    }
    let ios_missing = line.get("ios_devices_unlisted").is_some();
    if ios_missing {
        warnings.push(Said::new("没有取得 iOS 手机列表", "The iOS phone list could not be read"));
    }
    let mut phones = Vec::new();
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
        let bound_aliases = aliases(row, &targets, system)?;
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
        // Only the bridge's short model word. In particular no label, name, serial or endpoint.
        let model = row["model"].as_str().filter(|word| {
            system == System::Android && !word.is_empty() && word.len() <= 64
                && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_ .".contains(&b))
        }).map(str::to_owned);
        phones.push(Phone { system, model, state: state.to_owned(), bound_aliases });
    }
    Ok(Listing { targets, phones, warnings, comparison: None, offers: Offers::default(), review: None })
}

/// Exactly one discovery. The ordinary read uses a fresh salt. The comparison
/// requires the installation's own salt and accepts no caller-supplied one.
/// `ask` a ticket too (G1a, G1b) only when every gate of `binding` holds.
pub fn list(
    root: &Path, state_root: &Path, expected: &ScanSource, ask: &Ask, still_requested: impl Fn() -> bool,
) -> Result<Listing, Said> {
    let _operation = OPERATION.try_lock().map_err(|_| busy())?;
    read_usb(root, state_root, expected, ask, &still_requested).map(|(scan, _)| scan)
}

/// [`list`] with [`OPERATION`] held by the caller. The reply goes back beside the listing for a
/// read-back to compare keys in, and is dropped there.
fn read_usb(
    root: &Path, state_root: &Path, expected: &ScanSource, ask: &Ask, still_requested: &dyn Fn() -> bool,
) -> Result<(Listing, Value), Said> {
    if !still_requested() {
        return Err(Said::new("查询已失效，未列举设备", "The request expired before device discovery"));
    }
    let (epoch, targets, client) = read_config(state_root, expected)?;
    guard(root, state_root)?;
    let help = list_command(root)?;
    let build = if can_compare(&help)? && crate::CONNECTION_GUARD.get().is_some() {
        Some(ConnectedBuild::verify(&client, None)
            .map_err(|_| Said::new("无法核实运行中版本，未查询手机", "Cannot verify the running build. Phones were not queried"))?)
    } else {
        None
    };
    let compare = build.as_ref().is_some_and(|build| build.includes_client(COMPARE_REVISION));
    let offers = binding::offers(compare, &help, build.as_ref());
    binding::may_ask(root, ask, offers)?;
    guard(root, state_root)?;
    client.verify_current_owner(state_root).map_err(ipc_error)?;
    if !still_requested() {
        return Err(Said::new("查询已失效，未列举设备", "The request expired before device discovery"));
    }
    let reply = if compare {
        lab::lab_or_left(root, &binding::list_words(ask), TIMEOUT, OnTimeout::End, OnHeld::Take)
    } else {
        let salt = KeySalt::mint()?;
        let args = lab::words(&["devices", "--key-salt-env", SALT]);
        lab::lab_salted(root, &args, &salt, SALT, TIMEOUT, OnTimeout::End, OnHeld::Take)
    }
    .map_err(|_| Said::new("手机列表读取失败，请重试", "Reading the phone list failed. Please try again"))?;
    let line = if compare { whole_line(&reply.stdout) } else { result_line(&reply) }
        .ok_or_else(bad_list)?;
    if !reply.ok() || line["outcome"]["code"] != "device_list_reported"
        || line["outcome"]["category"] != "success"
    {
        return Err(Said::new("未能列出手机", "Could not list phones").with(reason(&line["outcome"])));
    }
    let mut scan = read_scan(&line, targets)?;
    scan.offers = offers;
    client.verify_current_owner(state_root).map_err(ipc_error)?;
    if compare {
        match comparison::parse(&line, &epoch, &scan.targets, &scan.phones) {
            Ok(checked) => {
                if let Some(build) = build.filter(|_| *ask != Ask::Plain) {
                    match binding::review(&line, ask, &checked, &scan, &epoch, build, root, state_root) {
                        Ok(review) => scan.review = Some(review),
                        Err(why) => scan.warnings.push(why),
                    }
                }
                scan.comparison = Some((epoch, checked));
            }
            Err(why) => scan.warnings.push(why),
        }
    } else {
        scan.warnings.push(Said::new(
            "本次只列出 USB 设备和文件关联，未核对运行中的登记。",
            "This list shows USB devices and file associations only. Active bindings were not checked.",
        ));
    }
    if reply.held || !reply.stderr.trim().is_empty() {
        scan.warnings.push(Said::new("设备桥返回了诊断信息或输出管道仍被占用", "Bridge diagnostics or a pipe held open after the list"));
    }
    Ok((scan, line))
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn even_an_empty_read_needs_the_same_source_and_timely_delivery() {
        let source = ScanSource {
            owner: RuntimeFacts { pid: 1, owner_epoch: "first".into() },
            instances: Vec::new(), groups: BTreeMap::new(), version: Some(7),
        };
        let limit = Duration::from_secs(6);
        let started = ReadTime { at: Instant::now(), unix_ms: 9_000 };
        let done = ReadTime { at: started.at + Duration::from_secs(1), unix_ms: 10_000 };
        let now = ReadTime { at: done.at + Duration::from_secs(1), unix_ms: 11_000 };
        let accepts = |current: Option<&ScanSource>| source.accepts(current, started, done, now, limit);
        assert!(accepts(Some(&source)));
        assert!(!accepts(None));
        let mut changed = source.clone();
        changed.owner.owner_epoch = "next".into();
        assert!(!accepts(Some(&changed)));
        let mut changed = source.clone();
        changed.owner.pid += 1;
        assert!(!accepts(Some(&changed)));
        let mut changed = source.clone();
        changed.version = Some(8);
        assert!(!accepts(Some(&changed)));
        changed.version = None;
        assert!(!accepts(Some(&changed)));
        assert!(changed.accepts(Some(&changed), started, done, now, limit));
        let mut added = source.clone();
        added.instances.push(("one".into(), "alpha".into(), Drives::Emulator));
        assert!(!accepts(Some(&added)));
        let mut grouped = added.clone();
        grouped.groups.insert("one".into(), "pair".into());
        assert!(!added.accepts(Some(&grouped), started, done, now, limit));
        let mut phone = added.clone();
        phone.instances[0].2 = Drives::Phone;
        assert!(!added.accepts(Some(&phone), started, done, now, limit));

        for late in [
            ReadTime { at: started.at + limit, unix_ms: 15_000 },
            ReadTime { unix_ms: 0, ..now },
            ReadTime { unix_ms: 8_999, ..now },
            ReadTime { unix_ms: 90_000, ..now },
        ] {
            assert!(!source.accepts(Some(&source), started, done, late, limit));
            assert!(!source.accepts(Some(&source), started, late, late, limit));
        }
        assert!(!source.accepts(Some(&source), started, now, done, limit));
    }

    #[test]
    fn a_list_command_needs_the_explicit_read_only_comparison_switch() {
        let mut command = json!({"name":"devices", "writes":false, "params":[
            {"name":"key_salt_env", "form":"option"}
        ]});
        assert_eq!(can_compare(&command), Ok(false));
        command["params"].as_array_mut().unwrap().push(json!({
            "name":"with_runtime", "form":"switch", "type":"boolean", "written":"--with-runtime",
            "required":false, "repeat":false
        }));
        assert_eq!(can_compare(&command), Ok(true));
        let mut duplicate = command.clone();
        duplicate["params"].as_array_mut().unwrap().push(command["params"][1].clone());
        assert!(can_compare(&duplicate).is_err());
        command["params"][1]["repeat"] = json!(true);
        assert!(can_compare(&command).is_err());
        command["params"][1]["repeat"] = json!(false);
        command["params"][1]["written"] = json!("--something-else");
        assert!(can_compare(&command).is_err());
        command["params"][1]["written"] = json!("--with-runtime");
        command["writes"] = json!(true);
        assert!(can_compare(&command).is_err());
    }

    #[test]
    fn an_unread_file_or_an_inconsistent_mapping_is_not_an_empty_list() {
        let unread = json!({"bindings_unread":{"why":"state_root_unknown"},"devices":[]});
        assert!(read_scan(&unread, Vec::new()).is_err());
        let old = json!({"devices":[{"transport":"usb","state":"device","bound_aliases":["old"]}]});
        assert!(read_scan(&old, Vec::new()).is_err());
        let partial = json!({"ios_devices_unlisted":{"why":"not_installed"},"devices":[]});
        let listed = read_scan(&partial, Vec::new()).unwrap();
        assert!(listed.rows().is_empty());
        assert!(!listed.warnings().is_empty());
    }

    #[test]
    fn file_associations_do_not_replace_the_running_applications_status() {
        let target = Target {
            alias: "alpha".into(), instance_id: "one".into(), epoch: "first".into(),
            system: System::Ios, members: vec!["alpha".into()], group: None,
            health: Said::new("未绑定", "Unbound"), backend: Said::new("", ""),
        };
        let line = json!({"devices": [
            {"transport":"tcp","state":"device"},
            {"system":"ios","transport":"usb","label":"not a model","bound_aliases":["alpha"]},
            {"transport":"usb","state":"unauthorized"}
        ]});
        let read = read_scan(&line, vec![target]).unwrap();
        assert_eq!(read.rows().len(), 2);
        assert_eq!(read.rows()[0].bound_aliases, ["alpha"]);
        assert_eq!(read.targets()[0].health.en, "Unbound");
        assert_eq!(read.rows()[0].state, "listed");
        assert!(read.rows()[0].model.is_none());
        assert_eq!(read.rows()[1].state, "unauthorized");
    }
}
