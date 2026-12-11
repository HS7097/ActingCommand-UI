// SPDX-License-Identifier: GPL-3.0-only
//! The console's panel "add an instance" (Workflow #492), its read-only part (slice C1): one
//! function, [`read_panel`], reads everything the panel shows, and the console draws it (slice C2,
//! whose "Read Again" reads it once more).
//! Nothing here writes a file, starts or stops a program of the installation, or adds an
//! instance: the add itself, the root's Lab run as `Lab-救急`, is a later slice's.
//!
//! What is read, each read only (Runtime 5afab469, v0.12.108, for every Runtime line below):
//!
//! - **The root's own Lab**: `<root>\tools\actinglab.exe`, else `<root>\runtime\actinglab.exe`,
//!   where LAB-7 moves it. Three of its rows and no other: `help` (`help instance add` and
//!   `help emulators`, the rows its build embeds, each parameter by name), `emulators` (the live
//!   build's `actingd discover` of this machine's emulators, each row with the alias of this
//!   root's entry that binds it: `contracts/lab-operations.json:3915-3931`,
//!   `contracts/emulator-control.md:2087-2109`) and `op status`, with or without an operation id
//!   (the installation's state, or with it one operation's journal:
//!   `contracts/lab-operations.json:3405-3423`, `crates/lab-rescue/src/install/status.rs:
//!   220-343`). Each runs as `Lab-救急` in the root, with no variable of the Runtime's or the
//!   Lab's inherited (`acui_host::lab`, `acui_host::child`). It only reads, so it is ended at its
//!   bound, which is well past the Lab's own bound on any program it starts: the Lab is never
//!   ended while a child of its own still runs. A `help` that refuses the words, or answers a
//!   shorter beginning of them, says the Lab lacks the row (`apps/actinglab/src/cli_help.rs:
//!   568-591`); any other failure of it is not known.
//! - **Two build manifests**, the Lab's folder's and `<root>\runtime\`'s: whether both declare
//!   `actingd-config` revision 31, which brought an entry's `start_paused` (Runtime 0.12.60,
//!   `contracts/component-interfaces.md:131`). Adding while the Runtime is stopped writes that
//!   member, and a Lab or a live build before it refuses (`contracts/lab-operations.json:3769`).
//! - **The root's `actingd.config.json`**, and `runtime\actingd.defaults.json` when the file
//!   names no `idle.action`: the aliases in use, the entries' bindings and backends, the
//!   standard-pack root, and what the Lab's `instance add` refuses of the file before it writes
//!   anything (`crates/lab-rescue/src/install/plan.rs:644-689`;
//!   `crates/lab-rescue/src/install/instance_add.rs:356-373, 400-438`).
//! - **The standard-pack root**: each game folder's `bundle.json` through the contract crate's
//!   own `BundleIndex`, its `applications.json` and its `schedule.json`, by the Lab's rules
//!   (`instance_add.rs:124-152, 530-592`): a game is a folder of 1 to 128 bytes of
//!   `[a-z0-9._-]` whose bundle reads, passes and names that folder; a server is one a pack of
//!   the bundle names and for which `applications.json` declares an application id the
//!   configuration takes.
//! - **This machine**: the emulators the other installations bind (`acui_host::occupancy::scan`,
//!   this root left out); the `actinglab.exe`, `actinglab-mcp.exe`, `actingctl.exe` and
//!   `actingcommand-actingd.exe` processes with their paths and command lines (a hidden CIM query
//!   of the kind the Lab's own probe runs, `crates/lab-rescue/src/install/host.rs:236-250`);
//!   whether this console runs elevated; and whether another console, in any session, holds the
//!   root's add mutex ([`add_mutex_name`]).
//!
//! **Who may be at work under the root** ([`Activity`]). An `actinglab.exe` of the root whose
//! command line is not an MCP server's child (`serve --stdio --front mcp`) is at work. The root's
//! `actinglab-mcp.exe` serves the rescue module's rows in its own process
//! (`apps/actinglab-mcp/src/tools.rs:69, 371-389`; `contracts/lab-two-entries.md:571-577`), and
//! before LAB-7 `actingctl.exe install …` runs them too (`contracts/install-cli.md:1128-1131`):
//! no command line shows what either does. So while an operation is unfinished, or an add's hold
//! is on, and one of them runs under the root, the operation may still be going on: not known
//! ([`Pending::MaybeRunning`], [`LeftAdd::Unsure`]). An operation counts as stopped half-way only
//! when two reads of `op status`, one before the process query and one after it, name the same
//! unfinished operation, nothing ran under the root in between, and its journal has not ended
//! ([`Pending::StoppedHalfway`]).
//!
//! What the Runtime says, its state, the `idle.action` in effect and its pauses, is the caller's:
//! the console's own reads, passed in as [`RuntimeNow`].
//!
//! **A read that fails is not known**, with its reason: never "none", never "passes" (#492 design
//! §3). So is an answer that lacks a member it must have, a process list that is empty, and a
//! file or folder whose metadata cannot be read. It greys the button as an unmet prerequisite does
//! ([`Gate::Unknown`]), and its reason goes to the caller's log. The prerequisites are [`Item`]s in the design's order, and the panel names
//! the first one not met ([`first_unmet`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_host::alias::{alias_issue, alias_limit, alias_problem, default_alias, longest_item_id, AliasIssue, MAX_ALIAS_BYTES};
use acui_host::child::{self, whole_line, OnHeld, OnTimeout, Spec};
use acui_host::digest::Hasher;
use acui_host::lab::{self, Answer, ACTINGLAB_EXE, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_host::mumu::MumuInstance;
use acui_host::occupancy::{self, OtherRoot, UsedInstance, ACTINGD_EXE};
use acui_host::platform;
use acui_host::winpath::{drive_absolute, fold, network_or_device, same_path, within};
use actingcommand_contract::{BundleIndex, INSTANCE_ADDED_PAUSE_REASON, MAX_INSTANCE_ALIAS_BYTES, STANDARD_PACK_BUNDLE_FILE};
use actingcommand_runtime_config::{idle, member, IdleAction, STANDARD_PACKS_ROOT};
use serde_json::Value;

pub use acui_host::backends::{backend_problem, CAPTURE_BACKENDS, DEFAULT_BACKEND, TOUCH_BACKENDS};
pub use acui_host::{Lang, Said};

// The bounds at which a read-only Lab is ended. Each is well past the Lab's own bound on any program
// it starts, so the Lab is never ended while such a child still runs, which would leave the child
// behind with no one to end it.

/// `help` reads only the table its build embeds and starts nothing.
const HELP_TIMEOUT: Duration = Duration::from_secs(120);
/// `emulators` runs the live build's `actingd discover` and ends it at 60 s itself
/// (`contracts/lab-operations.json:3930`): three minutes more before the Lab is ended.
const EMULATORS_TIMEOUT: Duration = Duration::from_secs(240);
/// `op status` reads the root's journals and lists the processes under the root with a query it
/// ends at 60 s (`crates/lab-rescue/src/install/host.rs:27-28, 236-250`): two minutes more.
const STATUS_TIMEOUT: Duration = Duration::from_secs(180);
/// The process query's bound, the watchdog's; the query is this console's own child.
const PROCESS_QUERY_TIMEOUT: Duration = Duration::from_secs(60);

/// The root's configuration file.
pub const CONFIG_FILE: &str = "actingd.config.json";
/// The live build's defaults file, below `runtime\`, which names a key's default.
pub const DEFAULTS_FILE: &str = "actingd.defaults.json";
/// A build half's manifest.
pub const MANIFEST_FILE: &str = "BUILD-MANIFEST.json";
/// A game root's applications table and schedule.
pub const APPLICATIONS_FILE: &str = "applications.json";
pub const SCHEDULE_FILE: &str = "schedule.json";
/// The `actingd-config` revision of an entry's `start_paused` (Runtime 0.12.60).
pub const START_PAUSED_CONFIG_REVISION: u64 = 31;
/// The parameters `help instance add` must name: the ones the console passes. `application_id`
/// is left out on purpose: the Lab takes the one the game declares (`instance_add.rs:441-449`).
pub const ADD_PARAMS: [&str; 6] = ["alias", "game", "server", "mumu_index", "touch_backend", "capture_backend"];
/// The programs that may serve the rescue module's rows in their own process, out of sight of any
/// command line: the Lab's MCP server, and `actingctl install` until LAB-7.
pub const RESCUE_HOSTS: [&str; 2] = ["actinglab-mcp.exe", "actingctl.exe"];
/// The start of the reason of the hold an add takes on the other instances, `lab-instance-<ms>`
/// (`crates/lab-rescue/src/rescue.rs:684-685, 1519`).
pub const ADD_HOLD_PREFIX: &str = "lab-instance-";
/// What the cmd line a watchdog's manual start builds cannot carry: a root holding one of them
/// cannot be restarted from here (`watchdog_wmi_path_unsafe`, `install/host.rs:473-476, 520`).
pub const CMD_UNSAFE: [char; 8] = ['&', '|', '<', '>', '^', '%', '!', '"'];

/// What the console knows of the root's Runtime, from its own reads (the workbench's `Link`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeNow {
    /// No `Status` read has come back yet.
    Unknown,
    /// It answers: an add restarts it (the running path).
    Online(Online),
    /// None runs: an add only writes the file (the stopped path).
    Stopped,
    /// One is there and does not answer: stopping, or busy for now.
    NoAnswer,
    /// Its state was read with something wrong rather than merely down.
    Trouble,
    /// The Runtime that runs is not this root's.
    NotThisRoot,
    /// The thread that reads its state is gone.
    ThreadFailed,
    /// This console is starting it, or unlocking it.
    Starting,
}

/// What a running Runtime tells the console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Online {
    /// Its process, as its `Status` names it.
    pub pid: u32,
    /// The section's `idle.action` in effect; why it is not known otherwise.
    pub idle_action: Result<String, Said>,
    /// Every scheduling pause its newest `Status` shows; why they are not known otherwise.
    pub pauses: Result<Vec<SeenPause>, Said>,
}

/// One scheduling pause the Runtime shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenPause {
    /// The instance it holds; `None` for the global pause.
    pub alias: Option<String>,
    pub reason: String,
}

/// What [`read_panel`] is asked about.
#[derive(Debug, Clone)]
pub struct Ask<'a> {
    /// The installation folder the console belongs to.
    pub root: &'a Path,
    pub runtime: RuntimeNow,
    /// This console is adding an instance to the root itself (it holds the root's add mutex, so it
    /// is not looked up).
    pub adding_here: bool,
}

/// Which way an add would go, by the Runtime's state now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddPath {
    /// The Runtime runs: the others are held, it restarts with the new entry.
    Running,
    /// No Runtime: the file alone changes, the new entry starting paused.
    Stopped,
}

/// The prerequisites of the add, in the order the panel names the first one not met (#492 design
/// §3, items 1 to 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {
    /// The root's Lab is there and takes `instance add` and `emulators` as the console calls them;
    /// for the stopped path, it and the live build write and take `start_paused`.
    Lab,
    /// A single-location root the installer adopted.
    Layout,
    /// A configuration the Lab's `instance add` can compose a candidate from: it reads, its
    /// `install` section and `state_root` pass, it has the two instance lists and a `policy`
    /// (with no instance yet, one a first row can be written into).
    Config,
    /// No installer operation in progress or stopped half-way, no Lab working under the root, and
    /// no add left half-done (#492 design §8).
    NoOperation,
    /// No other add on this machine: not in this console, not in another console on this root.
    OneAdd,
    /// The Runtime's state is settled: running, or stopped.
    RuntimeSettled,
    /// The idle action is not `stop_emulator`, which the new entry could not carry.
    IdleAction,
    /// No emulator is starting, and the list of emulators reads.
    EmulatorsSettled,
    /// The Runtime and the console run as one user with one elevation, and (running path) the root's
    /// path can be restarted from.
    SameUser,
    /// There is an emulator and a game to choose.
    Choices,
}

