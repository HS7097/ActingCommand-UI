// SPDX-License-Identifier: GPL-3.0-only
//! #524 509y: the answers the console asks of its root's Lab (`actinglab --json`, in place of
//! the Runtime's old `actingctl`, which #434 retires), read as data: `packs`, the task names and
//! what each game's standard pack declares, `alive`, the watchdog's report of the root, and
//! `op status`, of which only whether the root does without the Lab's entries for agents is read
//! here ([`parse_lab_entries`]). Running the Lab stays in `acui-app` (`workbench::tools`); this is
//! what it hands over, kept here so that it is tested. Nothing of it is a person's words.
//!
//! Each answer is the one JSON line the Lab prints (Runtime `contracts/lab-operations.json` at
//! 5a14adc3, `packs` and `alive`): the operation's document with its `outcome` and, where any,
//! `warnings`; a member this build does not know is passed over (`source` and `instances` of
//! `packs` among them).

use std::collections::BTreeMap;

use acui_rows::outcome::Tongue;
use serde_json::Value;

use super::goals;

/// The watchdog's report, which `alive` prints, as `watchdog status` printed it before.
pub const WATCHDOG_REPORT: &str = "actingcommand.watchdog.report.v2";
/// The two attention outcomes that say the task is not there, or not as `install` writes it.
pub const TASK_MISSING: &str = "watchdog_task_missing";
pub const TASK_MISMATCH: &str = "watchdog_task_mismatch";
/// The categories of an outcome that says nothing is wrong. `error` and `fatal` exit 1 and 2;
/// `warning` exits 0.
const ROUTINE: [&str; 2] = ["info", "success"];
/// The most of the report's own words one line of the log takes.
const EXCERPT: usize = 2000;

/// The task names of one `packs` answer: by package id, each title per locale in the
/// order the file wrote them. A package two games list keeps the first game's.
pub struct NameTable(BTreeMap<String, Vec<(String, String)>>);

impl NameTable {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `package`'s title in `tongue`; `None` when the table has none for it.
    pub fn title(&self, package: &str, tongue: Tongue) -> Option<&str> {
        goals::in_language(self.0.get(package)?, tongue)
    }
}

/// What an account's daily task list shows of each package beside its name (UI-3f1), of one
/// `packs` answer: the package each composed task runs, by task id, as the installation rows list
/// their `task_ids` (a task of a shared rule by its composed id, as the scheduler has it); each
/// package's facts; and each game's groups of the display part of its game root's
/// `pack-catalog.json`, the one `packs` answers under `ui`, per locale, in the file's order.
#[derive(Default)]
pub struct PackTable {
    tasks: BTreeMap<String, String>,
    packs: BTreeMap<String, PackFacts>,
    groups: BTreeMap<String, Vec<(String, Vec<(String, String)>)>>,
}

impl PackTable {
    pub fn len(&self) -> usize {
        self.packs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packs.is_empty()
    }

    /// How many tasks the installation rows put to a package, for the log.
    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }

    /// The package `task` runs, when an installation row lists the task.
    pub fn package_of(&self, task: &str) -> Option<&str> {
        self.tasks.get(task).map(String::as_str)
    }

    /// What the answer says of `package`, when it names it.
    pub fn pack(&self, package: &str) -> Option<&PackFacts> {
        self.packs.get(package)
    }

    /// Where `group` stands among `game`'s groups, when the display part of its game root's
    /// `pack-catalog.json` has it.
    pub fn group_rank(&self, game: &str, group: &str) -> Option<usize> {
        self.groups.get(game)?.iter().position(|(id, _)| id == group)
    }

    /// The title in `tongue` of `game`'s group `group`.
    pub fn group_title(&self, game: &str, group: &str, tongue: Tongue) -> Option<&str> {
        let (_, titles) = self.groups.get(game)?.iter().find(|(id, _)| id == group)?;
        goals::in_language(titles, tongue)
    }
}

