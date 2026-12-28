// SPDX-License-Identifier: GPL-3.0-only
//! The install plan (`actingcommand.install-wizard-plan.v1`): what the person chose on the
//! window's pages — the games, each instance with its alias, game, server and backends, each
//! phone's instance likewise (`handsets`), and the options. The window builds one;
//! `acsetup install --plan <file>` reads one. Members a later wizard adds are read past.
//!
//! A plan file holds no phone ([`parse_plan`]): the Lab names a phone by a device handle that
//! holds only for the adb session that listed it (a replug or an adb server restart changes it:
//! Runtime `contracts/device-binding.md`), so a handle written into a file is stale by the time
//! the file is read; and the device key the window names it by is made under the run's own key
//! salt, which no file holds and no later run has. Phones are the window's alone, which lists
//! them and installs them in one run.
//!
//! The external runners (`runners`, External runners L1 to L3) are a file's as well as the
//! window's: each is an application of the plan, by its alias, and the program's own folder (MAA's
//! folder), a full path on this machine that holds until the person moves the program. One copy
//! serves one application, so two applications never name one folder, nor one inside another's
//! ([`same_copy`]). The install places the host the install set carries for the application's game
//! and registers the folder for that application (`crate::runners`). The program is placed by the
//! person; nothing is downloaded.
//!
//! Each application may name a standby package (`standby_package`, Workflow #526 standby): the
//! package it rests by in place of its game's return-home package (`config`); none, not enabled.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::alias::{alias_problem, MAX_ALIAS_BYTES};
use crate::apps::Game;
use crate::config::{
    backend_problem, handset_backend_problem, DEFAULT_BACKEND, HANDSET_ALIAS_LIMIT, HANDSET_CAPTURE_DEFAULT,
    HANDSET_KIND, HANDSET_TOUCH_DEFAULT,
};
use crate::text::{Lang, Said};
use crate::winpath::{drive_absolute, network_or_device};

pub const PLAN_SCHEMA: &str = "actingcommand.install-wizard-plan.v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub schema_version: String,
    /// `zh` or `en`: the wizard's language, which the console's settings file starts with.
    pub language: String,
    /// The games to install, by folder name.
    pub games: Vec<String>,
    /// The MuMu install root, when the person or the discovery named one; else the Runtime's
    /// own resolution (`check-config`'s `mumu_root`) is pinned.
    #[serde(default)]
    pub mumu_root: Option<String>,
    #[serde(default)]
    pub instances: Vec<PlanInstance>,
    /// The phones' instances: the window's alone, never a file's ([`parse_plan`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handsets: Vec<PlanHandset>,
    /// The external programs the install registers for applications of the plan, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runners: Vec<PlanRunner>,
    #[serde(default)]
    pub options: PlanOptions,
}

/// An external program the install registers for one application (External runners L1 to L3;
/// `crate::runners`): the application's alias (`instance`, an emulator's or a phone's of this plan)
/// and the program's own folder (`home`, MAA's folder), a full path. What the folder holds is the
/// Lab's to say, by the host placed in the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRunner {
    pub instance: String,
    pub home: String,
}

/// The most bytes of a standby package's id (Runtime b550c845 `contracts/runtime-config.md:2464`).
pub const STANDBY_PACKAGE_BYTES: usize = 128;

/// Why `id` cannot be a standby package's id: none to 128 bytes, or a path (`/`, `\` or `:` in it),
/// which the Runtime refuses `out_of_range` (`runtime-config.md:2464`). Whether the game root
/// registers it, and whether it may be one, is the Runtime's to say.
pub fn standby_problem(id: &str) -> Option<Said> {
    if id.is_empty() || id.len() > STANDBY_PACKAGE_BYTES || id.contains(['/', '\\', ':']) || id.trim() != id {
        return Some(
            Said::new("待机包要写包的 id（1 到 128 个字节，不是路径）", "a standby package is named by its package id (1 to 128 bytes, no path)")
                .with(id),
        );
    }
    None
}