/// Where one prerequisite stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    Met,
    /// Not met: the sentence the panel shows.
    Unmet(Said),
    /// Not known: a read failed; the sentence says what and why.
    Unknown(Said),
}

impl Gate {
    pub fn met(&self) -> bool {
        matches!(self, Self::Met)
    }

    /// The sentence of a gate not met or not known.
    pub fn said(&self) -> Option<&Said> {
        match self {
            Self::Met => None,
            Self::Unmet(said) | Self::Unknown(said) => Some(said),
        }
    }
}

/// The first prerequisite, in [`Item`]'s order, that is not met or not known; `None` when every
/// one is met.
pub fn first_unmet(gates: &[(Item, Gate)]) -> Option<&(Item, Gate)> {
    gates.iter().filter(|(_, gate)| !gate.met()).min_by_key(|(item, _)| *item)
}

/// The root's Lab, as looked for.
#[derive(Debug, Clone)]
pub enum LabLook {
    Found(LabFound),
    /// Neither place holds it: the places looked at ([`lab_places`]).
    Missing(Vec<PathBuf>),
    /// A place could not be looked at: why.
    Unknown(Said),
}

impl LabLook {
    /// The Lab's program, when it was found.
    pub fn program(&self) -> Option<&Path> {
        match self {
            Self::Found(found) => Some(found.program.as_path()),
            Self::Missing(_) | Self::Unknown(_) => None,
        }
    }
}

/// The root's Lab.
#[derive(Debug, Clone)]
pub struct LabFound {
    pub program: PathBuf,
    /// What its `help instance add` and `help emulators` lack of what the console calls (each
    /// `<row> <parameter>`, or `<row>` for a row its `help` refuses or answers only a shorter
    /// beginning of); empty when nothing. Why the Lab's answer is not known otherwise.
    pub lacking: Result<Vec<String>, Said>,
    /// Whether it and the live build declare `start_paused` (the stopped path needs both).
    pub starts_paused: Result<bool, Said>,
}

/// One installer operation as `op status` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub operation_id: String,
    /// `config_replace`, `release_hold`, …
    pub kind: String,
    /// The code it ended with; `None` for one not finished.
    pub result: Option<String>,
}

/// The installation's state as `op status` answers it; an answer that lacks one of these members
/// is not known, never "none" (`crates/lab-rescue/src/install/status.rs:320-339`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallStatus {
    /// `single`, `ab` or `unknown`.
    pub layout: String,
    pub adopted: bool,
    /// `install\current.json`'s operation; `None` when the answer says `null`.
    pub unfinished: Option<Operation>,
    /// The newest finished operations first (at most five).
    pub last_operations: Vec<Operation>,
}

/// Who may be at work under the root (see the module's description).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    /// The root's `actinglab.exe` processes at work: every one but an MCP server's child.
    pub labs: Vec<u32>,
    /// The root's `actinglab-mcp.exe` and `actingctl.exe` processes ([`RESCUE_HOSTS`]), either of
    /// which may run a rescue row in its own process.
    pub hosts: Vec<u32>,
}

/// Where the root's unfinished installer operation stands, by two reads of `op status` around the
/// process query.
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    /// None is unfinished: none at the first read, or none any more at the second.
    None,
    /// A Lab is at work under the root ([`Activity::labs`]): in progress. Its journal.
    Running { operation: Operation, journal: Value },
    /// No Lab, but a rescue host runs under the root ([`Activity::hosts`]): it may still be going on.
    MaybeRunning { operation: Operation, journal: Value, hosts: Vec<u32> },
    /// The second read names another unfinished operation than the first.
    Changing,
    /// Both reads name it, nothing ran under the root in between, and its journal has not ended:
    /// stopped half-way.
    StoppedHalfway { operation: Operation, journal: Value },
    /// Both reads name it, but its journal has ended (its own end, or its undo's): only
    /// `current.json` was not retired, which the Lab still refuses a new operation for.
    Ended { operation: Operation, journal: Value },
}

/// What the root's configuration file holds for the panel.
#[derive(Debug, Clone)]
pub struct RootConfig {
    pub document: Value,
    /// Every alias in use: the entries' `alias` and the policy rows' `instance_id`, the two places
    /// the Lab compares (`instance_add.rs:415-424`).
    pub taken: BTreeSet<String>,
    /// The emulators the entries bind, by index, name or adb port.
    pub bindings: Vec<UsedInstance>,
    /// `standard_packs.root`, a relative one against the root.
    pub packs_root: Option<PathBuf>,
    /// The section's `idle.action` the file gives, its default the live build's defaults file's.
    pub idle_action: Result<String, Said>,
    /// Why the Lab's `instance add` would refuse the file before writing anything; `None` when it
    /// would not.
    pub unfit: Option<Said>,
}

/// Who an emulator is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Take {
    /// Nobody: it can be chosen.
    Free,
    /// An entry of this root binds it, under this alias.
    BoundHere(String),
    /// Another installation binds it.
    UsedElsewhere { root: String, alias: String },
}

impl Take {
    /// The words beside a row that cannot be chosen.
    pub fn said(&self) -> Option<Said> {
        match self {
            Self::Free => None,
            Self::BoundHere(alias) => Some(Said::new(format!("已绑定：{alias}"), format!("Bound: {alias}"))),
            Self::UsedElsewhere { root, alias } => Some(Said::new(
                format!("被另一个安装使用（{root}，{alias}）"),
                format!("Used by another installation ({root}, {alias})"),
            )),
        }
    }
}

/// One emulator as the Lab lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorRow {
    pub index: u16,
    pub name: String,
    pub running: bool,
    pub adb_port: Option<u16>,
    pub android_version: Option<String>,
    pub take: Take,
}

impl EmulatorRow {
    /// Running without its adb port yet: still starting (`contracts/provider-startup.md:87-95`).
    pub fn starting(&self) -> bool {
        self.running && self.adb_port.is_none()
    }
}

/// One server of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerChoice {
    pub server: String,
    pub label: String,
    /// The id `applications.json` declares, which the Lab writes.
    pub application_id: String,
}

/// One game of the standard-pack root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameChoice {
    /// The game's folder, the configuration's `game_id`.
    pub game: String,
    /// `applications.json`'s `label`, else the folder.
    pub label: String,
    pub servers: Vec<ServerChoice>,
    /// The most bytes an alias of this game may take (its `schedule.json`'s longest id).
    pub alias_limit: usize,
    /// The aliases this game's instances have now.
    pub aliases: Vec<String>,
    /// The touch and capture backends the panel offers first ([`default_backends`]).
    pub backends: (String, String),
    /// Why it cannot be chosen; `None` when it can.
    pub blocked: Option<Said>,
}

impl GameChoice {
    /// The one server to choose before a person does: the only one.
    pub fn only_server(&self) -> Option<&ServerChoice> {
        match self.servers.as_slice() {
            [server] => Some(server),
            _ => None,
        }
    }
}

/// An add an earlier console left (#492 design §8): a console that crashed, was ended or signed
/// out while its Lab added.
#[derive(Debug, Clone, PartialEq)]
pub enum LeftAdd {
    /// An add's Lab still runs under the root: shown as adding, and followed.
    Running { operation_id: Option<String> },
    /// An add may still be going on in a rescue host under the root ([`RESCUE_HOSTS`]), which no
    /// command line shows: not known, so neither interrupted nor left with its hold.
    Unsure { operation_id: Option<String>, why: Said },
    /// Its `config_replace` operation is unfinished and no Lab runs: interrupted.
    Interrupted { operation_id: String, journal: Value },
    /// The Runtime shows the add's hold (`lab-instance-<ms>`) and no Lab runs. The add's own
    /// operation, when one of the last ones is it, with its journal; a `release_hold` of the same
    /// reason, when one of the last ones is; whether the new alias has its `instance.added` pause
    /// (`None`: no journal names the alias).
    HoldLeft {
        reason: String,
        add: Option<(String, Value)>,
        release: Option<Operation>,
        new_paused: Option<bool>,
    },
    /// The Runtime is stopped and the newest operation is an add that swapped the file and did not
    /// end done.
    FailedStopped { operation_id: String, journal: Value },
}

impl LeftAdd {
    /// What it makes of prerequisite 4: unknown when [`LeftAdd::Unsure`], else not met.
    pub fn gate(&self) -> Gate {
        match self {
            Self::Unsure { why, .. } => Gate::Unknown(why.clone()),
            other => Gate::Unmet(other.said()),
        }
    }

    /// The panel's sentence for it.
    pub fn said(&self) -> Said {
        match self {
            Self::Running { operation_id } => operation_running(operation_id.as_deref()),
            Self::Unsure { why, .. } => why.clone(),
            Self::Interrupted { operation_id, .. } => Said::new(
                format!("上一次添加在半路中断了（编号 {operation_id}），看门狗在这期间不管 Runtime。先把它处理完。"),
                format!("The last add was interrupted half-way (operation {operation_id}); meanwhile the watchdog leaves the Runtime alone. Deal with it first."),
            ),
            Self::HoldLeft { reason, .. } => Said::new(
                format!("上一次添加停在半路，其他应用还被按住（{reason}）。先把它处理完。"),
                format!("The last add stopped half-way and the other applications are still held ({reason}). Deal with it first."),
            ),
            Self::FailedStopped { operation_id, .. } => Said::new(
                format!("上一次添加没有做完（编号 {operation_id}）：新应用已经写进配置，Runtime 没在运行。先把它处理完。"),
                format!("The last add did not finish (operation {operation_id}): the new application is in the configuration and the Runtime is not running. Deal with it first."),
            ),
        }
    }
}

/// Everything the panel shows.
#[derive(Debug, Clone)]
pub struct Panel {
    pub root: PathBuf,
    /// The way an add would go now; `None` while the Runtime's state is not settled.
    pub path: Option<AddPath>,
    pub lab: LabLook,
    /// The newest `op status` read: the second when one was made and read, else the first.
    pub install: Result<InstallStatus, Said>,
    pub activity: Result<Activity, Said>,
    pub pending: Result<Pending, Said>,
    pub config: Result<RootConfig, Said>,
    pub emulators: Result<Vec<EmulatorRow>, Said>,
    pub games: Result<Vec<GameChoice>, Said>,
    /// What could not be read but stops nothing, shown in amber and logged: a scan's notes, a game
    /// folder that does not read.
    pub notes: Vec<Said>,
    pub left: Result<Option<LeftAdd>, Said>,
    /// Every prerequisite, in [`Item`]'s order.
    pub gates: Vec<(Item, Gate)>,
}

impl Panel {
    /// The prerequisite the panel names: the first not met.
    pub fn blocker(&self) -> Option<&(Item, Gate)> {
        first_unmet(&self.gates)
    }

    /// The aliases in use; none when the configuration did not read.
    pub fn taken(&self) -> BTreeSet<String> {
        self.config.as_ref().map(|config| config.taken.clone()).unwrap_or_default()
    }