/// One package as the answer has it: whether the Runtime derives it irreversible, as an
/// installation row of it says, and its entry of the display part of its game root's
/// `pack-catalog.json`, the one `packs` answers under `ui`, when that part lists it.
#[derive(Default)]
pub struct PackFacts {
    pub irreversible: bool,
    pub ui: Option<PackUi>,
}

/// A package's entry of the display part of its game root's `pack-catalog.json`, the one `packs`
/// answers under `ui`: the game, its place among that part's packs, its summary per locale, its
/// group's id, and whether it names any risk word. The words themselves are not kept: nothing has
/// a name for them yet.
pub struct PackUi {
    pub game: String,
    pub order: usize,
    summary: Vec<(String, String)>,
    pub group: Option<String>,
    pub risky: bool,
}

impl PackUi {
    /// Its summary in `tongue`.
    pub fn summary(&self, tongue: Tongue) -> Option<&str> {
        goals::in_language(&self.summary, tongue)
    }
}

/// The picture proportions of one `packs` answer: by game, each `<w>:<h>` the `display` of its game
/// root's `pack-catalog.json` declares, in the file's order, as `packs` answers it under `display`.
/// A game without the file, or whose file declares no `display`, has none, and no hint is given for
/// it.
pub struct Displays(BTreeMap<String, Vec<(u32, u32)>>);

impl Displays {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The proportions `game` declares; `None` when it declares none.
    pub fn ratios(&self, game: &str) -> Option<&[(u32, u32)]> {
        self.0.get(game).map(Vec::as_slice)
    }
}

/// One `packs` answer, read: its names, its packages' facts, its proportions, and its warnings,
/// each as it wrote it, for the log.
pub struct PacksAnswer {
    pub names: NameTable,
    pub packs: PackTable,
    pub displays: Displays,
    pub warnings: Vec<String>,
}

/// `packs`' one line: `standard_packs.games[].ui.packs[]`, by `package_id`, with each game's
/// `ui.groups[]`; `standard_packs.games[].display.aspect_ratios`, by `game`; each
/// `installation[]` row's `package_id`, `task_ids` and `irreversible`; and its `warnings`. No
/// `standard_packs` is a configuration without that root, and a game without `ui` or
/// `display` one without the file, or whose file declares no proportions; a row without
/// `task_ids` is a configured binding (catalog mode): all ordinary. Anything else not of this
/// shape is not an answer this build understands.
pub fn parse_packs(stdout: &[u8]) -> Result<PacksAnswer, String> {
    let document: Value =
        serde_json::from_slice(stdout).map_err(|error| format!("not JSON: {error}"))?;
    if !document.is_object() {
        return Err("not an object".to_owned());
    }
    let warnings = match document.get("warnings") {
        None => Vec::new(),
        Some(Value::Array(warnings)) => warnings.iter().map(|warning| warning.to_string()).collect(),
        Some(_) => return Err("`warnings` is not a list".to_owned()),
    };
    let mut names = BTreeMap::new();
    let mut table = PackTable::default();
    let mut displays = BTreeMap::new();
    if let Some(section) = document.get("standard_packs") {
        let games = section
            .get("games")
            .and_then(Value::as_array)
            .ok_or("`standard_packs.games` is not a list")?;
        for game in games {
            if let Some(display) = game.get("display") {
                let name =
                    game.get("game").and_then(Value::as_str).ok_or("a game has no `game`")?;
                displays.entry(name.to_owned()).or_insert(display_ratios(display)?);
            }
            let Some(ui) = game.get("ui") else {
                continue;
            };
            let name = game.get("game").and_then(Value::as_str).ok_or("a game has no `game`")?;
            if let Some(groups) = ui.get("groups") {
                let groups = groups.as_array().ok_or("a game's `ui.groups` is not a list")?;
                let groups = groups.iter().map(group_titles).collect::<Result<Vec<_>, _>>()?;
                table.groups.entry(name.to_owned()).or_insert(groups);
            }
            let packs =
                ui.get("packs").and_then(Value::as_array).ok_or("a game's `ui.packs` is not a list")?;
            for (order, pack) in packs.iter().enumerate() {
                let (package, titles) = pack_titles(pack)?;
                names.entry(package.to_owned()).or_insert(titles);
                let entry = pack_ui(pack, name, order)?;
                let facts = table.packs.entry(package.to_owned()).or_default();
                if facts.ui.is_none() {
                    facts.ui = Some(entry);
                }
            }
        }
    }
    if let Some(rows) = document.get("installation") {
        let rows = rows.as_array().ok_or("`installation` is not a list")?;
        for row in rows {
            installation_row(row, &mut table)?;
        }
    }
    Ok(PacksAnswer {
        names: NameTable(names),
        packs: table,
        displays: Displays(displays),
        warnings,
    })
}