/// A folder as two folders are compared for one copy: `\` for `/`, a `\\?\` taken off, no `\` at the
/// end, in lowercase (Windows names folders without regard to case).
fn folder_key(path: &str) -> String {
    let plain = path.trim().replace('/', "\\");
    let plain = plain.strip_prefix(r"\\?\").unwrap_or(&plain);
    plain.trim_end_matches('\\').to_lowercase()
}

/// Whether the folders `one` and `other` are one copy of a program by their names: the same
/// folder, or one inside the other (the Runtime compares them so too, and by the disk as well,
/// `install-cli.md:2922-2932`).
pub fn same_copy(one: &str, other: &str) -> bool {
    let (one, other) = (folder_key(one), folder_key(other));
    let inside = |inner: &str, outer: &str| inner.len() > outer.len() && inner.starts_with(outer) && inner[outer.len()..].starts_with('\\');
    one == other || inside(&one, &other) || inside(&other, &one)
}

/// What a folder two applications name is refused with, before anything is written: one copy of a
/// program serves one application, as the Runtime refuses a second (`runner_home_in_use`, "put a copy
/// of the program in another folder and name that one", `lab-operations.json:4524`).
pub fn copy_taken(first: &str, second: &str, home: &str) -> Said {
    Said::new(
        format!("「{first}」和「{second}」选了同一份 MAA（同一个文件夹，或一个在另一个里面）：一份只能给一个应用用。给「{second}」另放一份 MAA 到别的文件夹，再选那个文件夹。"),
        format!("\"{first}\" and \"{second}\" name one copy of MAA (the same folder, or one inside the other): one copy serves one application. Put another copy of MAA in another folder for \"{second}\" and name that one."),
    )
    .with(home)
}

/// A phone's instance (an Android phone over USB, `config::HandsetInstance`): its alias, game,
/// server and backends, a phone's own (`adb_shell_input` and `adb` unless chosen otherwise). The
/// phone it stands for is the one the window's device list showed in the same run, named by its
/// `device_key` there (`devices`: the keyed digest of its serial under the run's key salt), by
/// which the install's bind finds it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanHandset {
    pub alias: String,
    pub game: String,
    pub server: String,
    #[serde(default = "handset_touch")]
    pub touch_backend: String,
    #[serde(default = "handset_capture")]
    pub capture_backend: String,
    #[serde(default)]
    pub device_key: String,
    /// The package it rests by in place of its game's return-home package; none, not enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standby_package: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanInstance {
    /// The MuMu instance index (`MuMuManager info -v all`).
    pub index: u16,
    pub alias: String,
    pub game: String,
    pub server: String,
    #[serde(default = "default_backend")]
    pub touch_backend: String,
    #[serde(default = "default_backend")]
    pub capture_backend: String,
    /// The Runtime starts this emulator when it is stopped at the Runtime's start.
    #[serde(default)]
    pub start_emulator: bool,
    /// The person confirmed taking an instance another ActingCommand on this machine uses.
    #[serde(default)]
    pub confirmed_in_use: bool,
    /// The package it rests by in place of its game's return-home package; none, not enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standby_package: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanOptions {
    #[serde(default = "yes")]
    pub desktop_shortcut: bool,
    #[serde(default = "yes")]
    pub start_menu_shortcut: bool,
    /// The watchdog's scheduled task (start at logon and after a crash); off by default.
    #[serde(default)]
    pub watchdog: bool,
    #[serde(default = "yes")]
    pub start_after_install: bool,
    /// The first start's global pause, which the console lifts ("put all on duty").
    #[serde(default = "yes")]
    pub pause_first_start: bool,
    /// The developer declaration (the owner's words 「我是开发者／我知道我在做什么」), off by
    /// default, so a plan written before it reads as not declared: declared, the console's
    /// settings file says `developer = "yes"` (`console::settings_text`) and the console shows
    /// the switches only a developer should see. It needs no rule.
    #[serde(default)]
    pub developer: bool,
    /// An agent harness is installed, to make resources and goals with it (the options page's
    /// 「已装智能体 harness（要用它做资源和目标）」), off by default, so a plan written before it
    /// reads as not installed: ticked, the console's settings file says `agent_harness = "yes"`
    /// (`console::settings_text`). With [`PlanOptions::developer`] it decides whether the Lab's
    /// entries are laid ([`lab_entries`]). It needs no rule.
    #[serde(default)]
    pub agent_harness: bool,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            desktop_shortcut: true,
            start_menu_shortcut: true,
            watchdog: false,
            start_after_install: true,
            pause_first_start: true,
            developer: false,
            agent_harness: false,
        }
    }
}

/// Whether the install lays the Lab's entries for agents and for people who use the Lab directly
/// (`lab_entry`): when either box of the two is ticked, the developer declaration or the agent
/// harness. Neither ticked, it leaves the Tools' MCP programs out and hands the root over with
/// `adopt --mcp false`, and neither the wizard nor the console shows how to use the Lab directly.
pub fn lab_entries(options: &PlanOptions) -> bool {
    options.developer || options.agent_harness
}