    /// The one game to choose before a person does: the only one that can be chosen.
    pub fn only_game(&self) -> Option<&GameChoice> {
        let games = self.games.as_ref().ok()?;
        let mut open = games.iter().filter(|game| game.blocked.is_none());
        let first = open.next()?;
        open.next().is_none().then_some(first)
    }
}

/// Reads everything the panel shows, read only (see the module's description). Each failed read
/// and each note goes to `log`, once. It runs programs and waits for them: call it off the window's
/// thread.
pub fn read_panel(ask: &Ask<'_>, log: &mut dyn FnMut(Said)) -> Panel {
    let root = ask.root;
    let path = add_path(&ask.runtime);
    let mut notes = Vec::new();
    let lab = match look_for_lab(root) {
        Ok(Some(program)) => LabLook::Found(LabFound {
            lacking: lab_lacking(&program, root),
            starts_paused: starts_paused(&program, root),
            program,
        }),
        Ok(None) => LabLook::Missing(lab_places(root).to_vec()),
        Err(why) => LabLook::Unknown(why),
    };
    let program = lab.program().map(Path::to_path_buf);
    let first = match &program {
        Some(program) => read_status(program, root),
        None => Err(no_lab()),
    };
    let config = read_config(root);
    let listed = match &program {
        Some(program) => read_emulators(program, root),
        None => Err(no_lab()),
    };
    let others = other_roots(root, &mut |said: Said| notes.push(said));
    let emulators = listed.map(|listed| classify(listed, config.as_ref().ok(), &others));
    let games = match &config {
        Ok(config) => read_games(config, &mut notes),
        Err(why) => Err(why.clone()),
    };
    // The first `op status` above, the process query here, the second `op status` right after it.
    let processes = list_processes();
    let activity = match &processes {
        Ok(seen) => activity_under(seen, root),
        Err(why) => Err(why.clone()),
    };
    let (pending, install) = settle(program.as_deref(), root, first, &activity);
    let elevated = platform::elevated();
    let other_console = if ask.adding_here {
        Ok(false)
    } else {
        platform::mutex_exists(&add_mutex_name(root))
    };
    let left = read_left(program.as_deref(), root, &install, &pending, &activity, &ask.runtime, ask.adding_here);

    let gates = vec![
        (Item::Lab, lab_gate(&lab, path)),
        (Item::Layout, layout_gate(&install)),
        (Item::Config, config_gate(&config)),
        (Item::NoOperation, operation_gate(&install, &pending, &activity, &left)),
        (Item::OneAdd, one_add_gate(ask.adding_here, &other_console)),
        (Item::RuntimeSettled, runtime_gate(&ask.runtime)),
        (Item::IdleAction, idle_gate(&config, &ask.runtime)),
        (Item::EmulatorsSettled, emulators_gate(&emulators)),
        (Item::SameUser, same_user_gate(root, path, &ask.runtime, &processes, &elevated)),
        (Item::Choices, choices_gate(&emulators, &games)),
    ];

    let mut logged = BTreeSet::new();
    let mut tell = |said: &Said| {
        if logged.insert(said.to_string()) {
            log(said.clone());
        }
    };
    for note in &notes {
        tell(note);
    }
    for (_, gate) in &gates {
        if let Gate::Unknown(said) = gate {
            tell(said);
        }
    }
    if let Err(why) = &left {
        tell(why);
    }

    Panel {
        root: root.to_path_buf(),
        path,
        lab,
        install,
        activity,
        pending,
        config,
        emulators,
        games,
        notes,
        left,
        gates,
    }
}

// ---------------------------------------------------------------------------------------------
// Pure rules: the alias, the servers, the backends.

/// An application id the configuration's assembly takes, its rule and no stricter one: not blank,
/// at most 256 bytes, no control character (`instance_add.rs:124-128`).
pub fn application_id_form(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_INSTANCE_ALIAS_BYTES && !text.chars().any(char::is_control)
}

/// A game folder's name the Lab takes: 1 to 128 bytes of `[a-z0-9._-]`, not `.` or `..`
/// (`instance_add.rs:139-152`).
pub fn game_word(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text != "."
        && text != ".."
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte))
}

/// The servers a game offers: each server a pack of its bundle names (`bundle_servers`, in any
/// order, repeated or not) for which `applications` (the game's `applications.json`) declares an
/// application id the configuration takes, by the servers' keys; each with the server's `label`,
/// else its key. The Lab refuses every other (`instance_add.rs:544-592`).
pub fn servers_offered(bundle_servers: &[String], applications: &Value) -> Vec<ServerChoice> {
    let named: BTreeSet<&str> = bundle_servers.iter().map(String::as_str).collect();
    named
        .into_iter()
        .filter_map(|server| {
            let entry = applications.get("servers")?.get(server)?;
            let application_id = entry
                .get("application_id")
                .and_then(Value::as_str)
                .filter(|id| application_id_form(id))?;
            let label = entry
                .get("label")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|label| !label.is_empty())
                .unwrap_or(server);
            Some(ServerChoice {
                server: server.to_owned(),
                label: label.to_owned(),
                application_id: application_id.to_owned(),
            })
        })
        .collect()
}

/// Whether `entry` names `key` with a value other than `null`.
fn names(entry: &Value, key: &str) -> bool {
    entry.get(key).is_some_and(|value| !value.is_null())
}

/// The touch and capture backends the panel offers first for an instance of `game`: those of the
/// first emulator entry of `config` playing the same game (an entry bound by `instance_index` or
/// `instance_name`, with no `device`; its game the policy row of its alias names) whose pair an
/// emulator takes; else Nemu for both. A handset's pair is never copied: its capture may be one no
/// emulator takes (#492 design §5).
pub fn default_backends(config: &Value, game: &str) -> (String, String) {
    let games: BTreeMap<&str, &str> = policy_rows(config)
        .filter_map(|row| Some((row.get("instance_id")?.as_str()?, row.get("game_id")?.as_str()?)))
        .collect();
    for entry in config.get("instances").and_then(Value::as_array).into_iter().flatten() {
        if names(entry, "device") || !(names(entry, "instance_index") || names(entry, "instance_name")) {
            continue;
        }
        let Some(alias) = entry.get("alias").and_then(Value::as_str) else {
            continue;
        };
        if games.get(alias).copied() != Some(game) {
            continue;
        }
        let touch = entry.get("touch_backend").and_then(Value::as_str);
        let capture = entry.get("capture_backend").and_then(Value::as_str);
        if let (Some(touch), Some(capture)) = (touch, capture) {
            if backend_problem(touch, capture).is_none() {
                return (touch.to_owned(), capture.to_owned());
            }
        }
    }
    (DEFAULT_BACKEND.to_owned(), DEFAULT_BACKEND.to_owned())
}

/// The alias the panel offers for MuMu instance `index` playing a game (its display name `label`,
/// its folder `folder`, its alias limit `limit`): `acui_host::alias::default_alias`, and when
/// `taken` has it, the same with `-2`, `-3`, … after it, cut to stay within the limit.
pub fn offered_alias(label: &str, folder: &str, index: u16, limit: usize, taken: &BTreeSet<String>) -> String {
    let first = default_alias(label, folder, index, limit);
    if !taken.contains(&first) {
        return first;
    }
    for number in 2u32..=999 {
        let tail = format!("-{number}");
        let base = default_alias(label, folder, index, limit.saturating_sub(tail.len()));
        let candidate = format!("{base}{tail}");
        if !taken.contains(&candidate) && alias_issue(&candidate, limit).is_none() {
            return candidate;
        }
    }
    first
}

/// What is wrong with `alias` for the new instance of a game whose alias limit is `limit`, or
/// `None`: the wizard's rules and sentences, then a name in use (#492 design §6).
pub fn alias_trouble(alias: &str, limit: usize, taken: &BTreeSet<String>) -> Option<Said> {
    alias_problem(alias, limit).or_else(|| {
        taken
            .contains(alias)
            .then(|| Said::new("这个名字已经有应用在用。", "An application already uses this name."))
    })
}

/// Why no instance can be added to a game because of a name one of its instances has now
/// (`aliases`, the game's alias limit `limit`), or `None`. With two instances of one game, the
/// schedule names each copy of a rule `<id>@<alias>`, which holds no whitespace and is at most 128
/// bytes: an alias that breaks that stops the schedule from being composed (#492 design §6). A
/// leading `-` is left alone: it matters only for the new alias, as a word of the Lab's command
/// line.
pub fn existing_alias_trouble(aliases: &[String], limit: usize) -> Option<Said> {
    aliases.iter().find_map(|alias| {
        let issue = alias_issue(alias, limit)?;
        // On purpose against the #492 design §6, which runs every rule of `alias_issue` here: a
        // leading `-` makes a name unusable only as a word of the Lab's command line, which an
        // existing instance's alias never is when another is added, while the schedule's
        // `<id>@<alias>` takes it. Refusing it would stop adds for no reason.
        if issue == AliasIssue::LeadingDash {
            return None;
        }
        let shown = if issue == AliasIssue::Control {
            alias.escape_debug().to_string()
        } else {
            alias.clone()
        };
        let reason = issue.reason();
        Some(Said::new(
            format!(
                "这个游戏已有的应用「{shown}」{}。再加一个同游戏的应用，调度会因为这个名字编不出来，所以先不让加。监控台现在还改不了应用名。",
                reason.zh
            ),
            format!(
                "This game's application \"{shown}\" has a name the schedule cannot take: {}. With a second application of the game the schedule could not be composed, so none can be added for now; the console cannot rename an application yet.",
                reason.en
            ),
        ))
    })
}

/// The name of the mutex a console holds while it adds an instance to `root`, which another
/// console looks up (#492 design §3 item 5): the root's path as Windows compares it, hashed, in
/// the `Global\` namespace, so that a console in another session sees it too. Looking it up only
/// opens it, never creates it ([`platform::mutex_exists`]: one another user's console holds and
/// this one may not open counts as there); only the console that adds creates it.
pub fn add_mutex_name(root: &Path) -> String {
    let mut hasher = Hasher::new();
    hasher
        .write_all(fold(&root.to_string_lossy()).as_bytes())
        .expect("a hash in memory takes every byte");
    let (digest, _) = hasher.finish();
    format!("Global\\ActingCommand-UI-add-instance-{}", &digest[..32])
}

/// The words for a phone: `instance add` takes an emulator only (`contracts/install-cli.md:
/// 820-827`).
pub fn phones_not_here() -> Said {
    Said::new("手机上的应用现在不能从这里添加。", "An application on a phone cannot be added here yet.")
}

// ---------------------------------------------------------------------------------------------
// The gates.

fn add_path(runtime: &RuntimeNow) -> Option<AddPath> {
    match runtime {
        RuntimeNow::Online(_) => Some(AddPath::Running),
        RuntimeNow::Stopped => Some(AddPath::Stopped),
        _ => None,
    }
}

fn no_lab() -> Said {
    Said::new("没有 Lab，读不了", "there is no Lab to read with")
}

fn operation_running(operation_id: Option<&str>) -> Said {
    match operation_id {
        Some(id) => Said::new(
            format!("有一次 Lab 操作正在进行（编号 {id}），等它做完再添加。"),
            format!("A Lab operation is in progress (operation {id}); add once it is done."),
        ),
        None => Said::new(
            "有一次 Lab 操作正在进行，等它做完再添加。",
            "A Lab operation is in progress; add once it is done.",
        ),
    }
}