/// One installation row: a composed one names the tasks that run its package and whether the
/// package is irreversible; a configured binding names neither, and a row without a package
/// names nothing. A task two rows list keeps the first one's package.
fn installation_row(row: &Value, table: &mut PackTable) -> Result<(), String> {
    let Some(package) = row.get("package_id") else {
        return Ok(());
    };
    let package = package.as_str().ok_or("an installation row's `package_id` is not text")?;
    if let Some(tasks) = row.get("task_ids") {
        let tasks = tasks.as_array().ok_or("an installation row's `task_ids` is not a list")?;
        for task in tasks {
            let task = task.as_str().ok_or("a task id is not text")?;
            table.tasks.entry(task.to_owned()).or_insert_with(|| package.to_owned());
        }
    }
    let irreversible = match row.get("irreversible") {
        None => false,
        Some(flag) => flag.as_bool().ok_or("an installation row's `irreversible` is not a flag")?,
    };
    table.packs.entry(package.to_owned()).or_default().irreversible |= irreversible;
    Ok(())
}

/// A pack's entry of the display part of its game root's `pack-catalog.json`, the one `packs`
/// answers under `ui`, the `order`-th of that part's packs: its summary, its group and whether it
/// names a risk word. The Runtime checked the file's shape; one member left out is taken as none.
fn pack_ui(pack: &Value, game: &str, order: usize) -> Result<PackUi, String> {
    let summary = match pack.get("summary") {
        None => Vec::new(),
        Some(summary) => locale_texts(summary).ok_or("a pack's `summary` is not text by locale")?,
    };
    let group = match pack.get("group") {
        None => None,
        Some(group) => Some(group.as_str().ok_or("a pack's `group` is not a word")?.to_owned()),
    };
    let risky = match pack.get("risk") {
        None => false,
        Some(risk) => !risk.as_array().ok_or("a pack's `risk` is not a list")?.is_empty(),
    };
    Ok(PackUi { game: game.to_owned(), order, summary, group, risky })
}

/// A group of the display part of a game root's `pack-catalog.json`, the one `packs` answers under
/// `ui`: its id and its title per locale.
fn group_titles(group: &Value) -> Result<(String, Vec<(String, String)>), String> {
    let id = group.get("id").and_then(Value::as_str).ok_or("a group has no `id`")?;
    let title =
        group.get("title").and_then(locale_texts).ok_or("a group's `title` is not text by locale")?;
    Ok((id.to_owned(), title))
}

/// A text per locale, in the order the file wrote them; `None` when it is no such map.
fn locale_texts(texts: &Value) -> Option<Vec<(String, String)>> {
    texts
        .as_object()?
        .iter()
        .map(|(locale, text)| Some((locale.clone(), text.as_str()?.to_owned())))
        .collect()
}