fn yes() -> bool {
    true
}

fn default_backend() -> String {
    DEFAULT_BACKEND.to_owned()
}

fn handset_touch() -> String {
    HANDSET_TOUCH_DEFAULT.to_owned()
}

fn handset_capture() -> String {
    HANDSET_CAPTURE_DEFAULT.to_owned()
}

impl Plan {
    pub fn lang(&self) -> Lang {
        Lang::from_wire(&self.language).unwrap_or(Lang::Zh)
    }
}

/// Whether a plan file's JSON names a phone: a `handsets` entry, or an instance whose `device`
/// is a phone's as the configuration writes it (`{"kind": "handset"}`).
fn names_a_phone(document: &Value) -> bool {
    document["handsets"].as_array().is_some_and(|handsets| !handsets.is_empty())
        || document["instances"]
            .as_array()
            .is_some_and(|instances| instances.iter().any(|instance| instance["device"]["kind"] == HANDSET_KIND))
}

/// The plan file in `bytes` (a UTF-8 byte-order mark allowed), as JSON; its rules are
/// [`plan_problems`]. A file that names a phone is refused before anything else: see the
/// module's description.
pub fn parse_plan(bytes: &[u8]) -> Result<Plan, Said> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if serde_json::from_slice::<Value>(bytes).is_ok_and(|document| names_a_phone(&document)) {
        return Err(Said::new(
            "计划文件里不能写手机实例：手机要用向导这一次运行自己的密钥盐算出的设备键来指认，这个盐不在任何文件里，所以从命令行安装不装手机",
            "a plan file cannot hold a phone's instance: a phone is named by the device key made under the key salt of the wizard's own run, which is in no file, so an install from the command line installs no phone",
        ));
    }
    serde_json::from_slice(bytes)
        .map_err(|error| Said::new("计划文件读不懂", "the plan file does not parse").with(error))
}

