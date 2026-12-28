// SPDX-License-Identifier: GPL-3.0-only
//! The root's first `actingd.config.json`. The Runtime 0.12.58 has no command that writes a
//! first configuration or a first instance (`actingctl install config` is not built, and the Lab's
//! `instance add` needs a running Runtime and writes no `application_id`), so the wizard writes
//! it and the Runtime's own `actingd check-config` judges it before it is put in place.
//!
//! Every key against Runtime `apps/actingd/src/config.rs` (the file denies unknown members) and
//! `contracts/runtime-config.md`:
//!
//! - `schema_version` `actingcommand.actingd.config.v1`; `state_root` absolute (the Lab, the
//!   installer and the watchdog refuse a relative one); `bind_host` a loopback address;
//!   `bind_port` 0, the system's choice; `secret_fingerprint_salt` 16 to 1024 bytes, here the
//!   hex of 32 bytes of the operating system's random source, never shown or logged;
//! - `mumu_root` absolute, when known; `standard_packs.root` `packages` (relative to the file's
//!   folder; composer mode requires it); `vision.execution_provider` `cpu` (the vision root is
//!   then `<root>\vision`);
//! - `instances[]`: `alias` (1 to 256 bytes, no control character; the wizard holds it to the
//!   schedule's stricter rule, see `alias`), `instance_id`
//!   (`instance_` and 32 lowercase hex digits, minted here), `instance_index` (the MuMu index;
//!   no `instance_name`, `serial` or `port`), `application_id` (required for a discovery binding:
//!   `application_identity_missing`), `touch_backend` and `capture_backend` (required, never
//!   `auto`), `start_emulator` only when true (discovery bindings only); no `adb_path`: the
//!   root's own `tools\platform-tools\adb.exe` is used;
//! - a phone's instance ([`HandsetInstance`], an Android phone over USB; Runtime
//!   `contracts/device-binding.md`, `apps/actingd/src/config/device_binding.rs`), after the
//!   emulators': `alias` (at most [`HANDSET_ALIAS_LIMIT`] bytes besides the rules above),
//!   `instance_id`, `device` `{"kind": "handset", "transport": "usb"}`, `application_id` (required
//!   for a phone too, `application_identity_missing`; from the game's server, as an emulator's),
//!   `touch_backend` and `capture_backend` written out (a phone's have no default and are never
//!   `auto`: `touch_backend_invalid`, `capture_backend_must_be_explicit`). It has no `serial`,
//!   `host`, `port`, `connect`, `instance_index`, `instance_name` or `nemu_app_index`
//!   (`device_config_invalid`): the phone's serial is only in the state root's private binding
//!   file, which the Lab's `devices bind` writes. No `start_emulator` (a phone has no discovery
//!   key to start), no `adb_path`;
//! - with instances, `policy` in composer mode (no `catalog`): `facts` with one row per alias
//!   (`instance_id` the alias, `server_id`, `game_id`, `host_id` `local`, `available`,
//!   `capability_operation_ids` `["operation.package.run"]`, the entry operation every composed
//!   task names, `preferred_task_ids` `[]`) and `resources.hosts` holding `local`. `available` is
//!   true for an emulator and false for a phone: running tasks on a phone is not decided yet, and
//!   an instance configured false stays unavailable whatever its self-check says, so the policy
//!   never dispatches to it, while its device is still prepared and self-checked and a person's
//!   read-only capture still takes its frame (Runtime `contracts/instance-fact-store.md`, "Device
//!   self-checked instances" and "Backend self-check availability"); the alias set
//!   must equal the configured one (`policy_instance_set_mismatch`). Without instances there is
//!   no `policy`: a control-plane configuration.
//! - `lab_module_authoring` and `lab_module_debugging` are left out (only the installer writes
//!   them).
//! - Workflow #526 standby: an instance, an emulator's or a phone's, given a standby package has
//!   `idle` `{"action": "return_home", "standby_package": <package id>}` ([`STANDBY_ACTION`]): the
//!   package runs wherever the instance would rest at home, which `idle.action`'s default
//!   (`close_app`) never does (Runtime b550c845 `contracts/runtime-config.md:2457-2514`, "The
//!   standby package"; `idle.action` at 1706). One without has no `idle`: none is enabled. The
//!   Runtime refuses a file that names one before `actingd-config` 68.