fn lab_gate(lab: &LabLook, path: Option<AddPath>) -> Gate {
    let found = match lab {
        LabLook::Missing(looked) => {
            return Gate::Unmet(
                Said::new(
                    "这个安装里找不到 Lab，不能从这里添加。",
                    "This installation has no Lab, so nothing can be added from here.",
                )
                .with(looked.iter().map(|place| place.display().to_string()).collect::<Vec<_>>().join(", ")),
            )
        }
        LabLook::Unknown(why) => return Gate::Unknown(why.clone()),
        LabLook::Found(found) => found,
    };
    match &found.lacking {
        Err(why) => return Gate::Unknown(why.clone()),
        Ok(lacking) if !lacking.is_empty() => {
            let lacking = lacking.join(", ");
            return Gate::Unmet(Said::new(
                format!("这个安装的 Lab 不支持从这里添加应用（缺少 {lacking}）。"),
                format!("This installation's Lab cannot add an application from here (it lacks {lacking})."),
            ));
        }
        Ok(_) => {}
    }
    if path != Some(AddPath::Stopped) {
        return Gate::Met;
    }
    match &found.starts_paused {
        Ok(true) => Gate::Met,
        Ok(false) => Gate::Unmet(Said::new(
            "这个安装的 Lab 或 Runtime 早于 0.12.60，Runtime 停着时不能从这里添加；先启动 Runtime。",
            "This installation's Lab or Runtime is older than 0.12.60, which cannot add while the Runtime is stopped; start the Runtime first.",
        )),
        Err(why) => Gate::Unknown(
            Said::new(
                "读不出这个安装的 Lab 是哪一版，Runtime 停着时先不让加",
                "which version this installation's Lab is cannot be read, so nothing is added while the Runtime is stopped",
            )
            .with_said(why),
        ),
    }
}

fn layout_gate(install: &Result<InstallStatus, Said>) -> Gate {
    match install {
        Err(why) => Gate::Unknown(why.clone()),
        Ok(status) if status.layout == "single" && status.adopted => Gate::Met,
        Ok(_) => Gate::Unmet(Said::new(
            "这个安装不是单目录布局，或还没被安装器接管，Lab 的添加应用用不了。",
            "This installation is not a single-location root, or the installer has not adopted it, so the Lab cannot add an application to it.",
        )),
    }
}

fn config_gate(config: &Result<RootConfig, Said>) -> Gate {
    match config {
        Err(why) => Gate::Unknown(why.clone()),
        Ok(config) => match &config.unfit {
            Some(why) => Gate::Unmet(why.clone()),
            None => Gate::Met,
        },
    }
}

/// An operation that may still go on inside a rescue host under the root.
fn maybe_running(operation_id: Option<&str>, hosts: &[u32]) -> Said {
    let pids = hosts.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
    let (zh, en) = match operation_id {
        Some(id) => (format!("（编号 {id}）"), format!(" (operation {id})")),
        None => (String::new(), String::new()),
    };
    Said::new(
        format!(
            "这个安装的 actinglab-mcp.exe 或 actingctl.exe 正在运行（进程 {pids}），一次 Lab 操作{zh}可能还在它里面进行，看不出有没有做完。等它停下，或稍后点「重读」。"
        ),
        format!(
            "This installation's actinglab-mcp.exe or actingctl.exe is running (pid {pids}), and a Lab operation{en} may still be going on inside it; whether it is done cannot be told. Wait for it to stop, or press \"Read Again\" later."
        ),
    )
}

fn changing() -> Said {
    Said::new(
        "两次读安装状态之间，没收尾的安装操作换了一个，状态还在变。稍后点「重读」。",
        "The unfinished installer operation changed between two reads of the installation's state, which is still changing. Press \"Read Again\" later.",
    )
}

fn operation_gate(
    install: &Result<InstallStatus, Said>,
    pending: &Result<Pending, Said>,
    activity: &Result<Activity, Said>,
    left: &Result<Option<LeftAdd>, Said>,
) -> Gate {
    if let Err(why) = install {
        return Gate::Unknown(why.clone());
    }
    let pending = match pending {
        Err(why) => return Gate::Unknown(why.clone()),
        Ok(pending) => pending,
    };
    match pending {
        Pending::None => {}
        Pending::Running { operation, .. } => {
            return Gate::Unmet(operation_running(Some(operation.operation_id.as_str())))
        }
        Pending::MaybeRunning { operation, hosts, .. } => {
            return Gate::Unknown(maybe_running(Some(operation.operation_id.as_str()), hosts))
        }
        Pending::Changing => return Gate::Unknown(changing()),
        Pending::StoppedHalfway { operation, .. } => {
            let id = &operation.operation_id;
            return Gate::Unmet(Said::new(
                format!("有一次安装操作停在半路（编号 {id}），先把它处理完。"),
                format!("An installer operation stopped half-way (operation {id}); deal with it first."),
            ));
        }
        Pending::Ended { operation, .. } => {
            let id = &operation.operation_id;
            return Gate::Unmet(Said::new(
                format!("有一次安装操作的记录已经结束，但还没收尾（编号 {id}），Lab 会先拒绝新的操作。先把它处理完。"),
                format!("An installer operation's journal has ended but it was not wrapped up (operation {id}), so the Lab refuses any other operation first. Deal with it first."),
            ));
        }
    }
    let activity = match activity {
        Err(why) => return Gate::Unknown(why.clone()),
        Ok(activity) => activity,
    };
    if !activity.labs.is_empty() {
        return Gate::Unmet(operation_running(None));
    }
    match left {
        Err(why) => Gate::Unknown(why.clone()),
        Ok(Some(left)) => left.gate(),
        Ok(None) => Gate::Met,
    }
}

fn one_add_gate(adding_here: bool, other_console: &Result<bool, Said>) -> Gate {
    if adding_here {
        return Gate::Unmet(Said::new(
            "这个监控台正在给这个安装添加应用。",
            "This console is adding an application to this installation.",
        ));
    }
    match other_console {
        Err(why) => Gate::Unknown(
            Said::new("读不出有没有别的监控台正在添加", "whether another console is adding cannot be read").with_said(why),
        ),
        Ok(true) => Gate::Unmet(Said::new(
            "另一个监控台窗口正在给这个安装添加应用。",
            "Another console window is adding an application to this installation.",
        )),
        Ok(false) => Gate::Met,
    }
}

fn runtime_gate(runtime: &RuntimeNow) -> Gate {
    let said = match runtime {
        RuntimeNow::Online(_) | RuntimeNow::Stopped => return Gate::Met,
        RuntimeNow::Unknown => Said::new("还在读取 Runtime 的状态，稍等。", "The Runtime's state is still being read; wait a moment."),
        RuntimeNow::NoAnswer => Said::new(
            "Runtime 正在停止或暂时没有回答，等它稳定下来再添加。",
            "The Runtime is stopping or not answering for now; add once it has settled.",
        ),
        RuntimeNow::Trouble => Said::new(
            "Runtime 的状态读出了问题（见顶栏），先处理那个再添加。",
            "Something is wrong with the Runtime's state (see the top bar); deal with that before adding.",
        ),
        RuntimeNow::NotThisRoot => Said::new(
            "现在在跑的 Runtime 不是这个安装的，不能从这里添加。",
            "The Runtime that runs is not this installation's, so nothing can be added from here.",
        ),
        RuntimeNow::ThreadFailed => Said::new(
            "监控台读取 Runtime 状态的线程停了，请重新打开监控台。",
            "The console's thread that reads the Runtime's state has stopped; open the console again.",
        ),
        RuntimeNow::Starting => Said::new("Runtime 正在启动，等它起来再添加。", "The Runtime is starting; add once it is up."),
    };
    Gate::Unmet(said)
}

/// `stop_emulator` in effect or in the file: the new entry would need `start_emulator`, which
/// `instance add` cannot write (`instance_add.rs:471-483`; `contracts/runtime-config.md`, the idle
/// action). Both are looked at while the Runtime runs, since the live build's check-config judges
/// the file.
fn idle_gate(config: &Result<RootConfig, Said>, runtime: &RuntimeNow) -> Gate {
    let mut values = vec![match config {
        Ok(config) => config.idle_action.clone(),
        Err(why) => Err(why.clone()),
    }];
    if let RuntimeNow::Online(online) = runtime {
        values.push(online.idle_action.clone());
    }
    let stop = IdleAction::StopEmulator.as_str();
    if values.iter().any(|value| value.as_deref() == Ok(stop)) {
        return Gate::Unmet(Said::new(
            "这个安装的空闲动作是「关模拟器」，而新应用现在还没法设成由 Runtime 开模拟器，所以暂时加不了。",
            "This installation's idle action is \"stop the emulator\", and a new application cannot be set to have its emulator started by the Runtime yet, so none can be added for now.",
        ));
    }
    match values.into_iter().find_map(Result::err) {
        Some(why) => Gate::Unknown(Said::new("读不出空闲动作", "the idle action cannot be read").with_said(&why)),
        None => Gate::Met,
    }
}

fn starting_said() -> Said {
    Said::new(
        "有模拟器正在启动，等它完全开好后点「重读」。",
        "An emulator is starting; once it is fully up, press \"Read Again\".",
    )
}

fn emulators_gate(emulators: &Result<Vec<EmulatorRow>, Said>) -> Gate {
    match emulators {
        Err(why) => Gate::Unknown(starting_said().with_said(why)),
        Ok(rows) if rows.iter().any(EmulatorRow::starting) => Gate::Unmet(starting_said()),
        Ok(_) => Gate::Met,
    }
}

fn identity_said() -> Said {
    Said::new(
        "Runtime 和监控台不是同一个 Windows 用户、同一种权限在运行。从这里添加会让重启后的 Runtime 换成监控台的身份，所以先不让加。",
        "The Runtime and the console do not run as the same Windows user with the same rights. Adding from here would restart the Runtime as the console's user, so it is not allowed for now.",
    )
}

fn same_user_gate(
    root: &Path,
    path: Option<AddPath>,
    runtime: &RuntimeNow,
    processes: &Result<Vec<ProcessSeen>, Said>,
    elevated: &Result<bool, Said>,
) -> Gate {
    match elevated {
        Err(why) => return Gate::Unknown(why.clone()),
        Ok(true) => return Gate::Unmet(identity_said()),
        Ok(false) => {}
    }
    if let RuntimeNow::Online(online) = runtime {
        let seen = match processes {
            Err(why) => return Gate::Unknown(why.clone()),
            Ok(seen) => seen,
        };
        let actingd = seen
            .iter()
            .find(|process| process.pid == online.pid && process.name.eq_ignore_ascii_case(ACTINGD_EXE));
        match actingd {
            None => {
                return Gate::Unknown(
                    Said::new("进程列表里找不到在跑的 Runtime", "the running Runtime is not in the process list")
                        .with(format!("pid {}", online.pid)),
                )
            }
            Some(process) => match &process.path {
                None => return Gate::Unmet(identity_said()),
                Some(image) if !within(image, &root.to_string_lossy()) => {
                    return Gate::Unknown(
                        Said::new("在跑的 Runtime 的程序不在这个安装里", "the running Runtime's program is not in this installation")
                            .with(format!("pid {}: {image}", online.pid)),
                    )
                }
                Some(_) => {}
            },
        }
    }
    if path == Some(AddPath::Running) && root.to_string_lossy().contains(CMD_UNSAFE) {
        return Gate::Unmet(Said::new(
            "安装路径里有特殊字符，看门狗没法从这里重启 Runtime，不能添加。",
            "The installation's path holds a special character, so the watchdog cannot restart the Runtime from here, and nothing can be added.",
        ));
    }
    Gate::Met
}