/// A game's `display.aspect_ratios`, each `<w>:<h>` as two whole numbers above zero, which is
/// all the Runtime checks of them.
fn display_ratios(display: &Value) -> Result<Vec<(u32, u32)>, String> {
    let ratios = display
        .get("aspect_ratios")
        .and_then(Value::as_array)
        .ok_or("a game's `display.aspect_ratios` is not a list")?;
    ratios
        .iter()
        .map(|ratio| {
            let sides = ratio.as_str().and_then(|text| text.split_once(':'));
            let side = |text: &str| text.parse::<u32>().ok().filter(|side| *side > 0);
            sides
                .and_then(|(width, height)| Some((side(width)?, side(height)?)))
                .ok_or_else(|| format!("an aspect ratio is not `<w>:<h>`: {ratio}"))
        })
        .collect()
}

fn pack_titles(pack: &Value) -> Result<(&str, Vec<(String, String)>), String> {
    let package =
        pack.get("package_id").and_then(Value::as_str).ok_or("a pack has no `package_id`")?;
    let title = pack.get("title").and_then(Value::as_object).ok_or("a pack has no `title`")?;
    let mut titles = Vec::with_capacity(title.len());
    for (locale, text) in title {
        let text = text.as_str().ok_or("a `title` holds something other than text")?;
        titles.push((locale.clone(), text.to_owned()));
    }
    Ok((package, titles))
}

/// What a report says of the task, and the rest of it, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogReport {
    pub task: TaskState,
    /// The outcome's code and category (`alive`'s own, `watchdog_alive` while the Runtime is),
    /// and the exit the Lab made, which its runner sets (`None` until then).
    pub decision: String,
    pub category: String,
    pub exit: Option<i32>,
    /// Each attention outcome's code.
    pub attention: Vec<String>,
    /// Of a task that differs, what differs; of one the report could not tell, what it
    /// said of why.
    pub detail: Option<String>,
    /// #524 510a: who asked the Runtime to shut down, and when, while the report judges its last
    /// stop a formal close the daemon's log names (`last_shutdown`, Runtime 0.12.166); `None`
    /// otherwise, and for a member not of its shape.
    pub last_shutdown: Option<LastShutdown>,
}

/// #524 510a: `last_shutdown` of a watchdog report (Runtime watchdog `gate_sd_watch.rs` 233-262 at
/// a5fa519f): the accepted shutdown request's time and id, its `source` and `actor` words, its
/// `channel` and `via` when it came through a door, and when the Runtime finished closing when
/// that was read. The words are kept as written: one this console has no name for shows as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastShutdown {
    pub requested_at_unix_ms: u64,
    pub request_id: String,
    pub source: String,
    pub actor: String,
    pub channel: Option<String>,
    pub via: Option<String>,
    pub completed_at_unix_ms: Option<u64>,
}

/// `last_shutdown` of `document`, when it is of its shape.
fn last_shutdown(document: &Value) -> Option<LastShutdown> {
    let member = document.get("last_shutdown")?;
    let word = |name: &str| member.get(name).and_then(Value::as_str).map(str::to_owned);
    Some(LastShutdown {
        requested_at_unix_ms: member.get("requested_at_unix_ms")?.as_u64()?,
        request_id: word("request_id")?,
        source: word("source")?,
        actor: word("actor")?,
        channel: word("channel"),
        via: word("via"),
        completed_at_unix_ms: member.get("completed_at_unix_ms").and_then(Value::as_u64),
    })
}

impl WatchdogReport {
    /// Whether the report says something is wrong besides what it says of the task: an outcome
    /// that exited other than 0 or is of another category than `ROUTINE` (a Runtime not alive, a
    /// fatal hold that starts no Runtime until something outside fixes it), or an attention
    /// outcome other than the task's own (a last start that failed, a shutdown's evidence that
    /// cannot be read, …). The page says the task as it is, with an amber line under it.
    pub fn says_wrong(&self) -> bool {
        let of_the_task = |code: &String| [TASK_MISSING, TASK_MISMATCH].contains(&code.as_str());
        self.exit != Some(0)
            || !ROUTINE.contains(&self.category.as_str())
            || !self.attention.iter().all(of_the_task)
    }
}