use serde_json::{json, Value};

use crate::digest::hex;
use crate::text::Said;

pub const CONFIG_FILE: &str = "actingd.config.json";
/// The candidate written before `check-config` passes; renamed into place after.
pub const CONFIG_PART: &str = "actingd.config.json.part";
/// The full configuration, with the instances, while the first start runs without them
/// ([`without_instances`]): checked with the other, kept beside it, and put in place by the
/// Runtime's `config replace` once the first-start pause holds and the Runtime is closed. The
/// wizard deletes nothing, so it stays, the same bytes as the configuration then in place.
pub const FULL_CONFIG: &str = "install-wizard.config.json";
pub const CONFIG_SCHEMA: &str = "actingcommand.actingd.config.v1";
pub const STATE_DIR: &str = "state";
pub const PACKAGES_DIR: &str = "packages";
pub const HOST_ID: &str = "local";
/// The entry operation of every task the composer makes (Runtime `crates/policy/src/compose.rs`).
pub const PACKAGE_RUN: &str = "operation.package.run";
/// An emulator's backends and their pairing are shared with the console (`acui_host::backends`).
pub use acui_host::backends::{backend_problem, CAPTURE_BACKENDS, DEFAULT_BACKEND, TOUCH_BACKENDS};
/// The run's key salt is minted where the salt itself lives (`acui_host::key_salt`).
pub use acui_host::key_salt::mint_salt;
/// The touch and capture backends a phone takes (Runtime `crates/device/src/touch.rs` and
/// `capture.rs`: no Nemu and no DroidCast; `scrcpy` is a phone's alone).
pub const HANDSET_TOUCH_BACKENDS: [&str; 3] = ["adb_shell_input", "maatouch", "minitouch"];
pub const HANDSET_CAPTURE_BACKENDS: [&str; 2] = ["adb", "scrcpy"];
/// The wizard's pair for a phone, the pair of the Runtime's own example
/// (`contracts/device-binding.md`); capture may be `scrcpy` instead.
pub const HANDSET_TOUCH_DEFAULT: &str = "adb_shell_input";
pub const HANDSET_CAPTURE_DEFAULT: &str = "adb";
/// The idle action under which a standby package runs: a rest at home, every time
/// (`runtime-config.md:2466-2469`; `auto` rests only in one tier of its gaps).
pub const STANDBY_ACTION: &str = "return_home";
/// The most bytes a phone's alias may take (Runtime `apps/actingd/src/config/device_binding.rs`,
/// `device_config_invalid`); a game's own limit may be smaller (`alias`).
pub const HANDSET_ALIAS_LIMIT: usize = 248;
/// A phone's `device` member: its kind, and USB, the one way a phone is reached today (`tcp` is
/// refused).
pub const HANDSET_KIND: &str = "handset";
pub const HANDSET_TRANSPORT: &str = "usb";

/// One instance of the configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigInstance {
    pub alias: String,
    pub instance_id: String,
    pub instance_index: u16,
    pub application_id: String,
    pub game: String,
    pub server: String,
    pub touch_backend: String,
    pub capture_backend: String,
    pub start_emulator: bool,
    /// The package it rests by in place of its game's return-home package ([`STANDBY_ACTION`]).
    pub standby_package: Option<String>,
}

/// One phone's instance of the configuration (see the module's description): the phone itself
/// is named by no key here; the Lab's `devices bind` ties the alias to it in the state root's
/// private file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandsetInstance {
    pub alias: String,
    pub instance_id: String,
    pub application_id: String,
    pub game: String,
    pub server: String,
    pub touch_backend: String,
    pub capture_backend: String,
    /// The package it rests by in place of its game's return-home package ([`STANDBY_ACTION`]).
    pub standby_package: Option<String>,
}