fn choices_gate(emulators: &Result<Vec<EmulatorRow>, Said>, games: &Result<Vec<GameChoice>, Said>) -> Gate {
    match emulators {
        Err(why) => return Gate::Unknown(why.clone()),
        Ok(rows) if !rows.iter().any(|row| row.take == Take::Free) => {
            return Gate::Unmet(Said::new(
                "这台机器上的 MuMu 模拟器都已经绑了应用，或被别的安装占着。先在 MuMu 里新建一个；如果打开了它，等它完全开好，再点「重读」。",
                "Every MuMu emulator on this machine is bound to an application already, or used by another installation. Create one in MuMu first; if you start it, wait until it is fully up, then press \"Read Again\".",
            ))
        }
        Ok(_) => {}
    }
    match games {
        Err(why) => Gate::Unknown(why.clone()),
        Ok(games) if games.is_empty() => Gate::Unmet(Said::new(
            "这个安装里没有装任何游戏的标准包，没法添加应用。",
            "No game's standard pack is installed here, so no application can be added.",
        )),
        Ok(games) => match games.iter().find(|game| game.blocked.is_none()) {
            Some(_) => Gate::Met,
            None => Gate::Unmet(games.iter().find_map(|game| game.blocked.clone()).unwrap_or_else(|| {
                Said::new("没有能选的游戏。", "There is no game to choose.")
            })),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// The Lab.

/// Where the root's Lab may be: `tools\` now, `runtime\` after LAB-7 (`crates/lab-ops/src/
/// locate.rs:11-19`).
pub fn lab_places(root: &Path) -> [PathBuf; 2] {
    [lab::actinglab(root), root.join("runtime").join(ACTINGLAB_EXE)]
}

/// The first of [`lab_places`] that is a file; `None` when neither is there. A place whose metadata
/// cannot be read, for any reason but its absence, makes the answer not known.
fn look_for_lab(root: &Path) -> Result<Option<PathBuf>, Said> {
    for place in lab_places(root) {
        match fs::metadata(&place) {
            Ok(metadata) if metadata.is_file() => return Ok(Some(place)),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Said::new("查不了这个安装的 Lab 在不在", "whether this installation's Lab is there cannot be told")
                    .with(format!("{}: {error}", place.display())))
            }
        }
    }
    Ok(None)
}

/// `<program> --json <words…>` as `Lab-救急` in the root, ended at `timeout`. An answer whose
/// pipes another process held is taken only with its result line whole (`acui_host::child`).
fn run_lab(program: &Path, root: &Path, words: &[&str], timeout: Duration) -> Result<Answer, Said> {
    let mut spec = Spec::new(program)
        .arg("--json")
        .env(INITIATOR_VARIABLE, RESCUE_INITIATOR)
        .cwd(root);
    for word in words {
        spec = spec.arg(*word);
    }
    let answer = lab::answer_or_left(&spec, timeout, OnTimeout::End, OnHeld::Take).map_err(|failed| failed.reason)?;
    if answer.held && whole_line(&answer.stdout).is_none() {
        return Err(Said::new(
            "Lab 已经结束，但它的输出被别的进程占着，回答不完整",
            "the Lab has ended, but another process holds its output and its answer is not whole",
        )
        .with(&answer.command));
    }
    Ok(answer)
}

/// The answer's line when it is a success; `what`, with its reason, otherwise.
fn answered_line(answer: &Answer, what: Said) -> Result<&Value, Said> {
    match &answer.line {
        Some(line) if answer.ok() => Ok(line),
        _ => Err(what.with(answer.reason())),
    }
}

/// The parameters `help <row>`'s answer names for `row`: `Ok(Some(…))` when it describes the row;
/// `Ok(None)` when the Lab lacks it, that is when `help` answers a shorter beginning of the words
/// (another command, or a group) or refuses the words as its unknown word, `validation_failed`
/// with `argument_problem` `unknown` (`apps/actinglab/src/cli_help.rs:568-591`,
/// `apps/actinglab/src/cli_module.rs:264-288`). Every other answer (a crash, exit 2, an operation
/// table that does not read, a line of another shape) is not known, with the answer's reason.
fn help_row(answer: &Answer, row: &str) -> Result<Option<Vec<String>>, Said> {
    let unknown = || {
        Said::new(
            format!("问不了这个安装的 Lab 有没有 {row}"),
            format!("whether this installation's Lab has {row} cannot be told"),
        )
        .with(answer.reason())
    };
    let line = answer.line.as_ref().ok_or_else(unknown)?;
    if answer.ok() {
        if let Some(command) = line.get("command") {
            if command.get("name").and_then(Value::as_str) != Some(row) {
                return Ok(None);
            }
            let params = command.get("params").and_then(Value::as_array).ok_or_else(unknown)?;
            return params
                .iter()
                .map(|param| param.get("name").and_then(Value::as_str).map(str::to_owned))
                .collect::<Option<Vec<String>>>()
                .map(Some)
                .ok_or_else(unknown);
        }
        if line.get("group").is_some_and(Value::is_string) {
            return Ok(None);
        }
        return Err(unknown());
    }
    let refused_word = answer.code == Some(1)
        && line.pointer("/outcome/code").and_then(Value::as_str) == Some("validation_failed")
        && [line.pointer("/details/argument_problem"), line.pointer("/outcome/values/argument_problem")]
            .into_iter()
            .flatten()
            .any(|problem| problem.as_str() == Some("unknown"));
    if refused_word {
        Ok(None)
    } else {
        Err(unknown())
    }
}

fn lab_lacking(program: &Path, root: &Path) -> Result<Vec<String>, Said> {
    let add = run_lab(program, root, &["help", "instance", "add"], HELP_TIMEOUT)?;
    let emulators = run_lab(program, root, &["help", "emulators"], HELP_TIMEOUT)?;
    let mut lacking = Vec::new();
    match help_row(&add, "instance add")? {
        None => lacking.push("instance add".to_owned()),
        Some(params) => {
            for wanted in ADD_PARAMS {
                if !params.iter().any(|have| have == wanted) {
                    lacking.push(format!("instance add {wanted}"));
                }
            }
        }
    }
    if help_row(&emulators, "emulators")?.is_none() {
        lacking.push("emulators".to_owned());
    }
    Ok(lacking)
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
}

/// The JSON document of the file at `path`.
fn read_json(path: &Path) -> Result<Value, Said> {
    let bytes = fs::read(path)
        .map_err(|error| Said::new("文件读不出", "a file cannot be read").with(format!("{}: {error}", path.display())))?;
    serde_json::from_slice(strip_bom(&bytes))
        .map_err(|error| Said::new("文件读不懂", "a file does not parse").with(format!("{}: {error}", path.display())))
}

/// The highest `actingd-config` revision the manifest in `dir` declares.
fn config_revision(dir: &Path) -> Result<u64, Said> {
    let path = dir.join(MANIFEST_FILE);
    let manifest = read_json(&path)?;
    manifest
        .pointer("/interfaces/speaks/actingd-config/1")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            Said::new("构建清单没有声明 actingd-config 接口", "the build manifest declares no actingd-config interface")
                .with(path.display())
        })
}

fn starts_paused(program: &Path, root: &Path) -> Result<bool, Said> {
    let lab_dir = program.parent().unwrap_or(root);
    let runtime_dir = root.join("runtime");
    let lab = config_revision(lab_dir)?;
    let live = if same_path(&lab_dir.to_string_lossy(), &runtime_dir.to_string_lossy()) {
        lab
    } else {
        config_revision(&runtime_dir)?
    };
    Ok(lab >= START_PAUSED_CONFIG_REVISION && live >= START_PAUSED_CONFIG_REVISION)
}

/// An operation of `op status`: its id and kind, both text, and its result code when it has one.
fn operation_of(value: &Value) -> Option<Operation> {
    Some(Operation {
        operation_id: value.get("operation_id")?.as_str()?.to_owned(),
        kind: value.get("kind")?.as_str()?.to_owned(),
        result: value.get("result").and_then(Value::as_str).map(str::to_owned),
    })
}

/// `op status` without an operation id: every member the panel reads, or not known.
fn read_status(program: &Path, root: &Path) -> Result<InstallStatus, Said> {
    let answer = run_lab(program, root, &["op", "status"], STATUS_TIMEOUT)?;
    let line = answered_line(&answer, Said::new("Lab 读不出这个安装的状态", "the Lab cannot read this installation's state"))?;
    let lacks = |member: &str| {
        Said::new(
            format!("Lab 的 op status 回答缺少或写错了 {member}"),
            format!("the Lab's op status answer lacks {member}, or has it of another shape"),
        )
        .with(answer.reason())
    };
    let layout = line.get("layout").and_then(Value::as_str).ok_or_else(|| lacks("layout"))?;
    let adopted = line.get("adopted").and_then(Value::as_bool).ok_or_else(|| lacks("adopted"))?;
    let unfinished = match line.get("unfinished") {
        None => return Err(lacks("unfinished")),
        Some(Value::Null) => None,
        Some(current) => Some(operation_of(current).ok_or_else(|| lacks("unfinished"))?),
    };
    let last_operations = line
        .get("last_operations")
        .and_then(Value::as_array)
        .ok_or_else(|| lacks("last_operations"))?
        .iter()
        .map(|operation| operation_of(operation).ok_or_else(|| lacks("last_operations")))
        .collect::<Result<Vec<Operation>, Said>>()?;
    Ok(InstallStatus {
        layout: layout.to_owned(),
        adopted,
        unfinished,
        last_operations,
    })
}

/// Whether an operation's journal has ended, as the installer reads it: its undo's end when an undo
/// began, else its own (`crates/lab-rescue/src/install/journal.rs:623-628`); a journal without the
/// members is not known.
fn journal_ended(journal: &Value) -> Result<bool, Said> {
    let lacks = |member: &str| {
        Said::new(format!("操作记录缺少 {member}"), format!("the operation's journal lacks {member}"))
    };
    let finished = |record: &Value| match record.get("finished_at_unix_ms") {
        Some(Value::Null) => Ok(false),
        Some(at) if at.is_u64() => Ok(true),
        _ => Err(lacks("finished_at_unix_ms")),
    };
    match journal.get("undo") {
        Some(Value::Null) => finished(journal),
        Some(undo) if undo.is_object() => finished(undo),
        _ => Err(lacks("undo")),
    }
}

/// Whether a journal is an add's: a `config_replace` whose input names `instance_add`
/// (`crates/lab-rescue/src/install/config_swap.rs:113-117, 245-252`); a journal without inputs is
/// not known.
fn journal_adds(journal: &Value) -> Result<bool, Said> {
    let inputs = journal
        .get("inputs")
        .filter(|inputs| inputs.is_object())
        .ok_or_else(|| Said::new("操作记录缺少 inputs", "the operation's journal lacks inputs"))?;
    Ok(inputs.get("instance_add").is_some_and(Value::is_object))
}

/// Whether an add's journal swapped the configuration file: a `swap_file` step done.
fn journal_swapped(journal: &Value) -> Result<bool, Said> {
    let steps = journal
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| Said::new("操作记录缺少 steps", "the operation's journal lacks steps"))?;
    Ok(steps.iter().any(|step| {
        step.get("kind").and_then(Value::as_str) == Some("swap_file")
            && step.get("state").and_then(Value::as_str) == Some("done")
    }))
}