/// Every rule of a plan against the games of the install set: the schema and language; each
/// game in the set and chosen once; each instance once by index and by alias (aliases compared
/// as the Runtime compares them, byte for byte), its alias valid for its game (`alias`: no
/// whitespace, no leading `-`, within the game's alias limit), its game chosen, its server one
/// of the game's, its backends a valid pair; each phone's instance by the same rules, its alias within
/// [`HANDSET_ALIAS_LIMIT`] bytes too and once among every instance's, its backends a phone's,
/// its phone named by a device key and no phone taken twice (one device drives one instance,
/// Runtime `contracts/device-binding.md`, "The private binding file");
/// each standby package an id of its form ([`standby_problem`]); each external program for one
/// application of the plan, its folder a full path, no copy named twice ([`runner_problems`]);
/// with instances, the first-start pause only together with the wizard's start, which alone can
/// set it (a first start with the instances and without the pause the options page promised is
/// never possible). The watchdog needs no rule: it never
/// starts a root that never started (Runtime `contracts/runtime-watchdog.md`, "Decision", row
/// 3), so with the wizard's start left out the root stays down until a person starts it.
pub fn plan_problems(plan: &Plan, games: &[Game]) -> Vec<Said> {
    let mut problems = Vec::new();
    if plan.schema_version != PLAN_SCHEMA {
        problems.push(
            Said::new("计划文件的格式版本不对", "the plan is not actingcommand.install-wizard-plan.v1")
                .with(&plan.schema_version),
        );
    }
    if Lang::from_wire(&plan.language).is_none() {
        problems.push(Said::new("语言只能是 zh 或 en", "the language is zh or en").with(&plan.language));
    }
    let mut chosen = BTreeSet::new();
    for game in &plan.games {
        if !games.iter().any(|known| known.game == *game) {
            problems.push(Said::new("安装集里没有这个游戏", "the install set has no such game").with(game));
        } else if !chosen.insert(game.as_str()) {
            problems.push(Said::new("游戏选了两次", "the game is chosen twice").with(game));
        }
    }
    let mut indexes = BTreeSet::new();
    let mut aliases = BTreeSet::new();
    for instance in &plan.instances {
        let named = format!("#{} {}", instance.index, instance.alias);
        if !indexes.insert(instance.index) {
            problems.push(Said::new("同一台模拟器选了两次", "one emulator is chosen twice").with(&named));
        }
        let limit = games
            .iter()
            .find(|known| known.game == instance.game)
            .map_or(MAX_ALIAS_BYTES, |game| game.alias_limit);
        if let Some(problem) = alias_problem(&instance.alias, limit) {
            problems.push(problem.with(format!("#{}", instance.index)));
        } else if !aliases.insert(instance.alias.as_str()) {
            problems.push(
                Said::new("有两个应用用了同一个名字，请改成不同的", "Two applications have the same name; give them different names")
                    .with(&named),
            );
        }
        if !chosen.contains(instance.game.as_str()) {
            problems.push(
                Said::new("实例的游戏没有勾选安装", "the instance's game is not among the games installed")
                    .with(format!("{named}: {}", instance.game)),
            );
        } else if let Some(game) = games.iter().find(|known| known.game == instance.game) {
            if game.server(&instance.server).is_none() {
                problems.push(
                    Said::new("这个游戏没有这个区服", "the game has no such server")
                        .with(format!("{named}: {}", instance.server)),
                );
            }
        }
        if let Some(problem) = backend_problem(&instance.touch_backend, &instance.capture_backend) {
            problems.push(problem.with(&named));
        }
    }
    let mut phones = BTreeSet::new();
    for handset in &plan.handsets {
        let named = format!("{HANDSET_KIND} {}", handset.alias);
        if handset.device_key.is_empty() {
            problems.push(
                Said::new("手机实例没有对应的手机（缺设备键），绑不上", "a phone's instance names no phone (no device key), so it cannot be bound")
                    .with(&named),
            );
        } else if !phones.insert(handset.device_key.as_str()) {
            problems.push(Said::new("同一部手机选了两次", "one phone is chosen twice").with(&named));
        }
        let limit = games
            .iter()
            .find(|known| known.game == handset.game)
            .map_or(MAX_ALIAS_BYTES, |game| game.alias_limit)
            .min(HANDSET_ALIAS_LIMIT);
        if let Some(problem) = alias_problem(&handset.alias, limit) {
            problems.push(problem.with(HANDSET_KIND));
        } else if !aliases.insert(handset.alias.as_str()) {
            problems.push(
                Said::new("有两个实例用了同一个名字，请改成不同的", "Two instances have the same name; give them different names")
                    .with(&named),
            );
        }
        if !chosen.contains(handset.game.as_str()) {
            problems.push(
                Said::new("实例的游戏没有勾选安装", "the instance's game is not among the games installed")
                    .with(format!("{named}: {}", handset.game)),
            );
        } else if let Some(game) = games.iter().find(|known| known.game == handset.game) {
            if game.server(&handset.server).is_none() {
                problems.push(
                    Said::new("这个游戏没有这个区服", "the game has no such server")
                        .with(format!("{named}: {}", handset.server)),
                );
            }
        }
        if let Some(problem) = handset_backend_problem(&handset.touch_backend, &handset.capture_backend) {
            problems.push(problem.with(&named));
        }
    }
    // Each standby package an id of its form; whether the game root registers it is the Runtime's.
    let standby = plan
        .instances
        .iter()
        .map(|instance| (instance.alias.as_str(), instance.standby_package.as_deref()))
        .chain(plan.handsets.iter().map(|handset| (handset.alias.as_str(), handset.standby_package.as_deref())));
    for (alias, package) in standby {
        if let Some(problem) = package.and_then(standby_problem) {
            problems.push(problem.with(alias));
        }
    }
    problems.extend(runner_problems(plan));
    let instances = !plan.instances.is_empty() || !plan.handsets.is_empty();
    if instances && plan.options.pause_first_start && !plan.options.start_after_install {
        problems.push(Said::new(
            "要首次先暂停，就得勾「装完就启动」：只有向导启动了 ActingCommand 才能挂上暂停；不想启动，就不勾首次暂停（那样第一次启动时实例会直接开始执勤）",
            "The first-start pause needs \"start after install\": only a Runtime the wizard started takes the pause. Not to start it, leave the pause out too (the instances then go on duty at the first start)",
        ));
    }
    problems
}