/// Everything the configuration is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigInput {
    /// `<root>\state`, absolute.
    pub state_root: String,
    pub salt: String,
    pub mumu_root: Option<String>,
    pub instances: Vec<ConfigInstance>,
}

/// The configuration document (see the module's description).
pub fn build(input: &ConfigInput) -> Value {
    build_with_handsets(input, &[])
}

/// [`build`] with `handsets`' instances after the emulators', each one more alias of the policy
/// as an emulator's is.
pub fn build_with_handsets(input: &ConfigInput, handsets: &[HandsetInstance]) -> Value {
    let mut entries: Vec<Value> = input.instances.iter().map(instance_entry).collect();
    entries.extend(handsets.iter().map(handset_entry));
    // Each alias with its server, its game and whether the policy may dispatch to it (a phone's
    // may not: see the module's description), in the order of the entries.
    let named: Vec<(&str, &str, &str, bool)> = input
        .instances
        .iter()
        .map(|instance| (instance.alias.as_str(), instance.server.as_str(), instance.game.as_str(), true))
        .chain(handsets.iter().map(|handset| {
            (handset.alias.as_str(), handset.server.as_str(), handset.game.as_str(), false)
        }))
        .collect();
    let mut document = json!({
        "schema_version": CONFIG_SCHEMA,
        "state_root": input.state_root,
        "bind_host": "127.0.0.1",
        "bind_port": 0,
        "secret_fingerprint_salt": input.salt,
        "standard_packs": { "root": PACKAGES_DIR },
        "vision": { "execution_provider": "cpu" },
        "instances": entries,
    });
    if let Some(root) = &input.mumu_root {
        document["mumu_root"] = json!(root);
    }
    if !named.is_empty() {
        let facts: Vec<Value> = named
            .iter()
            .map(|(alias, server, game, available)| {
                json!({
                    "instance_id": alias,
                    "server_id": server,
                    "game_id": game,
                    "host_id": HOST_ID,
                    "available": available,
                    "capability_operation_ids": [PACKAGE_RUN],
                    "preferred_task_ids": [],
                })
            })
            .collect();
        document["policy"] = json!({
            "facts": {
                "ledger_position": 0,
                "fact_snapshot_id": "install",
                "facts": [],
                "outcomes": [],
                "tasks": [],
                "instances": facts,
            },
            "resources": {
                "pools": [],
                "hosts": [{
                    "host_id": HOST_ID,
                    "cpu_available_milli": 1000,
                    "gpu_available_milli": 1000,
                    "io_available_milli": 1000,
                }],
            },
        });
    }
    document
}

fn instance_entry(instance: &ConfigInstance) -> Value {
    let mut entry = json!({
        "alias": instance.alias,
        "instance_id": instance.instance_id,
        "instance_index": instance.instance_index,
        "application_id": instance.application_id,
        "touch_backend": instance.touch_backend,
        "capture_backend": instance.capture_backend,
    });
    if instance.start_emulator {
        entry["start_emulator"] = json!(true);
    }
    with_standby(&mut entry, instance.standby_package.as_deref());
    entry
}

fn handset_entry(handset: &HandsetInstance) -> Value {
    let mut entry = json!({
        "alias": handset.alias,
        "instance_id": handset.instance_id,
        "device": { "kind": HANDSET_KIND, "transport": HANDSET_TRANSPORT },
        "application_id": handset.application_id,
        "touch_backend": handset.touch_backend,
        "capture_backend": handset.capture_backend,
    });
    with_standby(&mut entry, handset.standby_package.as_deref());
    entry
}

/// An instance's `idle` with its standby package: rest at home, by that package (see the module's
/// description); nothing without one.
fn with_standby(entry: &mut Value, package: Option<&str>) {
    if let Some(package) = package {
        entry["idle"] = json!({ "action": STANDBY_ACTION, "standby_package": package });
    }
}