/// The scheduled task that starts the Runtime again, as a report has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    /// Registered, as `install` writes it.
    On,
    /// Not registered.
    Missing,
    /// Registered, and turned off or not as `install` writes it.
    Differs,
    /// The report cannot tell: the task's query failed, or the report ended before the
    /// task, the watchdog not being able to read the root.
    Unread,
}

impl TaskState {
    /// Its word in the technical log.
    pub fn word(self) -> &'static str {
        match self {
            Self::On => "registered",
            Self::Missing => "missing",
            Self::Differs => "differs",
            Self::Unread => "not read",
        }
    }
}

/// `alive`'s one line, the watchdog's report: its `outcome`, with its category, the
/// `attention` outcomes, and the `task` section. Its attention says a task that is missing
/// or differs; a section with an `error` is a query that failed, one with `registered` true
/// a task as `install` writes it. A report without the section ended before the task, at a
/// root the watchdog could not read: its outcome says why.
pub fn parse_watchdog(stdout: &[u8]) -> Result<WatchdogReport, String> {
    let document: Value =
        serde_json::from_slice(stdout).map_err(|error| format!("not JSON: {error}"))?;
    if document.get("schema_version").and_then(Value::as_str) != Some(WATCHDOG_REPORT) {
        return Err("not a watchdog report".to_owned());
    }
    let decision = document
        .pointer("/outcome/code")
        .and_then(Value::as_str)
        .ok_or("the report's `outcome` has no code")?
        .to_owned();
    let category = document
        .pointer("/outcome/category")
        .and_then(Value::as_str)
        .ok_or("the report's `outcome` has no category")?
        .to_owned();
    let attention = document
        .get("attention")
        .and_then(Value::as_array)
        .ok_or("`attention` is not a list")?
        .iter()
        .map(|outcome| {
            let code = outcome.get("code").and_then(Value::as_str);
            code.map(str::to_owned).ok_or("an `attention` outcome has no code")
        })
        .collect::<Result<Vec<String>, &str>>()?;
    let named = |code: &str| attention.iter().any(|said| said == code);
    let (task, detail) = match document.get("task") {
        None => (TaskState::Unread, Some(excerpt(&document["outcome"].to_string()))),
        Some(_) if named(TASK_MISSING) => (TaskState::Missing, None),
        Some(section) if named(TASK_MISMATCH) => {
            (TaskState::Differs, section.get("mismatches").map(Value::to_string))
        }
        Some(section) => match (section.get("error"), section.get("registered")) {
            (Some(error), _) => (TaskState::Unread, Some(excerpt(&error.to_string()))),
            (None, Some(Value::Bool(true))) => (TaskState::On, None),
            (None, _) => {
                return Err("`task` is neither registered nor named by an attention".to_owned())
            }
        },
    };
    let last_shutdown = last_shutdown(&document);
    Ok(WatchdogReport { task, decision, category, exit: None, attention, detail, last_shutdown })
}

/// The report's own words for the log: only so much of them.
fn excerpt(text: &str) -> String {
    text.trim().chars().take(EXCERPT).collect()
}

/// The part of a build a root does without when it lacks the Lab's entries for agents, as
/// `op status`'s `without` names it (Runtime `contracts/install-cli.md` at 287d6987, lines
/// 3396-3397 and 3716-3719; `crates/lab-rescue/src/install/manifest.rs` `OptionalPart::Mcp`).
pub const WITHOUT_MCP: &str = "mcp";

/// Whether the root's Lab entries for agents (its MCP programs) are laid, as `op status` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabEntries {
    /// The root does not do without them: `without` absent, or a list without `mcp`.
    Laid,
    /// The root does without them: they were left out when it was installed (`adopt` or `new`
    /// with `--mcp false`), and every update keeps it so.
    LeftOut,
}