/// The rules of the plan's external programs: each for an application of the plan, by its alias,
/// and one at most for each; each folder a full path, as the Lab takes `--home`; and no two
/// applications naming one copy ([`same_copy`], [`copy_taken`]), said before anything is written.
pub fn runner_problems(plan: &Plan) -> Vec<Said> {
    let mut problems = Vec::new();
    let aliases: BTreeSet<&str> = plan
        .instances
        .iter()
        .map(|instance| instance.alias.as_str())
        .chain(plan.handsets.iter().map(|handset| handset.alias.as_str()))
        .collect();
    let mut given = BTreeSet::new();
    for (at, runner) in plan.runners.iter().enumerate() {
        let named = format!("{}: {}", runner.instance, runner.home);
        if !aliases.contains(runner.instance.as_str()) {
            problems.push(
                Said::new("外部程序要接给计划里的一个应用，计划里没有这个应用", "an external program is given to an application of the plan, and the plan has no such application")
                    .with(&named),
            );
        } else if !given.insert(runner.instance.as_str()) {
            problems.push(
                Said::new("一个应用只能接一个外部程序的文件夹", "an application is given one external program's folder at most").with(&named),
            );
        }
        if !full_path(&runner.home) {
            problems.push(
                Said::new("外部程序的文件夹要写完整路径", "an external program's folder is named by its full path").with(&named),
            );
        }
        if let Some(first) = plan.runners[..at].iter().find(|earlier| same_copy(&earlier.home, &runner.home)) {
            problems.push(copy_taken(&first.instance, &runner.instance, &runner.home));
        }
    }
    problems
}