/// The first `op status` (`first`), already read, the process query's `activity`, then, when an
/// operation was unfinished and nothing works under the root, a second `op status`: where the
/// unfinished operation stands, and the newest `op status` read.
fn settle(
    program: Option<&Path>,
    root: &Path,
    first: Result<InstallStatus, Said>,
    activity: &Result<Activity, Said>,
) -> (Result<Pending, Said>, Result<InstallStatus, Said>) {
    let status = match &first {
        Err(why) => return (Err(why.clone()), first),
        Ok(status) => status,
    };
    let Some(operation) = status.unfinished.clone() else {
        return (Ok(Pending::None), first);
    };
    let Some(program) = program else {
        return (Err(no_lab()), first);
    };
    let activity = match activity {
        Err(why) => return (Err(why.clone()), first),
        Ok(activity) => activity,
    };
    if !activity.labs.is_empty() || !activity.hosts.is_empty() {
        let pending = op_journal(program, root, &operation.operation_id).map(|journal| {
            if activity.labs.is_empty() {
                Pending::MaybeRunning {
                    operation,
                    journal,
                    hosts: activity.hosts.clone(),
                }
            } else {
                Pending::Running { operation, journal }
            }
        });
        return (pending, first);
    }
    let second = match read_status(program, root) {
        Err(why) => return (Err(why), first),
        Ok(second) => second,
    };
    let pending = match &second.unfinished {
        None => Ok(Pending::None),
        Some(again) if again.operation_id != operation.operation_id => Ok(Pending::Changing),
        Some(_) => op_journal(program, root, &operation.operation_id).and_then(|journal| {
            Ok(if journal_ended(&journal)? {
                Pending::Ended { operation, journal }
            } else {
                Pending::StoppedHalfway { operation, journal }
            })
        }),
    };
    (pending, Ok(second))
}

/// The journal of the operation `id` (`op status <id>`'s `journal`).
fn op_journal(program: &Path, root: &Path, id: &str) -> Result<Value, Said> {
    let answer = run_lab(program, root, &["op", "status", id], STATUS_TIMEOUT)?;
    let what = Said::new("Lab 读不出这次操作的记录", "the Lab cannot read this operation's journal").with(id);
    let line = answered_line(&answer, what.clone())?;
    match line.get("journal") {
        Some(journal) if journal.is_object() => Ok(journal.clone()),
        _ => Err(what),
    }
}

/// One emulator as the Lab's `emulators` answers it.
#[derive(Debug, Clone)]
struct Listed {
    index: u16,
    name: String,
    running: bool,
    adb_port: Option<u16>,
    android_version: Option<String>,
    bound_alias: Option<String>,
}

fn read_emulators(program: &Path, root: &Path) -> Result<Vec<Listed>, Said> {
    let answer = run_lab(program, root, &["emulators"], EMULATORS_TIMEOUT)?;
    let line = answered_line(&answer, Said::new("Lab 列不出这台机器上的模拟器", "the Lab cannot list this machine's emulators"))?;
    let shape = |detail: String| {
        Said::new("Lab 列出的模拟器读不懂", "the Lab's list of emulators does not read").with(detail)
    };
    let rows = line
        .pointer("/report/instances")
        .and_then(Value::as_array)
        .ok_or_else(|| shape("no report.instances".to_owned()))?;
    rows.iter()
        .enumerate()
        .map(|(at, row)| -> Result<Listed, Said> {
            let index = row
                .get("instance_index")
                .and_then(Value::as_u64)
                .and_then(|index| u16::try_from(index).ok())
                .ok_or_else(|| shape(format!("instances[{at}].instance_index")))?;
            let name = row
                .get("instance_name")
                .and_then(Value::as_str)
                .ok_or_else(|| shape(format!("instances[{at}].instance_name")))?;
            let running = row
                .get("running")
                .and_then(Value::as_bool)
                .ok_or_else(|| shape(format!("instances[{at}].running")))?;
            Ok(Listed {
                index,
                name: name.to_owned(),
                running,
                adb_port: row.get("adb_port").and_then(Value::as_u64).and_then(|port| u16::try_from(port).ok()),
                android_version: row.get("android_version").and_then(Value::as_str).map(str::to_owned),
                bound_alias: row.get("bound_alias").and_then(Value::as_str).map(str::to_owned),
            })
        })
        .collect()
}

/// Each emulator with who it is for: this root's entry the Lab names, else one of this root's
/// entries that binds it by index, name or port (an entry given as a host and a port the Lab does
/// not match, `contracts/emulator-control.md:2107-2109`), else another installation's.
fn classify(listed: Vec<Listed>, config: Option<&RootConfig>, others: &[OtherRoot]) -> Vec<EmulatorRow> {
    let own: &[UsedInstance] = config.map(|config| config.bindings.as_slice()).unwrap_or(&[]);
    listed
        .into_iter()
        .map(|listed| {
            let instance = MumuInstance {
                index: listed.index,
                name: listed.name.clone(),
                running: listed.running,
                adb_port: listed.adb_port,
                android_version: listed.android_version.clone(),
            };
            let take = if let Some(alias) = &listed.bound_alias {
                Take::BoundHere(alias.clone())
            } else if let Some(used) = own.iter().find(|used| occupancy::binds(used, &instance)) {
                Take::BoundHere(used.alias.clone())
            } else if let Some((other, alias)) = occupancy::used_by(others, &instance) {
                Take::UsedElsewhere {
                    root: other.name(),
                    alias: alias.to_owned(),
                }
            } else {
                Take::Free
            };
            EmulatorRow {
                index: listed.index,
                name: listed.name,
                running: listed.running,
                adb_port: listed.adb_port,
                android_version: listed.android_version,
                take,
            }
        })
        .collect()
}