/// The document as the file holds it: pretty JSON, one line end at the end, no byte-order mark.
pub fn render(document: &Value) -> String {
    let mut text = serde_json::to_string_pretty(document).expect("a JSON value always renders");
    text.push('\n');
    text
}

/// `document` with `mumu_root` set to `root`.
pub fn with_mumu_root(document: &Value, root: &str) -> Value {
    let mut document = document.clone();
    document["mumu_root"] = json!(root);
    document
}

/// `document` without its instances and the policy that names them: the configuration the first
/// start runs with, everything else as it is (the same salt, state root, MuMu folder, packages
/// and vision), so that no instance exists before the first-start pause holds.
pub fn without_instances(document: &Value) -> Value {
    let mut document = document.clone();
    document["instances"] = json!([]);
    if let Some(members) = document.as_object_mut() {
        members.remove("policy");
    }
    document
}

/// A new `instance_<32 lowercase hex>` from 16 random bytes.
pub fn mint_instance_id() -> Result<String, Said> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| Said::new("取不到系统随机数", "the system random source failed").with(error))?;
    Ok(format!("instance_{}", hex(&bytes)))
}

/// Whether `text` is an instance id (Runtime `crates/actingcommand-contract/src/event/ids.rs`).
pub fn is_instance_id(text: &str) -> bool {
    text.strip_prefix("instance_").is_some_and(|digits| {
        digits.len() == 32 && digits.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// What is wrong with a phone's backend pair, or `None`: each one a phone takes, named outright
/// (never `auto`).
pub fn handset_backend_problem(touch: &str, capture: &str) -> Option<Said> {
    if !HANDSET_TOUCH_BACKENDS.contains(&touch) {
        return Some(Said::new("手机用不了这个触控后端", "the touch backend is not one a phone takes").with(touch));
    }
    if !HANDSET_CAPTURE_BACKENDS.contains(&capture) {
        return Some(Said::new("手机用不了这个截图后端", "the capture backend is not one a phone takes").with(capture));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(alias: &str, index: u16, server: &str) -> ConfigInstance {
        ConfigInstance {
            alias: alias.to_owned(),
            instance_id: format!("instance_{}", "0".repeat(31) + &index.to_string()),
            instance_index: index,
            application_id: format!("com.example.{server}"),
            game: "azurlane".to_owned(),
            server: server.to_owned(),
            touch_backend: DEFAULT_BACKEND.to_owned(),
            capture_backend: DEFAULT_BACKEND.to_owned(),
            start_emulator: index == 5,
            standby_package: None,
        }
    }

    fn input(instances: Vec<ConfigInstance>, mumu_root: Option<&str>) -> ConfigInput {
        ConfigInput {
            state_root: "X:\\ActingCommand\\state".to_owned(),
            salt: "ab".repeat(32),
            mumu_root: mumu_root.map(str::to_owned),
            instances,
        }
    }

    #[test]
    fn two_instances_make_the_shape_of_the_runtimes_minimal_configuration() {
        let document = build(&input(
            vec![instance("azurlane-5", 5, "cn"), instance("azurlane-6", 6, "jp")],
            Some("C:\\Program Files\\Netease\\MuMuPlayer"),
        ));
        assert_eq!(document["schema_version"], CONFIG_SCHEMA);
        assert_eq!(document["state_root"], "X:\\ActingCommand\\state");
        assert_eq!(document["bind_host"], "127.0.0.1");
        assert_eq!(document["bind_port"], 0);
        assert_eq!(document["secret_fingerprint_salt"].as_str().unwrap().len(), 64);
        assert_eq!(document["mumu_root"], "C:\\Program Files\\Netease\\MuMuPlayer");
        assert_eq!(document["standard_packs"], json!({"root": "packages"}));
        assert_eq!(document["vision"], json!({"execution_provider": "cpu"}));
        let entries = document["instances"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0],
            json!({
                "alias": "azurlane-5",
                "instance_id": format!("instance_{}5", "0".repeat(31)),
                "instance_index": 5,
                "application_id": "com.example.cn",
                "touch_backend": "nemu_ipc",
                "capture_backend": "nemu_ipc",
                "start_emulator": true,
            })
        );
        assert_eq!(entries[1].get("start_emulator"), None);
        for entry in entries {
            for absent in ["instance_name", "serial", "port", "adb_path", "host", "resource_package"] {
                assert_eq!(entry.get(absent), None, "{absent}");
            }
        }
        // The policy's alias set equals the configured one, each on the one host.
        let facts = &document["policy"]["facts"];
        assert_eq!(facts["ledger_position"], 0);
        let rows = facts["instances"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[1],
            json!({
                "instance_id": "azurlane-6",
                "server_id": "jp",
                "game_id": "azurlane",
                "host_id": "local",
                "available": true,
                "capability_operation_ids": ["operation.package.run"],
                "preferred_task_ids": [],
            })
        );
        assert_eq!(document["policy"]["resources"]["hosts"][0]["host_id"], "local");
        assert_eq!(document["policy"].get("catalog"), None);
        for absent in ["lab_module_authoring", "lab_module_debugging"] {
            assert_eq!(document.get(absent), None);
        }
    }

    #[test]
    fn no_instance_is_a_control_plane_without_policy() {
        let document = build(&input(Vec::new(), None));
        assert_eq!(document["instances"], json!([]));
        assert_eq!(document.get("policy"), None);
        assert_eq!(document.get("mumu_root"), None);
        let pinned = with_mumu_root(&document, "C:\\MuMu");
        assert_eq!(pinned["mumu_root"], "C:\\MuMu");
        let text = render(&pinned);
        assert!(text.ends_with("}\n") && !text.starts_with('\u{feff}'));
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), pinned);
    }

    #[test]
    fn the_first_start_runs_the_same_configuration_without_its_instances() {
        let mumu = Some("C:\\MuMu");
        let full = build(&input(vec![instance("azurlane-5", 5, "cn"), instance("azurlane-6", 6, "jp")], mumu));
        let start = without_instances(&full);
        // What a configuration without instances is: the control plane, nothing else changed.
        assert_eq!(start, build(&input(Vec::new(), mumu)));
        assert_eq!(start["instances"], json!([]));
        assert_eq!(start.get("policy"), None);
        for kept in ["schema_version", "state_root", "bind_host", "bind_port", "secret_fingerprint_salt", "mumu_root", "standard_packs", "vision"] {
            assert_eq!(start[kept], full[kept], "{kept}");
        }
        // The full one is left as it was.
        assert_eq!(full["instances"].as_array().map(Vec::len), Some(2));
        assert!(full.get("policy").is_some());
        // A document already without instances stays as it is.
        assert_eq!(without_instances(&start), start);
    }

    #[test]
    fn identifiers_and_backends_follow_the_runtimes_rules() {
        assert!(is_instance_id("instance_0123456789abcdef0123456789abcdef"));
        assert!(!is_instance_id("instance_0123456789ABCDEF0123456789abcdef"));
        assert!(!is_instance_id("instance_0123"));
        assert!(!is_instance_id("0123456789abcdef0123456789abcdef"));
        assert_eq!(backend_problem("nemu_ipc", "nemu_ipc"), None);
        assert_eq!(backend_problem("maatouch", "adb"), None);
        assert!(backend_problem("nemu_ipc", "adb").is_some());
        assert!(backend_problem("auto", "nemu_ipc").is_some());
        assert!(backend_problem("adb_shell_input", "scrcpy").is_some());
    }

    #[test]
    fn a_phone_is_a_usb_handset_with_its_backends_written_out() {
        let phone = HandsetInstance {
            alias: "azurlane-phone".to_owned(),
            instance_id: format!("instance_{}9", "0".repeat(31)),
            application_id: "com.example.cn".to_owned(),
            game: "azurlane".to_owned(),
            server: "cn".to_owned(),
            touch_backend: HANDSET_TOUCH_DEFAULT.to_owned(),
            capture_backend: HANDSET_CAPTURE_DEFAULT.to_owned(),
            standby_package: None,
        };
        let emulators = input(vec![instance("azurlane-5", 5, "cn")], Some("C:\\MuMu"));
        let document = build_with_handsets(&emulators, std::slice::from_ref(&phone));
        let entries = document["instances"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        // The emulator's entry is as it is without a phone; the phone's comes after it.
        assert_eq!(entries[0], build(&emulators)["instances"][0]);
        assert_eq!(
            entries[1],
            json!({
                "alias": "azurlane-phone",
                "instance_id": format!("instance_{}9", "0".repeat(31)),
                "device": {"kind": "handset", "transport": "usb"},
                "application_id": "com.example.cn",
                "touch_backend": "adb_shell_input",
                "capture_backend": "adb",
            })
        );
        for absent in [
            "serial", "host", "port", "connect", "instance_index", "instance_name", "nemu_app_index", "start_emulator", "adb_path",
        ] {
            assert_eq!(entries[1].get(absent), None, "{absent}");
        }
        // The policy names the phone's alias as one more instance, one it never dispatches to;
        // the emulator's row stays available.
        let rows = document["policy"]["facts"]["instances"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["available"], true);
        assert_eq!(
            rows[1],
            json!({
                "instance_id": "azurlane-phone",
                "server_id": "cn",
                "game_id": "azurlane",
                "host_id": "local",
                "available": false,
                "capability_operation_ids": ["operation.package.run"],
                "preferred_task_ids": [],
            })
        );
        // No phone: the document of `build`. A phone alone still has its policy, and the first
        // start's configuration has no phone either.
        assert_eq!(build_with_handsets(&emulators, &[]), build(&emulators));
        let alone = build_with_handsets(&input(Vec::new(), None), std::slice::from_ref(&phone));
        assert_eq!(alone["instances"].as_array().map(Vec::len), Some(1));
        assert_eq!(alone["policy"]["facts"]["instances"][0]["instance_id"], "azurlane-phone");
        assert_eq!(without_instances(&alone), build(&input(Vec::new(), None)));
    }

    #[test]
    fn a_standby_package_rests_the_instance_at_home_by_that_package() {
        let mut resting = instance("azurlane-5", 5, "cn");
        resting.standby_package = Some("azurlane.standby.dock".to_owned());
        let plain = instance("azurlane-6", 6, "cn");
        let phone = HandsetInstance {
            alias: "azurlane-phone".to_owned(),
            instance_id: format!("instance_{}9", "0".repeat(31)),
            application_id: "com.example.cn".to_owned(),
            game: "azurlane".to_owned(),
            server: "cn".to_owned(),
            touch_backend: HANDSET_TOUCH_DEFAULT.to_owned(),
            capture_backend: HANDSET_CAPTURE_DEFAULT.to_owned(),
            standby_package: Some("azurlane.standby.phone".to_owned()),
        };
        let document = build_with_handsets(&input(vec![resting, plain], None), std::slice::from_ref(&phone));
        let entries = document["instances"].as_array().unwrap();
        assert_eq!(entries[0]["idle"], json!({"action": "return_home", "standby_package": "azurlane.standby.dock"}));
        // None chosen: no `idle` at all, the Runtime's own default.
        assert_eq!(entries[1].get("idle"), None);
        assert_eq!(entries[2]["idle"], json!({"action": STANDBY_ACTION, "standby_package": "azurlane.standby.phone"}));
        // Everything else of the entry as it was.
        assert_eq!(entries[0]["start_emulator"], true);
        assert_eq!(entries[2]["device"], json!({"kind": "handset", "transport": "usb"}));
    }
}