/// Whether `text` is a full path on Windows: `X:\…` (or `X:/…`), or a network or device path.
fn full_path(text: &str) -> bool {
    drive_absolute(text) || network_or_device(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::Server;

    fn games() -> Vec<Game> {
        vec![Game {
            game: "azurlane".into(),
            label: "碧蓝航线".into(),
            servers: vec![
                Server { server: "cn".into(), label: "国服".into(), application_id: "com.bilibili.azurlane".into() },
                Server { server: "jp".into(), label: "日服".into(), application_id: "com.YoStarJP.AzurLane".into() },
            ],
            // A schedule whose longest id is 115 bytes leaves 12 for an alias.
            alias_limit: crate::alias::alias_limit(115),
        }]
    }

    fn plan(text: &str) -> Plan {
        parse_plan(text.as_bytes()).expect("a plan")
    }

    const GOOD: &str = r#"{
        "schema_version": "actingcommand.install-wizard-plan.v1",
        "language": "zh",
        "games": ["azurlane"],
        "instances": [
            {"index": 5, "alias": "azurlane-5", "game": "azurlane", "server": "cn"},
            {"index": 6, "alias": "日服号", "game": "azurlane", "server": "jp",
             "touch_backend": "maatouch", "capture_backend": "adb", "start_emulator": true}
        ],
        "options": {"watchdog": false}
    }"#;

    #[test]
    fn defaults_fill_what_the_plan_leaves_out() {
        let plan = plan(GOOD);
        assert_eq!(plan_problems(&plan, &games()), Vec::<Said>::new());
        assert_eq!(plan.instances[0].touch_backend, "nemu_ipc");
        assert_eq!(plan.instances[0].capture_backend, "nemu_ipc");
        assert!(!plan.instances[0].start_emulator && !plan.instances[0].confirmed_in_use);
        assert!(plan.options.desktop_shortcut && plan.options.start_menu_shortcut);
        assert!(plan.options.start_after_install && plan.options.pause_first_start);
        assert!(!plan.options.watchdog);
        // A plan from before the developer declaration reads as not declared, and one from before
        // the agent harness as not installed: the Lab's entries are left out.
        assert!(!plan.options.developer);
        assert!(!plan.options.agent_harness);
        assert!(!lab_entries(&plan.options));
        assert_eq!(plan.options, PlanOptions { watchdog: false, ..PlanOptions::default() });
        assert_eq!(plan.mumu_root, None);
        assert_eq!(plan.lang(), Lang::Zh);
    }

    #[test]
    fn the_developer_declaration_is_read_and_written() {
        for (options, declared) in [
            ("{\"developer\": true}", true),
            ("{\"developer\": false}", false),
            ("{\"watchdog\": true, \"developer\": true}", true),
        ] {
            let text = GOOD.replace("{\"watchdog\": false}", options);
            let read = plan(&text);
            assert_eq!(read.options.developer, declared, "{options}");
            // A choice, never a problem, on or off.
            assert_eq!(plan_problems(&read, &games()), Vec::<Said>::new(), "{options}");
            // What the window writes, the command line reads back the same.
            let written = serde_json::to_vec(&read).expect("a plan writes");
            assert_eq!(parse_plan(&written).expect("a plan reads back"), read, "{options}");
        }
        // Anything but true or false is a plan that does not parse.
        let text = GOOD.replace("{\"watchdog\": false}", "{\"developer\": \"yes\"}");
        let refused = parse_plan(text.as_bytes()).expect_err("a developer that is no boolean");
        assert!(refused.en.starts_with("the plan file does not parse"), "{refused}");
    }

    #[test]
    fn the_agent_harness_is_read_and_written_and_with_the_developer_decides_the_lab_entries() {
        for (options, harness, developer, entries) in [
            ("{\"agent_harness\": true}", true, false, true),
            ("{\"agent_harness\": false}", false, false, false),
            ("{\"developer\": true}", false, true, true),
            ("{\"developer\": true, \"agent_harness\": true}", true, true, true),
            ("{\"watchdog\": true}", false, false, false),
        ] {
            let text = GOOD.replace("{\"watchdog\": false}", options);
            let read = plan(&text);
            assert_eq!(read.options.agent_harness, harness, "{options}");
            assert_eq!(read.options.developer, developer, "{options}");
            assert_eq!(lab_entries(&read.options), entries, "{options}");
            // A choice, never a problem, on or off.
            assert_eq!(plan_problems(&read, &games()), Vec::<Said>::new(), "{options}");
            // What the window writes, the command line reads back the same.
            let written = serde_json::to_vec(&read).expect("a plan writes");
            assert_eq!(parse_plan(&written).expect("a plan reads back"), read, "{options}");
        }
        let text = GOOD.replace("{\"watchdog\": false}", "{\"agent_harness\": \"yes\"}");
        let refused = parse_plan(text.as_bytes()).expect_err("an agent harness that is no boolean");
        assert!(refused.en.starts_with("the plan file does not parse"), "{refused}");
        // Neither box by default.
        assert!(!lab_entries(&PlanOptions::default()));
    }

    #[test]
    fn each_broken_rule_is_named() {
        let broken = [
            GOOD.replace("install-wizard-plan.v1", "install-wizard-plan.v2"),
            GOOD.replace("\"zh\"", "\"fr\""),
            GOOD.replace("[\"azurlane\"]", "[\"azurlane\", \"arknights\"]"),
            GOOD.replace("[\"azurlane\"]", "[\"azurlane\", \"azurlane\"]"),
            GOOD.replace("\"index\": 6", "\"index\": 5"),
            GOOD.replace("日服号", "azurlane-5"),
            GOOD.replace("日服号", ""),
            GOOD.replace("日服号", "日服 号"),
            GOOD.replace("日服号", "日服\u{3000}号"),
            // A leading `-`, which the Lab could take for an option (`alias`).
            GOOD.replace("日服号", "-日服号"),
            // 13 bytes, one over the game's limit; 12 is still fine (below).
            GOOD.replace("日服号", "日服号号a"),
            GOOD.replace("\"server\": \"jp\"", "\"server\": \"kr\""),
            GOOD.replace("[\"azurlane\"]", "[]"),
            GOOD.replace("\"capture_backend\": \"adb\"", "\"capture_backend\": \"auto\""),
            GOOD.replace("\"maatouch\"", "\"nemu_ipc\""),
        ];
        for text in broken {
            assert!(!plan_problems(&plan(&text), &games()).is_empty(), "{text}");
        }
        // An alias of exactly the game's limit, twelve bytes, is fine.
        assert_eq!(plan_problems(&plan(&GOOD.replace("日服号", "日服号号")), &games()), Vec::<Said>::new());
        // The watchdog leaves a root that never started down, so it needs neither the wizard's
        // start nor the pause turned off.
        for options in [
            "{\"watchdog\": true, \"start_after_install\": false, \"pause_first_start\": false}",
            "{\"watchdog\": true, \"start_after_install\": true, \"pause_first_start\": true}",
            "{\"watchdog\": false, \"start_after_install\": true, \"pause_first_start\": false}",
        ] {
            let text = GOOD.replace("{\"watchdog\": false}", options);
            assert_eq!(plan_problems(&plan(&text), &games()), Vec::<Said>::new(), "{options}");
        }
        // With instances, the pause without the wizard's start (the pause is on by default) is
        // refused: the first start would bring them unpaused.
        for options in [
            "{\"watchdog\": true, \"start_after_install\": false}",
            "{\"start_after_install\": false, \"pause_first_start\": true}",
        ] {
            let text = GOOD.replace("{\"watchdog\": false}", options);
            let problems = plan_problems(&plan(&text), &games());
            assert_eq!(problems.len(), 1, "{options}");
            assert!(problems[0].en.contains("start after install"), "{}", problems[0]);
        }
        // Without instances there is nothing the pause would hold back.
        let none = GOOD
            .replace("{\"watchdog\": false}", "{\"start_after_install\": false}")
            .replace(
                r#"{"index": 5, "alias": "azurlane-5", "game": "azurlane", "server": "cn"},
            {"index": 6, "alias": "日服号", "game": "azurlane", "server": "jp",
             "touch_backend": "maatouch", "capture_backend": "adb", "start_emulator": true}"#,
                "",
            );
        let none = plan(&none);
        assert!(none.instances.is_empty());
        assert_eq!(plan_problems(&none, &games()), Vec::<Said>::new());
    }

    #[test]
    fn a_plan_file_that_names_a_phone_is_refused() {
        let handsets = GOOD.replace(
            "\"options\"",
            r#""handsets": [{"alias": "phone-1", "game": "azurlane", "server": "cn", "device_key": "sha256:aa"}],
        "options""#,
        );
        let device = GOOD.replace(
            r#""server": "cn"}"#,
            r#""server": "cn", "device": {"kind": "handset", "transport": "usb"}}"#,
        );
        for text in [handsets, device] {
            let refused = parse_plan(text.as_bytes()).expect_err("a phone in a plan file");
            assert!(refused.en.starts_with("a plan file cannot hold a phone's instance"), "{refused}");
        }
        // An empty list names no phone, and neither does an instance without a phone's device.
        let empty = GOOD.replace("\"options\"", "\"handsets\": [],\n        \"options\"");
        assert!(plan(&empty).handsets.is_empty());
        let emulator = GOOD.replace(r#""server": "cn"}"#, r#""server": "cn", "device": {"kind": "emulator"}}"#);
        if let Err(said) = parse_plan(emulator.as_bytes()) {
            assert!(!said.en.starts_with("a plan file cannot hold a phone's instance"), "{said}");
        }
    }

    #[test]
    fn each_broken_rule_of_a_phones_instance_is_named() {
        let phone = |alias: &str, key: &str| PlanHandset {
            alias: alias.to_owned(),
            game: "azurlane".to_owned(),
            server: "cn".to_owned(),
            touch_backend: HANDSET_TOUCH_DEFAULT.to_owned(),
            capture_backend: HANDSET_CAPTURE_DEFAULT.to_owned(),
            device_key: key.to_owned(),
            standby_package: None,
        };
        let with = |handsets: Vec<PlanHandset>| Plan { handsets, ..plan(GOOD) };
        // Two phones beside the emulators, each named by its own key: fine.
        let good = with(vec![phone("phone-1", "sha256:aa"), phone("phone-2", "sha256:bb")]);
        assert_eq!(plan_problems(&good, &games()), Vec::<Said>::new());
        let broken = [
            // No device key, one phone taken twice.
            vec![phone("phone-1", "")],
            vec![phone("phone-1", "sha256:aa"), phone("phone-2", "sha256:aa")],
            // An emulator's alias, two phones with one alias, an empty alias, a leading `-`, and
            // one byte over the game's limit of twelve.
            vec![phone("azurlane-5", "sha256:aa")],
            vec![phone("phone-1", "sha256:aa"), phone("phone-1", "sha256:bb")],
            vec![phone("", "sha256:aa")],
            vec![phone("-phone", "sha256:aa")],
            vec![phone("phone-123456a", "sha256:aa")],
            // A game not installed, a server the game does not have, an emulator's backends.
            vec![PlanHandset { game: "arknights".to_owned(), ..phone("phone-1", "sha256:aa") }],
            vec![PlanHandset { server: "kr".to_owned(), ..phone("phone-1", "sha256:aa") }],
            vec![PlanHandset {
                touch_backend: "nemu_ipc".to_owned(),
                capture_backend: "nemu_ipc".to_owned(),
                ..phone("phone-1", "sha256:aa")
            }],
        ];
        for handsets in broken {
            let text = format!("{handsets:?}");
            assert!(!plan_problems(&with(handsets), &games()).is_empty(), "{text}");
        }
        // A phone alone is an instance too: the pause without the wizard's start is refused.
        let mut alone = Plan { instances: Vec::new(), ..with(vec![phone("phone-1", "sha256:aa")]) };
        assert_eq!(plan_problems(&alone, &games()), Vec::<Said>::new());
        alone.options.start_after_install = false;
        let problems = plan_problems(&alone, &games());
        assert_eq!(problems.len(), 1);
        assert!(problems[0].en.contains("start after install"), "{}", problems[0]);
    }

    #[test]
    fn a_plan_gives_an_application_the_folder_of_its_external_program() {
        // Paths of a machine that is no one's: the rules read their text alone.
        let text = GOOD.replace(
            "\"options\"",
            r#""runners": [
            {"instance": "azurlane-5", "home": "X:\\Programs\\MAA"},
            {"instance": "日服号", "home": "\\\\server\\share\\MAA-2"}
        ],
        "options""#,
        );
        let good = plan(&text);
        assert_eq!(plan_problems(&good, &games()), Vec::<Said>::new());
        assert_eq!(good.runners[0], PlanRunner { instance: "azurlane-5".to_owned(), home: r"X:\Programs\MAA".to_owned() });
        // Written back, a plan without runners says nothing of them, and one with them reads again the same.
        assert!(!serde_json::to_string(&plan(GOOD)).expect("json").contains("runners"));
        let again: Plan = serde_json::from_str(&serde_json::to_string(&good).expect("json")).expect("a plan");
        assert_eq!(again, good);
        let runner = |instance: &str, home: &str| PlanRunner { instance: instance.to_owned(), home: home.to_owned() };
        let with = |runners: Vec<PlanRunner>| Plan { runners, ..plan(GOOD) };
        let broken = [
            // An application the plan does not have, one given two folders, a folder that is no full path.
            vec![runner("arknights-1", r"X:\MAA")],
            vec![runner("azurlane-5", r"X:\MAA"), runner("azurlane-5", r"X:\MAA-2")],
            vec![runner("azurlane-5", r"Programs\MAA")],
            vec![runner("azurlane-5", "")],
        ];
        for runners in broken {
            let named = format!("{runners:?}");
            assert!(!plan_problems(&with(runners), &games()).is_empty(), "{named}");
        }
    }

    #[test]
    fn two_applications_naming_one_copy_are_refused_before_anything_is_written() {
        let runner = |instance: &str, home: &str| PlanRunner { instance: instance.to_owned(), home: home.to_owned() };
        let with = |runners: Vec<PlanRunner>| Plan { runners, ..plan(GOOD) };
        // The same folder however it is spelled, and a folder inside the other's: one copy.
        for (first, second) in [
            (r"X:\Programs\MAA", r"X:\Programs\MAA"),
            (r"X:\Programs\MAA", r"x:/programs/maa/"),
            (r"\\?\X:\Programs\MAA", r"X:\Programs\MAA"),
            (r"X:\Programs\MAA", r"X:\Programs\MAA\copy"),
            (r"X:\Programs\MAA\copy", r"X:\Programs"),
        ] {
            assert!(same_copy(first, second), "{first} {second}");
            let refused = runner_problems(&with(vec![runner("azurlane-5", first), runner("日服号", second)]));
            assert_eq!(refused.len(), 1, "{first} {second}: {refused:?}");
            assert!(refused[0].en.contains("one copy serves one application"), "{}", refused[0]);
            assert!(refused[0].en.contains("Put another copy of MAA in another folder for \"日服号\""), "{}", refused[0]);
            assert!(refused[0].zh.contains("给「日服号」另放一份 MAA"), "{}", refused[0]);
        }
        // Folders side by side, and one whose name only begins like the other's: two copies.
        for (first, second) in [(r"X:\Programs\MAA", r"X:\Programs\MAA-2"), (r"X:\MAA", r"Y:\MAA"), (r"X:\Programs\MAA", r"X:\Programs\MAAX")] {
            assert!(!same_copy(first, second), "{first} {second}");
            assert_eq!(runner_problems(&with(vec![runner("azurlane-5", first), runner("日服号", second)])), Vec::<Said>::new());
        }
    }

    #[test]
    fn a_standby_package_is_named_by_its_id() {
        let mut chosen = plan(GOOD);
        chosen.instances[0].standby_package = Some("azurlane.standby.dock".to_owned());
        assert_eq!(plan_problems(&chosen, &games()), Vec::<Said>::new());
        // None is not enabled, and a plan without it says nothing of it.
        assert!(!serde_json::to_string(&plan(GOOD)).expect("json").contains("standby_package"));
        let again: Plan = serde_json::from_str(&serde_json::to_string(&chosen).expect("json")).expect("a plan");
        assert_eq!(again, chosen);
        let long = "a".repeat(STANDBY_PACKAGE_BYTES + 1);
        for bad in ["", " padded", r"X:\packs\standby", "packs/standby", long.as_str()] {
            assert!(standby_problem(bad).is_some(), "{bad:?}");
            let mut broken = plan(GOOD);
            broken.instances[1].standby_package = Some(bad.to_owned());
            let refused = plan_problems(&broken, &games());
            assert_eq!(refused.len(), 1, "{bad:?}");
            assert!(refused[0].en.contains("日服号"), "{}", refused[0]);
        }
        assert_eq!(standby_problem(&"a".repeat(STANDBY_PACKAGE_BYTES)), None);
    }
}