/// Every other installation of this machine with the emulators it binds; this root left out.
/// What the scan cannot read goes to `noted`.
fn other_roots(root: &Path, noted: &mut dyn FnMut(Said)) -> Vec<OtherRoot> {
    let ours = root.to_string_lossy().into_owned();
    occupancy::scan(noted)
        .into_iter()
        .filter(|other| {
            other
                .root
                .as_ref()
                .is_none_or(|theirs| !same_path(&theirs.to_string_lossy(), &ours))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The configuration and the games.

/// The rows of `policy.facts.instances`.
fn policy_rows(config: &Value) -> impl Iterator<Item = &Value> {
    config
        .pointer("/policy/facts/instances")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn absolute(text: &str) -> bool {
    drive_absolute(text) || network_or_device(text)
}

fn read_config(root: &Path) -> Result<RootConfig, Said> {
    let path = root.join(CONFIG_FILE);
    let unreadable = |detail: String| {
        Said::new("这个安装的配置文件读不出", "this installation's configuration cannot be read").with(detail)
    };
    let bytes = fs::read(&path).map_err(|error| unreadable(format!("{}: {error}", path.display())))?;
    let document: Value =
        serde_json::from_slice(strip_bom(&bytes)).map_err(|error| unreadable(format!("{}: {error}", path.display())))?;
    if !document.is_object() {
        return Err(unreadable(format!("{}: not an object", path.display())));
    }
    let mut taken = BTreeSet::new();
    for entry in document.get("instances").and_then(Value::as_array).into_iter().flatten() {
        if let Some(alias) = entry.get("alias").and_then(Value::as_str) {
            taken.insert(alias.to_owned());
        }
    }
    for row in policy_rows(&document) {
        if let Some(alias) = row.get("instance_id").and_then(Value::as_str) {
            taken.insert(alias.to_owned());
        }
    }
    // It fails only for a file without an `instances` list, which `unfit` names, greying the
    // button; no binding is then lost from a list anyone can choose from.
    let bindings = occupancy::used_instances(&bytes).unwrap_or_default();
    let packs_root = member(&document, STANDARD_PACKS_ROOT)
        .and_then(Value::as_str)
        .filter(|packs| !packs.is_empty())
        .map(|packs| if absolute(packs) { PathBuf::from(packs) } else { root.join(packs) });
    let idle_action = idle_action_of(root, &document);
    let unfit = config_unfit(&document);
    Ok(RootConfig {
        document,
        taken,
        bindings,
        packs_root,
        idle_action,
        unfit,
    })
}

/// The section's `idle.action` the file gives, else the live build's defaults file's.
fn idle_action_of(root: &Path, document: &Value) -> Result<String, Said> {
    let not_text = |value: &Value| {
        Said::new("idle.action 不是文字", "idle.action is not text").with(value)
    };
    match member(document, idle::ACTION) {
        Some(Value::String(action)) => return Ok(action.clone()),
        Some(Value::Null) | None => {}
        Some(other) => return Err(not_text(other)),
    }
    let defaults = read_json(&root.join("runtime").join(DEFAULTS_FILE))?;
    match member(&defaults, idle::ACTION) {
        Some(Value::String(action)) => Ok(action.clone()),
        Some(other) => Err(not_text(other)),
        None => Err(Said::new("默认值文件没有 idle.action", "the defaults file has no idle.action")),
    }
}

/// Why the Lab's `instance add` would refuse the configuration before writing anything, as its
/// plan and its composer read it (`plan.rs:644-689`, `instance_add.rs:356-373, 400-414`); `None`
/// when it would not.
fn config_unfit(document: &Value) -> Option<Said> {
    let refused = |zh: &str, en: &str| {
        Some(Said::new(
            format!("这个安装的配置{zh}，Lab 的添加应用用不了。"),
            format!("This installation's configuration {en}, so the Lab cannot add an application to it."),
        ))
    };
    if let Err(failure) = actingcommand_runtime_config::install::settings(document) {
        let mut detail = format!("{}: {}", failure.config_key(), failure.failure_code().as_str());
        if let Some(problem) = failure.problem() {
            detail.push_str(&format!(" ({})", problem.as_str()));
        }
        return refused("里 install 一段写得不对", "has an install section that does not pass").map(|said| said.with(detail));
    }
    if !document.get("state_root").and_then(Value::as_str).is_some_and(absolute) {
        return refused("里 state_root 不是绝对路径", "names no absolute state_root");
    }
    if !document.get("instances").is_some_and(Value::is_array) {
        return refused("里没有 instances 列表", "has no instances list");
    }
    if document.get("policy").is_none_or(Value::is_null) {
        return Some(Said::new(
            "这个安装装的时候没选应用，配置里还没有调度策略，Lab 的添加应用用不了。",
            "This installation was set up without applications and its configuration has no scheduling policy yet, so the Lab cannot add an application to it.",
        ));
    }
    let Some(rows) = document.pointer("/policy/facts/instances").and_then(Value::as_array) else {
        return refused("里没有 policy.facts.instances 列表", "has no policy.facts.instances list");
    };
    if rows.is_empty() {
        if document.pointer("/policy/catalog").is_some_and(|catalog| !catalog.is_null()) {
            return refused(
                "还没有应用，而它的调度策略用的是任务目录（policy.catalog），写不出第一个应用",
                "has no application yet and its policy uses a catalog (policy.catalog), which no first application can be written into",
            );
        }
        let one_host = document
            .pointer("/policy/resources/hosts")
            .and_then(Value::as_array)
            .is_some_and(|hosts| hosts.len() == 1 && hosts[0].get("host_id").is_some_and(Value::is_string));
        if !one_host {
            return refused(
                "还没有应用，而它的调度策略没有恰好声明一台带 host_id 的主机（policy.resources.hosts）",
                "has no application yet and its policy does not declare exactly one host with a host_id (policy.resources.hosts)",
            );
        }
    }
    None
}

/// The aliases of `game`'s instances: the policy rows whose `game_id` is it.
fn game_aliases(config: &Value, game: &str) -> Vec<String> {
    policy_rows(config)
        .filter(|row| row.get("game_id").and_then(Value::as_str) == Some(game))
        .filter_map(|row| row.get("instance_id").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

fn read_games(config: &RootConfig, notes: &mut Vec<Said>) -> Result<Vec<GameChoice>, Said> {
    let packs = config.packs_root.as_ref().ok_or_else(|| {
        Said::new(
            "配置里没有标准包目录（standard_packs.root），读不出装了哪些游戏",
            "the configuration names no standard-pack root (standard_packs.root), so the games cannot be read",
        )
    })?;
    let unlisted = |error: std::io::Error| {
        Said::new("标准包目录读不出", "the standard-pack root cannot be listed").with(format!("{}: {error}", packs.display()))
    };
    let mut games = Vec::new();
    for entry in fs::read_dir(packs).map_err(&unlisted)? {
        let entry = entry.map_err(&unlisted)?;
        let path = entry.path();
        let folder = entry.file_name().to_string_lossy().into_owned();
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => continue,
            Err(error) => {
                notes.push(
                    Said::new(
                        format!("游戏目录 {folder} 查不了，不知道它是不是一个游戏"),
                        format!("The entry {folder} of the standard-pack root cannot be looked at, so whether it is a game is not known"),
                    )
                    .with(format!("{}: {error}", path.display())),
                );
                continue;
            }
        }
        match read_game(&path, &folder, &config.document) {
            Ok(game) => games.push(game),
            Err(why) => notes.push(
                Said::new(
                    format!("游戏目录 {folder} 的标准包读不出来"),
                    format!("The standard pack in the game folder {folder} cannot be read"),
                )
                .with_said(&why),
            ),
        }
    }
    games.sort_by(|left, right| left.game.cmp(&right.game));
    Ok(games)
}

fn read_game(path: &Path, folder: &str, config: &Value) -> Result<GameChoice, Said> {
    if !game_word(folder) {
        return Err(Said::new(
            "目录名不合规（1 到 128 个字节的小写字母、数字或 . _ -）",
            "the folder's name is not a game's (1 to 128 bytes of lowercase letters, digits, . _ or -)",
        ));
    }
    let bundle_path = path.join(STANDARD_PACK_BUNDLE_FILE);
    let bytes = fs::read(&bundle_path)
        .map_err(|error| Said::new("bundle.json 读不出", "bundle.json cannot be read").with(error))?;
    let index: BundleIndex = serde_json::from_slice(strip_bom(&bytes))
        .map_err(|error| Said::new("bundle.json 读不懂", "bundle.json does not parse").with(error))?;
    index
        .validate()
        .map_err(|error| Said::new("bundle.json 没通过校验", "bundle.json does not pass its checks").with(error))?;
    if index.game != folder {
        return Err(Said::new("bundle.json 里的 game 和目录名对不上", "bundle.json names another game than its folder").with(&index.game));
    }
    let bundle_servers: Vec<String> = index.packs.iter().map(|pack| pack.server.clone()).collect();
    let applications = read_json(&path.join(APPLICATIONS_FILE))?;
    let servers = servers_offered(&bundle_servers, &applications);
    let label = applications
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .unwrap_or(folder)
        .to_owned();
    let alias_limit = match fs::read(path.join(SCHEDULE_FILE)) {
        Ok(bytes) => alias_limit(longest_item_id(&bytes)?),
        Err(error) if error.kind() == ErrorKind::NotFound => MAX_ALIAS_BYTES,
        Err(error) => return Err(Said::new("schedule.json 读不出", "schedule.json cannot be read").with(error)),
    };
    let aliases = game_aliases(config, folder);
    let blocked = if servers.is_empty() {
        Some(Said::new(
            format!("游戏 {label} 没有能选的服：标准包点名的服，在 applications.json 里都没有可用的包名。"),
            format!("The game {label} has no server to choose: no server its standard pack names has a usable application id in applications.json."),
        ))
    } else {
        existing_alias_trouble(&aliases, alias_limit)
    };
    Ok(GameChoice {
        game: folder.to_owned(),
        label,
        servers,
        alias_limit,
        aliases,
        backends: default_backends(config, folder),
        blocked,
    })
}

// ---------------------------------------------------------------------------------------------
// This machine's processes.

/// One `actinglab.exe`, `actinglab-mcp.exe`, `actingctl.exe` or `actingcommand-actingd.exe`
/// process: its path and its command line, each `None` when this user cannot read it (another
/// user's, or an elevated one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSeen {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
    pub command_line: Option<String>,
}

/// The query: one line for `powershell.exe -Command`, single quotes only, answering a JSON array
/// on stdout in UTF-8, `[]` when no such process runs.
const PROCESS_QUERY: &str = "$ErrorActionPreference = 'Stop'; \
    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; \
    $names = @('actinglab.exe', 'actinglab-mcp.exe', 'actingctl.exe', 'actingcommand-actingd.exe'); \
    $rows = @(Get-CimInstance -ClassName Win32_Process | \
    Where-Object { $names -contains $_.Name } | \
    ForEach-Object { [pscustomobject]@{ pid = [uint32]$_.ProcessId; name = [string]$_.Name; path = $_.ExecutablePath; command_line = $_.CommandLine } }); \
    ConvertTo-Json -InputObject $rows -Depth 3 -Compress";

fn list_processes() -> Result<Vec<ProcessSeen>, Said> {
    if !cfg!(windows) {
        return Err(Said::new("只在 Windows 上可用", "available on Windows only"));
    }
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let powershell = system
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let spec = Spec::new(&powershell)
        .arg("-NoLogo")
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(PROCESS_QUERY);
    let failed = || Said::new("进程列表读不出", "the process list cannot be read");
    let output = child::run(&spec, PROCESS_QUERY_TIMEOUT, OnTimeout::End).map_err(|why| failed().with_said(&why))?;
    if output.code != Some(0) {
        return Err(failed().with(format!(
            "exit {}: {}",
            output.code_text(),
            child::clipped(&output.stderr_text(), 600)
        )));
    }
    let stdout = output.stdout_text();
    let text = stdout.trim_start_matches('\u{feff}').trim();
    // The query answers `[]` when nothing runs: nothing at all, or `null`, is no answer, never
    // "none runs".
    if text.is_empty() {
        return Err(failed().with("the query printed nothing"));
    }
    let shape = || failed().with(child::clipped(text, 300));
    let rows = match serde_json::from_str::<Value>(text).map_err(|_| shape())? {
        Value::Array(rows) => rows,
        row @ Value::Object(_) => vec![row],
        _ => return Err(shape()),
    };
    // A member the query always writes, `null` when this user cannot read it; absent is no answer.
    let text_or_null = |row: &Value, member: &str| -> Result<Option<String>, Said> {
        match row.get(member) {
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(Value::Null) => Ok(None),
            _ => Err(shape()),
        }
    };
    rows.iter()
        .map(|row| -> Result<ProcessSeen, Said> {
            Ok(ProcessSeen {
                pid: row
                    .get("pid")
                    .and_then(Value::as_u64)
                    .and_then(|pid| u32::try_from(pid).ok())
                    .ok_or_else(|| shape())?,
                name: row.get("name").and_then(Value::as_str).ok_or_else(|| shape())?.to_owned(),
                path: text_or_null(row, "path")?,
                command_line: text_or_null(row, "command_line")?,
            })
        })
        .collect()
}

/// Whether a command line is an MCP server's Lab child, `actinglab serve --stdio --front mcp`
/// (`contracts/lab-two-entries.md:602-603`), which runs as long as its client and adds nothing.
pub fn serves_mcp(command_line: &str) -> bool {
    let words: Vec<String> = command_line
        .split_whitespace()
        .map(|word| word.trim_matches('"').to_ascii_lowercase())
        .collect();
    words.iter().any(|word| word == "serve")
        && words.iter().any(|word| word == "--stdio")
        && words.windows(2).any(|pair| pair[0] == "--front" && pair[1] == "mcp")
}

/// Who may be at work under `root` (see the module's description): its `actinglab.exe` processes
/// but an MCP server's children, and its rescue hosts ([`RESCUE_HOSTS`]). Only this root's count. A
/// process of one of those names whose path cannot be read, or an `actinglab.exe` of this root
/// whose command line cannot be read, makes the answer not known.
fn activity_under(seen: &[ProcessSeen], root: &Path) -> Result<Activity, Said> {
    let root_text = root.to_string_lossy();
    let mut activity = Activity {
        labs: Vec::new(),
        hosts: Vec::new(),
    };
    for process in seen {
        let lab = process.name.eq_ignore_ascii_case(ACTINGLAB_EXE);
        let host = RESCUE_HOSTS.iter().any(|name| process.name.eq_ignore_ascii_case(name));
        if !lab && !host {
            continue;
        }
        let Some(image) = &process.path else {
            return Err(Said::new(
                format!("有一个 {} 读不到程序路径（别的用户或管理员权限在跑），不知道它是不是这个安装的", process.name),
                format!(
                    "the program path of an {} cannot be read (another user's, or elevated), so whether it is this installation's is not known",
                    process.name
                ),
            )
            .with(format!("pid {}", process.pid)));
        };
        if !within(image, &root_text) {
            continue;
        }
        if host {
            activity.hosts.push(process.pid);
            continue;
        }
        let Some(command_line) = &process.command_line else {
            return Err(Said::new(
                "这个安装下有一个 actinglab.exe 读不到命令行，不知道它在做什么",
                "an actinglab.exe of this installation has a command line that cannot be read, so what it does is not known",
            )
            .with(format!("pid {}", process.pid)));
        };
        if !serves_mcp(command_line) {
            activity.labs.push(process.pid);
        }
    }
    Ok(activity)
}

// ---------------------------------------------------------------------------------------------
// An add left half-done (#492 design §8).

/// `left` when the unfinished `operation` is an add, by its kind and its journal; `None` otherwise.
fn pending_add(operation: &Operation, journal: &Value, left: LeftAdd) -> Result<Option<LeftAdd>, Said> {
    Ok((operation.kind == "config_replace" && journal_adds(journal)?).then_some(left))
}

/// What the root's processes make of an add that would otherwise be left half-done: a Lab at work
/// under the root makes it running, a rescue host unsure; `None` when neither runs.
fn at_work(activity: &Result<Activity, Said>) -> Result<Option<LeftAdd>, Said> {
    let activity = activity.as_ref().map_err(Clone::clone)?;
    Ok(if !activity.labs.is_empty() {
        Some(LeftAdd::Running { operation_id: None })
    } else if !activity.hosts.is_empty() {
        Some(LeftAdd::Unsure {
            operation_id: None,
            why: maybe_running(None, &activity.hosts),
        })
    } else {
        None
    })
}

/// What an earlier console left of an add: the unfinished operation when it is an add ([`Pending`]);
/// else, while the Runtime runs, an add's hold it shows; else, while it is stopped, a newest
/// operation that is an add which swapped the file and did not end done. Wherever a Lab is at work
/// under the root, or a rescue host runs there, the add is running or unsure, never interrupted or
/// left. The journals are read through `op status <id>`
/// (`crates/lab-rescue/src/install/config_swap.rs:113-117, 245-252`): `inputs.instance_add`,
/// `inputs.hold`, `inputs.backup`.
fn read_left(
    program: Option<&Path>,
    root: &Path,
    install: &Result<InstallStatus, Said>,
    pending: &Result<Pending, Said>,
    activity: &Result<Activity, Said>,
    runtime: &RuntimeNow,
    adding_here: bool,
) -> Result<Option<LeftAdd>, Said> {
    if adding_here {
        return Ok(None);
    }
    match pending.as_ref().map_err(Clone::clone)? {
        Pending::Running { operation, journal } => {
            let running = LeftAdd::Running {
                operation_id: Some(operation.operation_id.clone()),
            };
            return pending_add(operation, journal, running);
        }
        Pending::MaybeRunning { operation, journal, hosts } => {
            let unsure = LeftAdd::Unsure {
                operation_id: Some(operation.operation_id.clone()),
                why: maybe_running(Some(operation.operation_id.as_str()), hosts),
            };
            return pending_add(operation, journal, unsure);
        }
        Pending::Changing => return Err(changing()),
        Pending::StoppedHalfway { operation, journal } => {
            let interrupted = LeftAdd::Interrupted {
                operation_id: operation.operation_id.clone(),
                journal: journal.clone(),
            };
            return pending_add(operation, journal, interrupted);
        }
        Pending::Ended { .. } | Pending::None => {}
    }
    let program = program.ok_or_else(no_lab)?;
    let status = install.as_ref().map_err(Clone::clone)?;
    match runtime {
        RuntimeNow::Online(online) => {
            let pauses = online.pauses.as_ref().map_err(Clone::clone)?;
            let Some(hold) = pauses.iter().find(|pause| pause.reason.starts_with(ADD_HOLD_PREFIX)) else {
                return Ok(None);
            };
            if let Some(working) = at_work(activity)? {
                return Ok(Some(working));
            }
            let reason = hold.reason.clone();
            let mut add = None;
            let mut release = None;
            for operation in &status.last_operations {
                let wanted = match operation.kind.as_str() {
                    "config_replace" => add.is_none(),
                    "release_hold" => release.is_none(),
                    _ => false,
                };
                if !wanted {
                    continue;
                }
                let journal = op_journal(program, root, &operation.operation_id)?;
                if journal.pointer("/inputs/hold").and_then(Value::as_str) != Some(reason.as_str()) {
                    continue;
                }
                if operation.kind == "release_hold" {
                    release = Some(operation.clone());
                } else if journal_adds(&journal)? {
                    add = Some((operation.operation_id.clone(), journal));
                }
            }
            let new_paused = add
                .as_ref()
                .and_then(|(_, journal)| journal.pointer("/inputs/instance_add/alias").and_then(Value::as_str))
                .map(|alias| {
                    pauses
                        .iter()
                        .any(|pause| pause.alias.as_deref() == Some(alias) && pause.reason == INSTANCE_ADDED_PAUSE_REASON)
                });
            Ok(Some(LeftAdd::HoldLeft {
                reason,
                add,
                release,
                new_paused,
            }))
        }
        RuntimeNow::Stopped => {
            let Some(newest) = status.last_operations.first() else {
                return Ok(None);
            };
            if newest.kind != "config_replace" || newest.result.as_deref() == Some("install_command_done") {
                return Ok(None);
            }
            let journal = op_journal(program, root, &newest.operation_id)?;
            if !(journal_adds(&journal)? && journal_swapped(&journal)?) {
                return Ok(None);
            }
            if let Some(working) = at_work(activity)? {
                return Ok(Some(working));
            }
            Ok(Some(LeftAdd::FailedStopped {
                operation_id: newest.operation_id.clone(),
                journal,
            }))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn taken(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_offered_alias_is_the_game_and_the_index_then_numbered_past_names_in_use() {
        assert_eq!(offered_alias("Alpha", "alpha", 3, 97, &taken(&[])), "Alpha-3");
        assert_eq!(offered_alias("Alpha", "alpha", 3, 97, &taken(&["Alpha-3"])), "Alpha-3-2");
        assert_eq!(offered_alias("Alpha", "alpha", 3, 97, &taken(&["Alpha-3", "Alpha-3-2"])), "Alpha-3-3");
        // Cut so that the number fits within the limit: "Alph" + "-3" + "-2" is 8 bytes.
        let limited = offered_alias("Alpha", "alpha", 3, 8, &taken(&["Alpha-3"]));
        assert_eq!(limited, "Alph-3-2");
        assert_eq!(alias_issue(&limited, 8), None);
        // A blank label falls back on the folder, as the wizard's default does.
        assert_eq!(offered_alias(" ", "beta", 0, 97, &taken(&[])), "beta-0");
    }

    #[test]
    fn a_new_alias_keeps_the_wizards_rules_and_no_name_in_use() {
        let names = taken(&["alpha", "beta"]);
        assert_eq!(alias_trouble("gamma", 97, &names), None);
        let used = alias_trouble("alpha", 97, &names).expect("in use");
        assert_eq!(used.zh, "这个名字已经有应用在用。");
        let spaced = alias_trouble("al pha", 97, &names).expect("spaced");
        assert!(spaced.zh.starts_with("名字 al pha 用不了："), "{spaced}");
        assert!(alias_trouble("--alpha", 97, &names).is_some());
        assert!(alias_trouble(&"a".repeat(10), 9, &names).is_some());
        assert!(alias_trouble("", 97, &names).is_some());
    }

    #[test]
    fn a_game_whose_instance_name_breaks_the_schedule_takes_no_more() {
        assert_eq!(existing_alias_trouble(&["alpha".to_owned(), "beta-2".to_owned()], 97), None);
        let spaced = existing_alias_trouble(&["alpha".to_owned(), "be ta".to_owned()], 97).expect("spaced");
        assert!(spaced.zh.contains("「be ta」") && spaced.zh.contains("监控台现在还改不了应用名"), "{spaced}");
        assert!(existing_alias_trouble(&["a".repeat(20)], 10).is_some());
        // A leading `-` matters only as a word of the Lab's command line, not to the schedule.
        assert_eq!(existing_alias_trouble(&["-alpha".to_owned()], 97), None);
        assert_eq!(existing_alias_trouble(&[], 97), None);
    }

    #[test]
    fn the_servers_are_those_the_bundle_names_with_an_application_id() {
        let applications = json!({
            "schema_version": "actingcommand.applications.v1",
            "game": "game.a",
            "servers": {
                "s1": {"application_id": "com.example.alpha", "label": "Server One"},
                "s2": {"application_id": "  "},
                "s3": {"application_id": "com.example.gamma"},
                "s4": {"application_id": "com.example.delta", "label": "Four"},
                "s5": {"application_id": "com.example.\u{7}"},
                "s6": {"label": "No id"},
                "s7": {"application_id": "x".repeat(257)}
            }
        });
        let bundle: Vec<String> = ["s3", "s1", "s2", "s1", "s5", "s6", "s7", "s9"].iter().map(|s| (*s).to_owned()).collect();
        let offered = servers_offered(&bundle, &applications);
        assert_eq!(
            offered,
            vec![
                ServerChoice {
                    server: "s1".into(),
                    label: "Server One".into(),
                    application_id: "com.example.alpha".into()
                },
                ServerChoice {
                    server: "s3".into(),
                    label: "s3".into(),
                    application_id: "com.example.gamma".into()
                },
            ],
            "s4 has an id but no pack; s2, s5, s6 and s7 no id the configuration takes; s9 no entry"
        );
        assert!(servers_offered(&bundle, &json!({})).is_empty());
        assert!(servers_offered(&[], &applications).is_empty());
        assert!(application_id_form(&"x".repeat(256)));
        assert!(!application_id_form(&"x".repeat(257)));
    }

    #[test]
    fn the_backends_are_copied_from_an_emulator_of_the_same_game_else_nemu() {
        let config = json!({
            "instances": [
                {"alias": "phone", "instance_id": "i0", "device": {"kind": "handset"}, "touch_backend": "adb_shell_input", "capture_backend": "scrcpy"},
                {"alias": "other", "instance_id": "i1", "instance_index": 0, "touch_backend": "maatouch", "capture_backend": "adb"},
                {"alias": "broken", "instance_id": "i2", "instance_index": 1, "touch_backend": "nemu_ipc", "capture_backend": "adb"},
                {"alias": "serial", "instance_id": "i3", "serial": "127.0.0.1:16384", "touch_backend": "minitouch", "capture_backend": "adb"},
                {"alias": "alpha", "instance_id": "i4", "instance_name": "MuMu-2", "touch_backend": "minitouch", "capture_backend": "droidcast_raw"},
                {"alias": "beta", "instance_id": "i5", "instance_index": 3, "touch_backend": "adb_shell_input", "capture_backend": "nemu_ipc"}
            ],
            "policy": {"facts": {"instances": [
                {"instance_id": "phone", "game_id": "game.a"},
                {"instance_id": "other", "game_id": "game.b"},
                {"instance_id": "broken", "game_id": "game.a"},
                {"instance_id": "serial", "game_id": "game.a"},
                {"instance_id": "alpha", "game_id": "game.a"},
                {"instance_id": "beta", "game_id": "game.a"}
            ]}}
        });
        // The handset, the other game, the pair no emulator takes and the entry bound by serial
        // are passed over; the first that remains is copied.
        assert_eq!(
            default_backends(&config, "game.a"),
            ("minitouch".to_owned(), "droidcast_raw".to_owned())
        );
        assert_eq!(default_backends(&config, "game.b"), ("maatouch".to_owned(), "adb".to_owned()));
        let nemu = (DEFAULT_BACKEND.to_owned(), DEFAULT_BACKEND.to_owned());
        assert_eq!(default_backends(&config, "game.c"), nemu);
        assert_eq!(default_backends(&json!({}), "game.a"), nemu);
        assert_eq!(DEFAULT_BACKEND, "nemu_ipc");
    }

    #[test]
    fn the_panel_names_the_first_prerequisite_not_met_in_the_designs_order() {
        let unmet = |text: &str| Gate::Unmet(Said::new(text, text));
        let unknown = |text: &str| Gate::Unknown(Said::new(text, text));
        let gates = vec![
            (Item::Choices, unmet("choices")),
            (Item::IdleAction, unknown("idle")),
            (Item::Lab, Gate::Met),
            (Item::RuntimeSettled, unmet("runtime")),
            (Item::Layout, Gate::Met),
        ];
        let (item, gate) = first_unmet(&gates).expect("one not met");
        assert_eq!(*item, Item::RuntimeSettled);
        assert_eq!(gate.said().map(|said| said.zh.as_str()), Some("runtime"));
        // A read that failed stops the add as an unmet prerequisite does, in its place.
        let gates = vec![(Item::SameUser, unmet("user")), (Item::Config, unknown("config"))];
        assert_eq!(first_unmet(&gates).map(|(item, _)| *item), Some(Item::Config));
        let all_met: Vec<(Item, Gate)> = [Item::Lab, Item::Choices].into_iter().map(|item| (item, Gate::Met)).collect();
        assert!(first_unmet(&all_met).is_none());
        assert!(first_unmet(&[]).is_none());
        // The order is the design's, items 1 to 10.
        let order = [
            Item::Lab,
            Item::Layout,
            Item::Config,
            Item::NoOperation,
            Item::OneAdd,
            Item::RuntimeSettled,
            Item::IdleAction,
            Item::EmulatorsSettled,
            Item::SameUser,
            Item::Choices,
        ];
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