/// `op status`'s one line (no operation id), read for whether the root does without the Lab's
/// entries for agents: its `without` (Runtime `crates/lab-rescue/src/install/status.rs` at
/// 287d6987, lines 371-375: `["mcp"]` on such a root, absent when there is none, and absent from
/// every Lab before 0.12.195, whose roots all hold the entries). Only a root the installer took
/// says either: one its answer does not call `adopted` (no `install\state.json`, line 353) is not
/// known. A `without` that is not a list of words is not known either, never taken for "laid".
pub fn parse_lab_entries(stdout: &[u8]) -> Result<LabEntries, String> {
    let document: Value =
        serde_json::from_slice(stdout).map_err(|error| format!("not JSON: {error}"))?;
    match document.get("adopted") {
        Some(Value::Bool(true)) => {}
        Some(Value::Bool(false)) => return Err("the root is not adopted".to_owned()),
        _ => return Err("the answer's `adopted` is not true or false".to_owned()),
    }
    let Some(without) = document.get("without") else {
        return Ok(LabEntries::Laid);
    };
    let parts = without
        .as_array()
        .ok_or("`without` is not a list")?
        .iter()
        .map(|part| part.as_str().ok_or("a part of `without` is not a word"))
        .collect::<Result<Vec<&str>, &str>>()?;
    Ok(if parts.contains(&WITHOUT_MCP) { LabEntries::LeftOut } else { LabEntries::Laid })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Lab `packs` answer of the shape `actinglab --json packs` prints (5a14adc3): the members the
    /// console reads, and some it passes over (`source`, `instances`, a game's `index` and
    /// `tables`, a row's `catalog`, `outcome`). Every name is made up.
    const PACKS: &str = r#"{
        "source": {"kind": "selected_config", "config": "X:\\Root\\actingd.config.json"},
        "instances": [],
        "standard_packs": {
            "root": "X:\\Root\\games",
            "games": [{
                "game": "game-a",
                "index": {"producing": {}, "consuming": {}},
                "tables": {},
                "display": {"aspect_ratios": ["16:9", "4:3"]},
                "ui": {
                    "groups": [{"id": "daily", "title": {"en": "Daily", "zh-Hans": "日常"}}],
                    "packs": [
                        {"package_id": "pkg.a", "group": "daily",
                         "title": {"en": "Collect", "zh-Hans": "领取"},
                         "summary": {"en": "Collects the rewards", "zh-Hans": "领取奖励"}},
                        {"package_id": "pkg.b", "title": {"en": "Shop"}, "risk": ["spends"]}
                    ]
                }
            }]
        },
        "installation": [
            {"package_id": "pkg.a", "task_ids": ["app-a.collect", "app-b.collect"],
             "irreversible": false, "role": "procedure", "catalog": {}},
            {"package_id": "pkg.b", "task_ids": ["app-a.shop"], "irreversible": true},
            {"role": "startup"}
        ],
        "outcome": {"schema_version": "actingcommand.outcome.v1",
                    "code": "package_bindings_reported", "category": "success", "values": {}}
    }"#;

    #[test]
    fn a_lab_packs_answer_gives_the_names_the_tasks_packages_and_the_proportions() {
        let answer = parse_packs(PACKS.as_bytes()).expect("the Lab's packs answer");
        assert!(answer.warnings.is_empty());
        assert_eq!(answer.names.len(), 2);
        assert_eq!(answer.names.title("pkg.a", Tongue::ZhHans), Some("领取"));
        assert_eq!(answer.names.title("pkg.a", Tongue::En), Some("Collect"));
        // A title in English alone is the Chinese one's fallback.
        assert_eq!(answer.names.title("pkg.b", Tongue::ZhHans), Some("Shop"));
        assert_eq!(answer.packs.package_of("app-b.collect"), Some("pkg.a"));
        assert_eq!(answer.packs.package_of("app-a.shop"), Some("pkg.b"));
        let shop = answer.packs.pack("pkg.b").expect("pkg.b");
        assert!(shop.irreversible);
        assert!(shop.ui.as_ref().is_some_and(|ui| ui.risky && ui.order == 1));
        let collect = answer.packs.pack("pkg.a").and_then(|facts| facts.ui.as_ref()).expect("ui");
        assert_eq!(collect.summary(Tongue::ZhHans), Some("领取奖励"));
        assert_eq!(collect.group.as_deref(), Some("daily"));
        assert_eq!(answer.packs.group_rank("game-a", "daily"), Some(0));
        assert_eq!(answer.packs.group_title("game-a", "daily", Tongue::ZhHans), Some("日常"));
        assert_eq!(answer.displays.ratios("game-a"), Some(&[(16, 9), (4, 3)][..]));
    }

    #[test]
    fn its_warnings_are_kept_and_a_wrong_shape_is_refused() {
        let warned = r#"{"warnings": [{"outcome": {"code": "standard_pack_root_invalid"}}]}"#;
        let answer = parse_packs(warned.as_bytes()).expect("an answer with a warning");
        assert_eq!(answer.warnings.len(), 1);
        assert!(answer.names.is_empty());
        assert!(parse_packs(b"[]").is_err());
        assert!(parse_packs(br#"{"standard_packs": {"games": {}}}"#).is_err());
        assert!(parse_packs(br#"{"standard_packs": {"games": [{"game": "g", "ui": {"packs": [{"title": {}}]}}]}}"#)
            .is_err());
    }

    /// The report `actinglab --json alive` prints (5a14adc3), cut to what is read, the names made
    /// up.
    fn alive(attention: &str, task: &str, outcome: &str) -> String {
        format!(
            r#"{{"schema_version": "actingcommand.watchdog.report.v2", "state": "present",
                "attention": [{attention}], "root": "X:\\Root", "layout": "single",
                "task": {task}, "alive": true, "waited_ms": 12,
                "outcome": {outcome}}}"#
        )
    }

    const ALIVE: &str = r#"{"schema_version": "actingcommand.outcome.v1", "code": "watchdog_alive", "category": "info", "values": {}}"#;

    #[test]
    fn an_alive_report_says_the_task_and_whether_anything_else_is_wrong() {
        let registered = r#"{"task_name": "watchdog x", "registered": true, "enabled": true, "mismatches": []}"#;
        let mut report = parse_watchdog(alive("", registered, ALIVE).as_bytes()).expect("a report");
        assert_eq!(report.task, TaskState::On);
        assert_eq!(report.decision, "watchdog_alive");
        report.exit = Some(0);
        assert!(!report.says_wrong());
        // The Lab's exit says it too: a failure's exit is something wrong.
        report.exit = Some(1);
        assert!(report.says_wrong());
        // A Runtime not alive is an outcome of another category than info.
        let down = r#"{"code": "watchdog_runtime_not_alive", "category": "warning"}"#;
        let mut report = parse_watchdog(alive("", registered, down).as_bytes()).expect("a report");
        report.exit = Some(0);
        assert!(report.says_wrong());
    }

    #[test]
    fn who_asked_for_a_formal_close_is_read_and_a_member_of_another_shape_is_none() {
        let registered = r#"{"registered": true}"#;
        let down = r#"{"code": "watchdog_runtime_not_alive", "category": "warning"}"#;
        let plain = parse_watchdog(alive("", registered, down).as_bytes()).expect("a report");
        assert_eq!(plain.last_shutdown, None);
        let with = |member: &str| {
            let report = alive("", registered, down);
            let report = report.replacen("\"alive\": true", &format!("\"last_shutdown\": {member}"), 1);
            parse_watchdog(report.as_bytes()).expect("a report with the member")
        };
        let asked = with(
            r#"{"requested_at_unix_ms": 1000, "request_id": "request-a", "source": "ui",
                "actor": "user", "channel": "ui", "completed_at_unix_ms": 3000}"#,
        );
        assert_eq!(
            asked.last_shutdown,
            Some(LastShutdown {
                requested_at_unix_ms: 1000,
                request_id: "request-a".to_owned(),
                source: "ui".to_owned(),
                actor: "user".to_owned(),
                channel: Some("ui".to_owned()),
                via: None,
                completed_at_unix_ms: Some(3000),
            })
        );
        // A member without its time is of no shape this console reads: none, the report stands.
        let broken = with(r#"{"request_id": "request-a", "source": "ui", "actor": "user"}"#);
        assert_eq!(broken.last_shutdown, None);
        assert_eq!(broken.decision, "watchdog_runtime_not_alive");
    }

    #[test]
    fn the_task_s_attention_and_its_failed_query_are_told_apart() {
        let missing = r#"{"code": "watchdog_task_missing", "category": "warning"}"#;
        let report =
            parse_watchdog(alive(missing, r#"{"registered": false}"#, ALIVE).as_bytes()).expect("a report");
        assert_eq!(report.task, TaskState::Missing);
        let differs = r#"{"code": "watchdog_task_mismatch", "category": "warning"}"#;
        let report = parse_watchdog(
            alive(differs, r#"{"registered": true, "mismatches": ["enabled"]}"#, ALIVE).as_bytes(),
        )
        .expect("a report");
        assert_eq!(report.task, TaskState::Differs);
        assert_eq!(report.detail.as_deref(), Some(r#"["enabled"]"#));
        let failed = parse_watchdog(alive("", r#"{"error": "query failed"}"#, ALIVE).as_bytes())
            .expect("a report");
        assert_eq!(failed.task, TaskState::Unread);
        assert!(parse_watchdog(br#"{"schema_version": "another"}"#).is_err());
    }

    /// `op status` with no operation id, in the members Runtime
    /// `crates/lab-rescue/src/install/status.rs` (287d6987) writes, `without` given by `without`
    /// (none: absent); the others abbreviated.
    fn status(adopted: &str, without: Option<&str>) -> String {
        let without = without.map_or_else(String::new, |without| format!(r#""without": {without},"#));
        format!(
            r#"{{"root": "X:\\Root", "layout": "single", "adopted": {adopted}, "live": null,
               "unfinished": null, "last_operations": [], "leftovers": 0, {without}
               "outcome": {{"code": "install_command_done", "category": "success"}}}}"#
        )
    }

    #[test]
    fn op_status_says_whether_the_lab_entries_are_laid_only_for_an_adopted_root() {
        // A root that does without the MCP programs; one that does not, by a Lab of 0.12.195 or
        // of before it alike (neither writes the member).
        assert_eq!(parse_lab_entries(status("true", Some(r#"["mcp"]"#)).as_bytes()), Ok(LabEntries::LeftOut));
        assert_eq!(parse_lab_entries(status("true", None).as_bytes()), Ok(LabEntries::Laid));
        // A later part beside it, or alone.
        assert_eq!(
            parse_lab_entries(status("true", Some(r#"["mcp", "later"]"#)).as_bytes()),
            Ok(LabEntries::LeftOut)
        );
        assert_eq!(parse_lab_entries(status("true", Some(r#"["later"]"#)).as_bytes()), Ok(LabEntries::Laid));
        // Not known: a root not adopted, an answer without `adopted`, a `without` of another shape,
        // and no JSON at all; never taken for laid.
        for unknown in [
            status("false", None),
            status("false", Some(r#"["mcp"]"#)),
            status("null", None),
            status("true", Some(r#""mcp""#)),
            status("true", Some("[1]")),
            status("true", Some("null")),
            "not json".to_owned(),
            r#"{"outcome": {"code": "state_invalid", "category": "error"}}"#.to_owned(),
        ] {
            assert!(parse_lab_entries(unknown.as_bytes()).is_err(), "{unknown}");
        }
    }
}
