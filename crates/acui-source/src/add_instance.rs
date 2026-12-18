// SPDX-License-Identifier: GPL-3.0-only
//! The console's panel "add an instance" (Workflow #492): its read-only part (slice C1), one
//! function, [`read_panel`], that reads everything the panel shows, and the console draws it
//! (slice C2, whose "Read Again" reads it once more); and the add itself (slice D1), one function,
//! [`run_add`], the root's Lab's `instance add` run as `Lab-救急`, the one thing here that changes
//! the installation. [`read_panel`] writes no file and starts or stops no program of the
//! installation.
//!
//! **The add** ([`run_add`]; Runtime 396c62e6, v0.12.167, for every Runtime line of this
//! paragraph and of the add's items below): `instance add <alias> --game <g> --server <s>
//! --mumu-index <n> --touch-backend <b> --capture-backend <b> [--like <sibling>]` ([`add_words`];
//! `contracts/lab-operations.json:3869-3896`), run only once `install_guard::clear_to_run` finds
//! no installer operation under the root, and read to the Lab's own end: it is never ended, as it
//! cannot be detached (`crates/lab-rescue/src/rescue.rs:918-921`). Which way it goes is known only
//! once its dry run answers, so the panel foretells it ([`Route`], [`route_of`]): with the Runtime
//! answering and the root's Runtime manifest declaring `runtime-client` 21 or later, the hot path,
//! no hold and no restart (`crates/lab-rescue/src/install/instance_change.rs:96-97, 149-163`;
//! `rescue.rs:2090-2097, 2122-2129`), which falls back to the restart path when the Runtime
//! cannot take the change (`instance_change.rs:100-110, 201-207`; `rescue.rs:1754-1756,
//! 2035-2040`), so the restart path's prerequisites stay on the hot path too; else the restart
//! path, or with no Runtime the stopped path. Its answer is judged by [`judge`]: added when its
//! `steps` hold a `swap` or an `apply` done whose evidence does not say `put_back: true`
//! (`rescue.rs:1958-2071`); a `dry_run` step's refusal is the path chosen, not a failure
//! (`rescue.rs:1754-1756`); `post_check_failed` is added and not checked, said in the Lab's own
//! words; the refusals that change nothing are told apart; an interrupted add is found again by
//! `op status <id>`. `--like` names a sibling of the same game and server ([`like_sibling`];
//! `crates/lab-rescue/src/install/instance_add.rs:300-305, 641-686`), and the idle action is
//! judged by the game and the server chosen ([`Panel::idle_gate_for`]).
//!
//! What is read, each read only (Runtime 5afab469, v0.12.108, for every Runtime line below but the
//! add's, which are 396c62e6's):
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
//! - **The root's Runtime manifest's `runtime-client`** (`<root>\runtime\BUILD-MANIFEST.json`,
//!   `/interfaces/speaks/runtime-client`): 21 or later foretells the hot path ([`Route`]).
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
//!   this root left out); the `actinglab.exe`, `actinglab-mcp.exe` and
//!   `actingcommand-actingd.exe` processes with their paths and command lines (a hidden CIM query
//!   of the kind the Lab's own probe runs, `crates/lab-rescue/src/install/host.rs:236-250`);
//!   whether this console runs elevated; and whether another console, in any session, holds the
//!   root's add mutex ([`add_mutex_name`]).
//!
//! **Who may be at work under the root** ([`Activity`]). An `actinglab.exe` of the root whose
//! command line is not an MCP server's child (`serve --stdio --front mcp`) is at work. The root's
//! `actinglab-mcp.exe` serves the rescue module's rows in its own process
//! (`apps/actinglab-mcp/src/tools.rs:69, 371-389`; `contracts/lab-two-entries.md:571-577`), and
//! no command line shows what it does (Runtime 0.12.168 ships no `actingctl.exe`, which ran them
//! too before LAB-7, so it is not looked for). So while an operation is unfinished, or an add's
//! hold is on, and it runs under the root, the operation may still be going on: not known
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
use acui_host::digest::{sha256_file, Hasher};
use acui_host::lab::{self, Answer, ACTINGLAB_EXE, INITIATOR_VARIABLE, RESCUE_INITIATOR};
use acui_host::mumu::MumuInstance;
use acui_host::occupancy::{self, OtherRoot, UsedInstance, ACTINGD_EXE};
use acui_host::platform;
use acui_host::winpath::{drive_absolute, fold, network_or_device, same_path, within};
use actingcommand_contract::{BundleIndex, INSTANCE_ADDED_PAUSE_REASON, MAX_INSTANCE_ALIAS_BYTES, STANDARD_PACK_BUNDLE_FILE};
use actingcommand_runtime_config::{idle, member, IdleAction, STANDARD_PACKS_ROOT};
use serde_json::Value;

use crate::install_guard::{self, InstallState};

pub use acui_host::backends::{backend_problem, CAPTURE_BACKENDS, DEFAULT_BACKEND, TOUCH_BACKENDS};
pub use acui_host::platform::HeldMutex;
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
/// How often, and how far apart, a process whose path could not be read is looked at again by its
/// pid before it counts ([`list_processes`]). The 12-16 walk: offline checks start and end dozens of
/// `actinglab.exe` a minute, and one caught starting or ending has no path in the first query.
const PATH_RECHECKS: usize = 2;
const PATH_RECHECK_PAUSE: Duration = Duration::from_millis(300);
/// How long the console waits for the Lab's `instance add`, which is never ended (it changes the
/// installation, and the Lab cannot detach it): past it the Lab is left running and the add is not
/// known ([`AddRun::LeftRunning`]). The restart path, the longest, may take check-config (as long
/// as the wizard's bound on it, 15 minutes), the writer lock's wait, the hold and the close, a
/// start that waits for memory and then for readiness (up to 120 s and 900 s by default,
/// `distribution/windows/actingd.defaults.json`), the watchdog's look (`alive`, up to the same
/// readiness) and the release; the hot path, check-config, a dry run of 30 s and an apply of 180 s,
/// each with its IO bound (`contracts/install-cli.md:1149-1150`).
pub const ADD_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// How far apart the two looks of `install_guard::clear_to_run` are before the add runs (as the
/// console's tools thread looks).
const GUARD_LOOKS_APART: Duration = Duration::from_millis(500);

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
/// The parameters `help instance add` must name: the ones the console passes, `like` among them
/// (Runtime 0.12.129, `contracts/lab-operations.json:3880` at 396c62e6). `application_id` is left
/// out on purpose: the Lab takes the one the game declares (`instance_add.rs:441-449`).
pub const ADD_PARAMS: [&str; 7] = ["alias", "game", "server", "mumu_index", "touch_backend", "capture_backend", "like"];
/// The programs that may serve the rescue module's rows in their own process, out of sight of any
/// command line: the Lab's MCP server. `actingctl install` ran them too until LAB-7; from Runtime
/// 0.12.168 on the release ships no `actingctl.exe`, so it is not looked for.
pub const RESCUE_HOSTS: [&str; 1] = ["actinglab-mcp.exe"];
/// The start of the reason of the hold an add on the restart path takes on the other instances,
/// `lab-instance-<ms>` (Runtime 396c62e6 `crates/lab-rescue/src/rescue.rs:706-711, 2148`); the hot
/// path takes none.
pub const ADD_HOLD_PREFIX: &str = "lab-instance-";
/// What the cmd line a watchdog's manual start builds cannot carry: a root holding one of them
/// cannot be restarted from here (`watchdog_wmi_path_unsafe`, Runtime 396c62e6
/// `crates/lab-rescue/src/install/host.rs:534-535, 580`).
pub const CMD_UNSAFE: [char; 8] = ['&', '|', '<', '>', '^', '%', '!', '"'];
/// The `runtime-client` revision of `ApplyInstanceChange`: a Runtime whose root's Runtime manifest
/// declares it or later is asked to take an added instance without a restart (Runtime 396c62e6
/// `crates/lab-rescue/src/install/instance_change.rs:96-97, 149-163`).
pub const HOT_CLIENT_REVISION: u64 = 21;

/// What the console knows of the root's Runtime, from its own reads (the workbench's `Link`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeNow {
    /// No `Status` read has come back yet.
    Unknown,
    /// It answers: an add is taken without a restart, or restarts it ([`Route`]).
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
    /// The Runtime runs: it takes the new entry without a restart, or the others are held and it
    /// restarts with it ([`Route`]). Either way the restart's prerequisites hold: the hot path falls
    /// back to the restart whenever the Runtime cannot take the change.
    Running,
    /// No Runtime: the file alone changes, the new entry starting paused.
    Stopped,
}

/// Which way the Lab will take an add, as far as the console can tell before it runs: the Lab
/// knows only once its dry run answers (Runtime 396c62e6 `contracts/lab-operations.json:3871-3884`
/// names no option that picks one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The Runtime answers and the root's Runtime manifest declares `runtime-client`
    /// [`HOT_CLIENT_REVISION`] or later: the Runtime is asked to take the new entry, which starts
    /// paused, without a restart and without holding the others. When it cannot (a first instance
    /// bound by discovery, a device group's second member, a bind not yet in effect, an apply
    /// refused `unsupported_change`), the Lab takes the restart path with the same candidate.
    Hot,
    /// The Runtime answers and its manifest declares less, or cannot be read (which the Lab takes
    /// as less): the others held, the Runtime restarted with the new entry.
    Restart,
    /// No Runtime: the file alone, the new entry starting paused.
    Stopped,
}

/// The way an add of an emulator would go: [`Route::Hot`] for an answering Runtime whose manifest
/// declares the revision (`hot`, [`hot_capable`]), [`Route::Restart`] for any other answering one
/// (one whose manifest does not read too: the Lab reads it as not declaring,
/// `instance_change.rs:149-155`), [`Route::Stopped`] with none; `None` while the Runtime's state is
/// not settled.
pub fn route_of(runtime: &RuntimeNow, hot: &Result<bool, Said>) -> Option<Route> {
    match runtime {
        RuntimeNow::Online(_) if matches!(hot, Ok(true)) => Some(Route::Hot),
        RuntimeNow::Online(_) => Some(Route::Restart),
        RuntimeNow::Stopped => Some(Route::Stopped),
        _ => None,
    }
}

/// Whether a Runtime manifest declares `runtime-client` [`HOT_CLIENT_REVISION`] or later: its
/// `/interfaces/speaks/runtime-client`, `[min, max]`, by its `max` as the Lab reads it
/// (`instance_change.rs:149-163`); `None` when it declares no such pair.
pub fn declares_hot(manifest: &Value) -> Option<bool> {
    manifest
        .pointer("/interfaces/speaks/runtime-client/1")
        .and_then(Value::as_u64)
        .map(|max| max >= HOT_CLIENT_REVISION)
}

/// [`declares_hot`] of the root's Runtime manifest, `<root>\runtime\BUILD-MANIFEST.json`; why not
/// when it does not read or declares no `runtime-client`.
pub fn hot_capable(root: &Path) -> Result<bool, Said> {
    let path = root.join("runtime").join(MANIFEST_FILE);
    declares_hot(&read_json(&path)?).ok_or_else(|| {
        Said::new("构建清单没有声明 runtime-client 接口", "the build manifest declares no runtime-client interface")
            .with(path.display())
    })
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
    /// The idle action is not `stop_emulator`, or the new entry can carry it: a sibling of the same
    /// game and server that starts its emulator is there to copy (`--like`, [`like_sibling`]).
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
    /// The root's `actinglab-mcp.exe` processes ([`RESCUE_HOSTS`]), any of which may run a rescue
    /// row in its own process.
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
    /// The Runtime runs, shows no add's hold, and the newest operation is an add that gave it its
    /// file without a restart and left that file in place without ending done ([`hot_add_left`]):
    /// its checks did not pass, or after a refusal the file could not be put back. Its journal, and
    /// the result the journal records, in the Lab's own words (`acui_host::child::outcome_text`).
    HotLeft { operation_id: String, journal: Value, result: String },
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
            Self::HotLeft { operation_id, result, .. } => Said::new(
                format!("上一次添加没有做完（编号 {operation_id}）：新应用的配置已经交给在跑的 Runtime，但没有核对通过，或者被拒后配置没能放回。Lab 记下的结果：{result}。先把它处理完。"),
                format!("The last add did not finish (operation {operation_id}): the running Runtime was given the new application's configuration, but the checks after did not pass, or after a refusal the configuration could not be put back. What the Lab recorded: {result}. Deal with it first."),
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
    /// The way the Lab is foretold to take it ([`route_of`]); `None` while the Runtime's state is
    /// not settled.
    pub route: Option<Route>,
    /// What the read was told of the Runtime ([`Ask::runtime`]).
    pub runtime: RuntimeNow,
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

    /// The sibling an add of `game` on `server` names with `--like` by default ([`like_sibling`]);
    /// none when there is none, or the configuration did not read.
    pub fn like_for(&self, game: &str, server: &str) -> Option<Sibling> {
        like_sibling(&self.config.as_ref().ok()?.document, game, server)
    }

    /// Prerequisite 7 for an add of `game` on `server`: the idle action judged by that choice (the
    /// panel's own gate judges whether any choice may pass).
    pub fn idle_gate_for(&self, game: &str, server: &str) -> Gate {
        idle_gate(&self.config, &self.runtime, Some((game, server)))
    }
}

/// Reads everything the panel shows, read only (see the module's description). Each failed read
/// and each note goes to `log`, once. It runs programs and waits for them: call it off the window's
/// thread.
pub fn read_panel(ask: &Ask<'_>, log: &mut dyn FnMut(Said)) -> Panel {
    let root = ask.root;
    let path = add_path(&ask.runtime);
    let mut notes = Vec::new();
    let hot = hot_capable(root);
    if let (RuntimeNow::Online(_), Err(why)) = (&ask.runtime, &hot) {
        notes.push(
            Said::new(
                "读不出这个安装的 Runtime 能不能不重启就加上新应用，按要重启算",
                "whether this installation's Runtime takes a new application without a restart cannot be read, so the add counts as one that restarts it",
            )
            .with_said(why),
        );
    }
    let route = route_of(&ask.runtime, &hot);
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
        (Item::IdleAction, idle_gate(&config, &ask.runtime, None)),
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
        route,
        runtime: ask.runtime.clone(),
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

/// An emulator entry `instance add --like` may name for a new emulator of a game on a server
/// (Runtime 396c62e6 `crates/lab-rescue/src/install/instance_add.rs:641-686`): an entry with no
/// `device` (or `device` `null`), or whose `device.kind` is `emulator`, with a
/// `policy.facts.instances` row of its alias of that game (`game_id`) and server (`server_id`).
/// The new entry takes those of its `startup_package`, `recognition_package`, `resource_package`
/// and `start_emulator` it names, and nothing else of it (`instance_add.rs:300-305`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sibling {
    pub alias: String,
    /// Its `start_emulator` is `true`, which the new entry takes ([`starts_emulator_said`]).
    pub starts_emulator: bool,
    /// The members of [`LIKE_MEMBERS`] its entry has, in that order: what the new entry takes
    /// from it. Found in the 12-16 walk: an entry with none of them gives nothing to take.
    pub takes: Vec<&'static str>,
}

/// The members of an emulator's entry `--like` copies when the named entry has them, in the
/// order the Lab writes them (Runtime 396c62e6 `crates/lab-rescue/src/install/instance_add.rs:
/// 300-305`); the Lab answers what it copied under `added.copied`.
pub const LIKE_MEMBERS: [&str; 4] = ["startup_package", "recognition_package", "resource_package", "start_emulator"];

/// The members of [`LIKE_MEMBERS`] `entry` has (present and not null), in that order.
fn like_takes(entry: &Value) -> Vec<&'static str> {
    LIKE_MEMBERS.into_iter().filter(|member| entry.get(*member).is_some_and(|value| !value.is_null())).collect()
}

/// A member of [`LIKE_MEMBERS`] as the panel names it.
pub fn like_member_said(member: &str) -> Said {
    match member {
        "startup_package" => Said::new("启动包", "startup package"),
        "recognition_package" => Said::new("识别包", "recognition package"),
        "resource_package" => Said::new("资源包", "resource package"),
        "start_emulator" => Said::new("开模拟器设置", "emulator start setting"),
        other => Said::new(other, other),
    }
}

/// Whether `entry` is an emulator's as the Lab reads it (`instance_add.rs:681-686`).
fn emulator_entry(entry: &Value) -> bool {
    entry
        .get("device")
        .filter(|device| !device.is_null())
        .is_none_or(|device| device.get("kind").and_then(Value::as_str) == Some("emulator"))
}

/// The alias of an emulator entry of `config` that a word of the Lab's line can carry, with that
/// entry; entries of another kind, or whose alias is empty or begins with `-`, left out.
fn emulator_aliases(config: &Value) -> impl Iterator<Item = (&str, &Value)> {
    config
        .get("instances")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| emulator_entry(entry))
        .filter_map(|entry| {
            let alias = entry.get("alias")?.as_str()?;
            (!alias.is_empty() && !alias.starts_with('-')).then_some((alias, entry))
        })
}

fn starts_emulator(entry: &Value) -> bool {
    entry.get("start_emulator").and_then(Value::as_bool) == Some(true)
}

/// Every [`Sibling`] of `config` for a new emulator of `game` on `server`, in the file's order.
pub fn siblings(config: &Value, game: &str, server: &str) -> Vec<Sibling> {
    emulator_aliases(config)
        .filter(|(alias, _)| {
            policy_rows(config).any(|row| {
                row.get("instance_id").and_then(Value::as_str) == Some(*alias)
                    && row.get("game_id").and_then(Value::as_str) == Some(game)
                    && row.get("server_id").and_then(Value::as_str) == Some(server)
            })
        })
        .map(|(alias, entry)| Sibling {
            alias: alias.to_owned(),
            starts_emulator: starts_emulator(entry),
            takes: like_takes(entry),
        })
        .collect()
}

/// The sibling an add of `game` on `server` names with `--like` by default: the first of
/// [`siblings`] that starts its emulator, else the first that has a member to take ([`Sibling::takes`]);
/// `None` when there is none, or none has one (naming it would take nothing). Taking its
/// packages is what a new instance of a game on a server wants; its `start_emulator`, what a root
/// whose idle action is `stop_emulator` needs ([`idle_gate`]).
pub fn like_sibling(config: &Value, game: &str, server: &str) -> Option<Sibling> {
    let all: Vec<Sibling> = siblings(config, game, server).into_iter().filter(|sibling| !sibling.takes.is_empty()).collect();
    let first = all.first().cloned();
    all.into_iter().find(|sibling| sibling.starts_emulator).or(first)
}

/// Whether some game and server of `config` has a sibling that starts its emulator.
fn any_starter(config: &Value) -> bool {
    emulator_aliases(config).filter(|(_, entry)| starts_emulator(entry)).any(|(alias, _)| {
        policy_rows(config).any(|row| {
            row.get("instance_id").and_then(Value::as_str) == Some(alias)
                && row.get("game_id").is_some_and(Value::is_string)
                && row.get("server_id").is_some_and(Value::is_string)
        })
    })
}

/// What the panel says of an add `--like` a sibling that starts its emulator: the new entry takes
/// `start_emulator: true`, and it starts paused, which keeps the Runtime from starting the emulator
/// until it is resumed (Runtime 396c62e6 `contracts/scheduling-pause.md:111-122`).
pub fn starts_emulator_said() -> Said {
    Said::new("恢复后 Runtime 会自动开这台模拟器。", "Once it is resumed, the Runtime starts this emulator by itself.")
}

/// What a person chose for the new instance: the Lab's `instance add` of an emulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddRequest {
    pub alias: String,
    /// The game's folder, the configuration's `game_id`.
    pub game: String,
    pub server: String,
    pub mumu_index: u16,
    pub touch_backend: String,
    pub capture_backend: String,
    /// `--like`: a [`Sibling`]'s alias, by default [`Panel::like_for`]'s.
    pub like: Option<String>,
}

/// The Lab's words for `request` after `--json`: `instance add <alias> --game <g> --server <s>
/// --mumu-index <n> --touch-backend <b> --capture-backend <b> [--like <sibling>]`, each option its
/// parameter's name with `_` written `-` (Runtime 396c62e6 `contracts/lab-operations.json:
/// 3871-3884`; `apps/actinglab/src/cli_module/words.rs:8-11`). A value that is empty, or begins
/// with `-` and so would be read as an option, is refused with its parameter named: nothing runs.
pub fn add_words(request: &AddRequest) -> Result<Vec<String>, Said> {
    let index = request.mumu_index.to_string();
    let mut given: Vec<(&str, &str)> = vec![
        ("--game", request.game.as_str()),
        ("--server", request.server.as_str()),
        ("--mumu-index", index.as_str()),
        ("--touch-backend", request.touch_backend.as_str()),
        ("--capture-backend", request.capture_backend.as_str()),
    ];
    if let Some(like) = &request.like {
        given.push(("--like", like.as_str()));
    }
    for (name, value) in std::iter::once(("<alias>", request.alias.as_str())).chain(given.iter().copied()) {
        if value.is_empty() || value.starts_with('-') {
            return Err(Said::new(
                format!("{name} 的值「{value}」不能作为 Lab 命令里的一个词（空的，或以 - 开头）"),
                format!("the value \"{value}\" of {name} cannot be a word of the Lab's command line (empty, or beginning with -)"),
            ));
        }
    }
    let mut words = vec!["instance".to_owned(), "add".to_owned(), request.alias.clone()];
    for (name, value) in given {
        words.push(name.to_owned());
        words.push(value.to_owned());
    }
    Ok(words)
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
/// this one may not open counts as there); only the console that adds creates it ([`hold_add_mutex`]).
pub fn add_mutex_name(root: &Path) -> String {
    let mut hasher = Hasher::new();
    hasher
        .write_all(fold(&root.to_string_lossy()).as_bytes())
        .expect("a hash in memory takes every byte");
    let (digest, _) = hasher.finish();
    format!("Global\\ActingCommand-UI-add-instance-{}", &digest[..32])
}

/// The root's add mutex ([`add_mutex_name`]) created and kept by the console that adds, for as long
/// as it keeps what this answers (slice D2); `Ok(None)` when it exists already: another console
/// adds to the root, and nothing is kept.
pub fn hold_add_mutex(root: &Path) -> Result<Option<HeldMutex>, Said> {
    platform::hold_mutex(&add_mutex_name(root))
}

/// The words for a phone: the panel adds an emulator only. The console's own choice: the Lab's
/// `instance add` takes an iOS handset since Runtime 0.12.117 and an Android one since 0.12.126
/// (Runtime 396c62e6 `contracts/install-cli.md:1058-1133`).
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
            "这个安装的 actinglab-mcp.exe 正在运行（进程 {pids}），一次 Lab 操作{zh}可能还在它里面进行，看不出有没有做完。等它停下，或稍后点「重读」。"
        ),
        format!(
            "This installation's actinglab-mcp.exe is running (pid {pids}), and a Lab operation{en} may still be going on inside it; whether it is done cannot be told. Wait for it to stop, or press \"Read Again\" later."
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

/// Prerequisite 7. An entry whose idle action in effect is `stop_emulator` must carry
/// `start_emulator: true` (Runtime 396c62e6 `contracts/runtime-config.md:1441-1445`), which
/// `instance add` writes only by copying it from a sibling of the same game and server (`--like`,
/// [`like_sibling`]; `instance_add.rs:300-305, 641-686`). So with the file's idle action
/// `stop_emulator`, an add of `choice` (a game and a server) passes only when such a sibling
/// starts its emulator; with no choice yet, when any game and server has one. A Runtime whose idle
/// action in effect is `stop_emulator` while the file's is another (an instruction given at run
/// time) still stops every add: the hot path's dry run refuses it before anything is written, the
/// restart path `instance_instruction_conflict` in its hold. Both values are looked at while the
/// Runtime runs, since the live build's check-config judges the file.
fn idle_gate(config: &Result<RootConfig, Said>, runtime: &RuntimeNow, choice: Option<(&str, &str)>) -> Gate {
    let file = match config {
        Ok(config) => config.idle_action.clone(),
        Err(why) => Err(why.clone()),
    };
    let effect = match runtime {
        RuntimeNow::Online(online) => Some(online.idle_action.clone()),
        _ => None,
    };
    let stop = IdleAction::StopEmulator.as_str();
    let stops = |value: &Result<String, Said>| value.as_deref() == Ok(stop);
    if stops(&file) {
        let starter = match (config, choice) {
            (Ok(config), Some((game, server))) => {
                like_sibling(&config.document, game, server).is_some_and(|sibling| sibling.starts_emulator)
            }
            (Ok(config), None) => any_starter(&config.document),
            (Err(why), _) => return Gate::Unknown(why.clone()),
        };
        return match (starter, choice) {
            (true, _) => Gate::Met,
            (false, Some(_)) => Gate::Unmet(Said::new(
                "这个安装的空闲动作是「关模拟器」，新应用得由 Runtime 开模拟器；所选的游戏和服还没有这样设好的模拟器应用可以照抄，所以加不了。",
                "This installation's idle action is \"stop the emulator\", so a new application must have its emulator started by the Runtime; the game and server chosen have no emulator application set so to copy, so it cannot be added.",
            )),
            (false, None) => Gate::Unmet(Said::new(
                "这个安装的空闲动作是「关模拟器」，新应用得由 Runtime 开模拟器；这只能照抄同游戏、同服一个已经这样设好的模拟器应用，而这里还没有，所以暂时加不了。",
                "This installation's idle action is \"stop the emulator\", so a new application must have its emulator started by the Runtime, which it can only copy from an emulator application of the same game and server set so; there is none here, so none can be added for now.",
            )),
        };
    }
    if let Some(effect) = &effect {
        if stops(effect) {
            if let Err(why) = &file {
                return Gate::Unknown(Said::new("读不出配置文件里的空闲动作", "the configuration file's idle action cannot be read").with_said(why));
            }
            return Gate::Unmet(Said::new(
                "在跑的 Runtime 的空闲动作被临时改成了「关模拟器」，配置文件里却不是；这种情况下新应用加不进去。",
                "The running Runtime's idle action was set to \"stop the emulator\" at run time while the configuration file's is another; no application can be added while it is so.",
            ));
        }
    }
    match [Some(file), effect].into_iter().flatten().find_map(Result::err) {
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
/// cannot be read, for any reason but its absence, makes the answer not known. The problem report
/// (`report_export`) finds the root's Lab the same way.
pub(crate) fn look_for_lab(root: &Path) -> Result<Option<PathBuf>, Said> {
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

/// `<program> --json <words…>` as `Lab-救急` in the root.
fn lab_spec<S: AsRef<str>>(program: &Path, root: &Path, words: &[S]) -> Spec {
    let mut spec = Spec::new(program)
        .arg("--json")
        .env(INITIATOR_VARIABLE, RESCUE_INITIATOR)
        .cwd(root);
    for word in words {
        spec = spec.arg(word.as_ref());
    }
    spec
}

/// The answer's sentence when another process held its pipes and its result line is not whole.
pub(crate) fn not_whole(answer: &Answer) -> Said {
    Said::new(
        "Lab 已经结束，但它的输出被别的进程占着，回答不完整",
        "the Lab has ended, but another process holds its output and its answer is not whole",
    )
    .with(&answer.command)
}

/// [`lab_spec`] run, ended at `timeout`: a read-only row. An answer whose pipes another process
/// held is taken only with its result line whole (`acui_host::child`). [`run_add`] runs the one
/// row that changes the installation on the same spec, never ended.
fn run_lab(program: &Path, root: &Path, words: &[&str], timeout: Duration) -> Result<Answer, Said> {
    let spec = lab_spec(program, root, words);
    let answer = lab::answer_or_left(&spec, timeout, OnTimeout::End, OnHeld::Take).map_err(|failed| failed.reason)?;
    if answer.held && whole_line(&answer.stdout).is_none() {
        return Err(not_whole(&answer));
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

/// One `actinglab.exe`, `actinglab-mcp.exe` or `actingcommand-actingd.exe` process: its path and
/// its command line, each `None` when this user cannot read it (another user's, or an elevated
/// one).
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
    $names = @('actinglab.exe', 'actinglab-mcp.exe', 'actingcommand-actingd.exe'); \
    $rows = @(Get-CimInstance -ClassName Win32_Process | \
    Where-Object { $names -contains $_.Name } | \
    ForEach-Object { [pscustomobject]@{ pid = [uint32]$_.ProcessId; name = [string]$_.Name; path = $_.ExecutablePath; command_line = $_.CommandLine } }); \
    ConvertTo-Json -InputObject $rows -Depth 3 -Compress";

/// The query for the processes `pids` alone: [`PROCESS_QUERY`]'s rows, `[]` when none of them runs.
fn recheck_query(pids: &[u32]) -> String {
    let filter = pids.iter().map(|pid| format!("ProcessId={pid}")).collect::<Vec<_>>().join(" OR ");
    format!(
        "$ErrorActionPreference = 'Stop'; \
        [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; \
        $names = @('actinglab.exe', 'actinglab-mcp.exe', 'actingcommand-actingd.exe'); \
        $rows = @(Get-CimInstance -ClassName Win32_Process -Filter '{filter}' | \
        Where-Object {{ $names -contains $_.Name }} | \
        ForEach-Object {{ [pscustomobject]@{{ pid = [uint32]$_.ProcessId; name = [string]$_.Name; path = $_.ExecutablePath; command_line = $_.CommandLine }} }}); \
        ConvertTo-Json -InputObject $rows -Depth 3 -Compress"
    )
}

/// `first` with each process whose path could not be read replaced by what `again` saw of the same
/// pid and name: gone when `again` has none (it ended meanwhile, so it is no one at work), its row
/// when its path is now read, still unread otherwise. A process whose path was read stays as it was.
fn merge_recheck(first: Vec<ProcessSeen>, again: &[ProcessSeen]) -> Vec<ProcessSeen> {
    first
        .into_iter()
        .filter_map(|process| {
            if process.path.is_some() {
                return Some(process);
            }
            again
                .iter()
                .find(|seen| seen.pid == process.pid && seen.name.eq_ignore_ascii_case(&process.name))
                .cloned()
        })
        .collect()
}

/// The `actinglab.exe`, `actinglab-mcp.exe` and `actingcommand-actingd.exe` processes: one query,
/// then each whose path could not be read looked at again by pid, [`PATH_RECHECKS`] times
/// [`PATH_RECHECK_PAUSE`] apart ([`merge_recheck`]); one still unread after that is kept unread.
fn list_processes() -> Result<Vec<ProcessSeen>, Said> {
    let mut seen = query_processes(PROCESS_QUERY)?;
    for _ in 0..PATH_RECHECKS {
        let unread: Vec<u32> = seen.iter().filter(|process| process.path.is_none()).map(|process| process.pid).collect();
        if unread.is_empty() {
            break;
        }
        std::thread::sleep(PATH_RECHECK_PAUSE);
        let again = query_processes(&recheck_query(&unread))?;
        seen = merge_recheck(seen, &again);
    }
    Ok(seen)
}

/// One run of a process `query` ([`PROCESS_QUERY`], [`recheck_query`]) and its rows.
fn query_processes(query: &str) -> Result<Vec<ProcessSeen>, Said> {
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
        .arg(query);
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
                format!(
                    "有一个 {} 隔一会儿再看仍读不到程序路径（可能是别的用户或管理员权限在跑），不知道它是不是这个安装的",
                    process.name
                ),
                format!(
                    "the program path of an {} still cannot be read when looked at again (perhaps another user's, or elevated), so whether it is this installation's is not known",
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
// The add (slice D1; Runtime 396c62e6 for every Runtime line of this section).

/// An answer's top code: done.
const DONE: &str = "install_command_done";
/// An answer's top code: refused, `install_refusal` saying why.
const REFUSED: &str = "install_command_refused";
/// An answer's top code: a step failed after the operation changed the disk; its journal and
/// `install\current.json` stay for `op resume` and `undo` (`crates/lab-rescue/src/install/
/// journal.rs:674-683`).
const INTERRUPTED: &str = "install_operation_interrupted";
/// Runtime 0.12.170 (Workflow #515 START-ROLLBACK): the new configuration did not start and the
/// operation put the replaced file back by itself, every step of the return run (Runtime
/// 55c400e2 `crates/lab-rescue/src/install/deploy.rs:2084-2101`; `contracts/install-cli.md`, "The
/// return to the replaced configuration").
const ROLLED_BACK: &str = "config_rolled_back";
/// The refusals that leave the configuration file as it was, by the Lab's contract
/// (`contracts/lab-operations.json:3895`; `crates/lab-rescue/src/rescue.rs:1759-1805`;
/// `crates/lab-rescue/src/install/instance_change.rs:250-277, 636-700`): a live file changed since
/// the candidate was composed, the state disk below its line or unread, a run-time instruction the
/// new file cannot carry, the Runtime's refusal of the candidate (its dry run, or its apply with the
/// file put back or left as another hand replaced it), a dry run with no answer; and the refusals
/// before the operation opens: the stopped rule, the writer lock, an unfinished operation, the
/// asked instance, an unanswered check-config, a binding file changed. [`judge`] takes one of them
/// as nothing changed only when the file is not the candidate.
const UNMOVED: [&str; 15] = [
    "bindings_changed",
    "config_base_changed",
    "state_disk_low",
    "state_disk_unreadable",
    "instance_instruction_conflict",
    "config_refused_by_target",
    "runtime_not_running",
    "swap_not_reversed",
    "runtime_running",
    "owner_lock_held",
    "processes_unreadable",
    "writer_lock_failed",
    "operation_unfinished",
    "instance_invalid",
    "check_config_unanswered",
];
/// The first words of a `next` form that is no row of the root's Lab: `actingctl`, which Runtime
/// 0.12.168 no longer ships, and an installer form the module did not put in its own words
/// (`crates/lab-rescue/src/rescue.rs:686-704`).
const NOT_LAB_ROWS: [&str; 2] = ["actingctl", "install"];

/// One form of an answer's `next`, as the Lab wrote it.
#[derive(Debug, Clone, PartialEq)]
pub struct NextStep {
    /// Its name: `release_hold`, `start`, `up`, `alive`, `undo`, `selfcheck`, `instance_add`, …
    pub key: String,
    /// The form, verbatim.
    pub form: Value,
    /// Its words when it is one row of the root's Lab (a list of words, the first neither
    /// `actingctl` nor `install`): what may be run through the Lab. `None` for an `actingctl` form
    /// (`actingctl_release_hold`, `actingctl_resume`, `actingctl_resume_global`, the `pause_added`
    /// of a hold: `rescue.rs:631-684, 2688-2699`), which no button offers.
    pub lab_words: Option<Vec<String>>,
    /// The console's plain words for it ([`next_said`]); `None` for a form that is no row of the
    /// Lab's, or a name the console does not know: the panel shows those as the Lab wrote them.
    pub said: Option<Said>,
}

/// The plain words of a `next` form by its name: the module's `release-hold`, the start (`start`
/// of a hold kept, `up` of an add done with no Runtime to check it), `alive`, `undo`, an add's
/// `selfcheck` and `instance_add` again (`crates/lab-rescue/src/install/instance_change.rs:
/// 1022-1040, 641`), `op resume` and `op status`; `None` for any other name, `actingctl_*` among
/// them.
pub fn next_said(key: &str) -> Option<Said> {
    let (zh, en) = match key {
        "release_hold" => (
            "放开这次添加按住的其他应用，以及它挂的全局暂停",
            "release the other applications this add held, and the global pause it set",
        ),
        "start" | "up" => ("启动 Runtime", "start the Runtime"),
        "alive" => ("问看门狗，重启后的 Runtime 算不算活着", "ask the watchdog whether the restarted Runtime counts as alive"),
        "undo" => ("撤回这次操作，把换下的配置文件放回去", "undo the operation, putting the replaced configuration file back"),
        "selfcheck" => (
            "给新应用的设备做一次自检，让 Runtime 重新看着它",
            "self-check the new application's device, so that the Runtime watches it again",
        ),
        "instance_add" => ("再添加一次：这次 Runtime 要重启才加得上", "add it again: this time the Runtime restarts to take it"),
        "resume" => ("接着做完这次操作", "finish the operation"),
        "status" => ("看这次操作的记录", "look at the operation's journal"),
        _ => return None,
    };
    Some(Said::new(zh, en))
}

/// The words of `form` when it is one row of the root's Lab.
fn lab_row(form: &Value) -> Option<Vec<String>> {
    let words = form
        .as_array()?
        .iter()
        .map(|word| word.as_str().map(str::to_owned))
        .collect::<Option<Vec<String>>>()?;
    let first = words.first()?;
    (!NOT_LAB_ROWS.contains(&first.as_str())).then_some(words)
}

/// Each form of `line`'s `next`, in the order the line keeps them.
pub fn next_steps(line: &Value) -> Vec<NextStep> {
    let Some(next) = line.get("next").and_then(Value::as_object) else {
        return Vec::new();
    };
    next.iter()
        .map(|(key, form)| {
            let lab_words = lab_row(form);
            let said = lab_words.as_ref().and_then(|_| next_said(key));
            NextStep {
                key: key.clone(),
                form: form.clone(),
                lab_words,
                said,
            }
        })
        .collect()
}

/// `op status <id>`: where an interrupted operation is found again.
pub fn status_words(operation_id: &str) -> Vec<String> {
    vec!["op".to_owned(), "status".to_owned(), operation_id.to_owned()]
}

/// The Lab's own words in an answer, as it wrote them.
#[derive(Debug, Clone, PartialEq)]
pub struct LabWords {
    /// Its top outcome on one line (`acui_host::child::outcome_text`): the code, its category, its
    /// values and every link.
    pub outcome: String,
    /// The line's `message`, when it has one.
    pub message: Option<String>,
    /// Its `next`.
    pub next: Vec<NextStep>,
}

/// `line`'s [`LabWords`].
pub fn lab_words(line: &Value) -> LabWords {
    LabWords {
        outcome: child::outcome_text(&line["outcome"]),
        message: line.get("message").and_then(Value::as_str).map(str::to_owned),
        next: next_steps(line),
    }
}

/// What an add came to, by its answer ([`judge`]).
#[derive(Debug, Clone, PartialEq)]
pub enum AddResult {
    /// Added: the new entry is in the configuration, starting paused (`instance.added`) until a
    /// person resumes it, and the Runtime took it ([`Route::Hot`], [`Route::Restart`]) or reads it
    /// at its next start ([`Route::Stopped`]). `fell_back`: the hot path was tried and the Runtime
    /// could not take the change, so the Lab restarted it (a `dry_run` or `apply` step refused,
    /// which is the path chosen and no failure).
    Added { route: Route, fell_back: bool, operation_id: Option<String>, lab: LabWords },
    /// `post_check_failed`: the new entry is in the configuration and the Runtime took it, but a
    /// check after did not pass (`failed_checks`; `instance_change.rs:560-635`). Said in the Lab's
    /// own words alone ([`AddResult::said`] is `None`). `hold`: the restart path's hold, when it
    /// stays.
    Unchecked { operation_id: Option<String>, failed_checks: Vec<String>, hold: Option<String>, lab: LabWords },
    /// The configuration changed (a `swap` or `pause_added` step, an `apply` done, or the file now
    /// the candidate) and the add stopped before its end. `hold`: the reason of the hold that stays
    /// on the other applications; `new_unpaused`: `next` names `pause_added`, the new instance not
    /// paused.
    Halfway { operation_id: Option<String>, hold: Option<String>, new_unpaused: bool, lab: LabWords },
    /// Refused, the configuration as it was. `refusal`: its `install_refusal`, when the outcome
    /// carries one; `hold`: the reason of a hold whose hand-back failed, which stays.
    NotAdded { refusal: Option<String>, hold: Option<String>, lab: LabWords },
    /// `config_rolled_back`: the new configuration did not start, and the operation put the former
    /// file back by itself. Its answer keeps the refused swap among its `steps`, the instance that
    /// was not added under `added` and the new file's `config_sha256`, so none of them is read: only
    /// `rollback`'s `config_restored`, `runtime_running` and `released` (Runtime 55c400e2
    /// `crates/lab-rescue/src/install/deploy.rs`, `config_rollback_value`). When `released` is
    /// false, `next` names `release_hold`, shown as the Lab wrote it.
    RolledBack {
        operation_id: Option<String>,
        config_restored: Option<bool>,
        runtime_running: Option<bool>,
        released: Option<bool>,
        lab: LabWords,
    },
    /// Interrupted (`install_operation_interrupted`): its journal stays, `op status <id>` reads it
    /// ([`status_words`]), `op resume` or `undo` ends it; the file may have changed.
    Interrupted { operation_id: Option<String>, lab: LabWords },
    /// Whether it was added cannot be told: why; the Lab's words when it answered a line.
    Unknown { why: Said, lab: Option<LabWords> },
}

impl AddResult {
    /// The Lab's own words of the answer; `None` when it answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::Added { lab, .. }
            | Self::Unchecked { lab, .. }
            | Self::Halfway { lab, .. }
            | Self::NotAdded { lab, .. }
            | Self::RolledBack { lab, .. }
            | Self::Interrupted { lab, .. } => Some(lab),
            Self::Unknown { lab, .. } => lab.as_ref(),
        }
    }

    /// The console's sentence for it; `None` for [`AddResult::Unchecked`], which the panel says in
    /// the Lab's own words ([`AddResult::lab`]).
    pub fn said(&self) -> Option<Said> {
        Some(match self {
            Self::Added { route: Route::Hot, .. } => Said::new(
                "加上了：Runtime 没有重启，其他应用照常运行；新应用先暂停着，恢复后才开始调度。",
                "Added: the Runtime did not restart and the other applications ran on; the new application is paused until it is resumed.",
            ),
            Self::Added { route: Route::Restart, fell_back, .. } => {
                let said = Said::new(
                    "加上了：Runtime 重启过一次，其他应用已经放开；新应用先暂停着，恢复后才开始调度。",
                    "Added: the Runtime restarted once and the other applications are released; the new application is paused until it is resumed.",
                );
                if *fell_back {
                    said.with_said(&Said::new(
                        "Runtime 收不了不重启的添加，所以按老办法重启了",
                        "the Runtime could not take the add without a restart, so it was restarted",
                    ))
                } else {
                    said
                }
            }
            Self::Added { route: Route::Stopped, .. } => Said::new(
                "加上了：Runtime 没在运行，只改了配置文件；下次启动后新应用先暂停着，恢复后才开始调度。",
                "Added: the Runtime is not running, so only the configuration file changed; once it starts, the new application is paused until it is resumed.",
            ),
            Self::Unchecked { .. } => return None,
            Self::RolledBack { config_restored, runtime_running, released, .. } => {
                let mut said = Said::new(
                    "没加成：新配置起不来，已经自己退回原来的配置",
                    "Not added: the new configuration did not start, so the operation put the former one back by itself",
                );
                if *config_restored == Some(false) {
                    said = said.with_said(&Said::new(
                        "可 Lab 说原来的配置没有放回去",
                        "yet the Lab says the former configuration is not back",
                    ));
                }
                match runtime_running {
                    Some(true) => said = said.with_said(&Said::new("Runtime 在跑", "the Runtime runs")),
                    Some(false) => {
                        said = said.with_said(&Said::new("Runtime 现在没在跑", "the Runtime is not running now"))
                    }
                    None => {}
                }
                if *released == Some(false) {
                    said = said.with_said(&Said::new(
                        "其他应用还被按着，照下面 Lab 给的下一步放开",
                        "the other applications are still held: release them with the Lab's next step below",
                    ));
                }
                said
            }
            Self::Halfway { hold, new_unpaused, .. } => {
                let mut said = Said::new(
                    "新应用已经写进配置，但添加没有做完",
                    "The new application is in the configuration, but the add did not finish",
                );
                if let Some(reason) = hold {
                    said = said.with_said(&Said::new(
                        format!("其他应用还被按住（{reason}）"),
                        format!("the other applications are still held ({reason})"),
                    ));
                }
                if *new_unpaused {
                    said = said.with_said(&Said::new("新应用还没挂上暂停", "the new application is not paused yet"));
                }
                said
            }
            Self::NotAdded { refusal, hold, .. } => {
                let (zh, en) = match refusal.as_deref() {
                    Some("config_base_changed") => (
                        "没有加上，配置没有改：配置文件在这期间被别处改过。点「重读」再试。",
                        "Not added, the configuration unchanged: the configuration file was changed elsewhere meanwhile. Press \"Read Again\" and try again.",
                    ),
                    Some("state_disk_low") => (
                        "没有加上，配置没有改：状态盘的剩余空间低于配置里的下限，不能重启 Runtime。",
                        "Not added, the configuration unchanged: the state disk has less free space than the configuration's line, so the Runtime cannot be restarted.",
                    ),
                    Some("state_disk_unreadable") => (
                        "没有加上，配置没有改：读不出状态盘的剩余空间，不能重启 Runtime。",
                        "Not added, the configuration unchanged: the state disk's free space cannot be read, so the Runtime cannot be restarted.",
                    ),
                    Some("instance_instruction_conflict") => (
                        "没有加上，配置没有改：Runtime 运行中改过的设置带不进新配置。",
                        "Not added, the configuration unchanged: a setting changed while the Runtime runs cannot be carried into the new configuration.",
                    ),
                    Some("config_refused_by_target") => (
                        "没有加上：Runtime 不收这份新配置。",
                        "Not added: the Runtime does not take the new configuration.",
                    ),
                    Some("runtime_not_running") => (
                        "没有加上，配置没有改：Runtime 没有回答。",
                        "Not added, the configuration unchanged: the Runtime did not answer.",
                    ),
                    Some("swap_not_reversed") => (
                        "没有加上：配置文件被别处换过，Lab 没有动它。",
                        "Not added: the configuration file was replaced elsewhere, and the Lab left it alone.",
                    ),
                    _ => ("没有加上，配置没有改。", "Not added, the configuration unchanged."),
                };
                let said = Said::new(zh, en);
                match hold {
                    Some(reason) => said.with_said(&Said::new(
                        format!("但其他应用还被按住（{reason}）"),
                        format!("but the other applications are still held ({reason})"),
                    )),
                    None => said,
                }
            }
            Self::Interrupted { operation_id, .. } => {
                let id = operation_id.as_deref().unwrap_or("?");
                Said::new(
                    format!("添加在半路中断了（编号 {id}），配置文件可能已经换了，看门狗在这期间不管 Runtime。先用 op status {id} 看 Lab 的记录，弄清楚之前不要再加。"),
                    format!("The add was interrupted half-way (operation {id}); the configuration file may have changed, and meanwhile the watchdog leaves the Runtime alone. Read the Lab's journal with op status {id} first, and add nothing until it is clear."),
                )
            }
            Self::Unknown { why, .. } => Said::new(
                "不知道应用加上没有，弄清楚之前不要再加",
                "Whether the application was added is not known; add nothing until it is clear",
            )
            .with_said(why),
        })
    }
}

/// What [`run_add`] came to.
#[derive(Debug, Clone, PartialEq)]
pub enum AddRun {
    /// Not run: `install_guard` found an installer operation under the root, or could not try its
    /// writer lock.
    NotRun(InstallState),
    /// Not run: a value of the request cannot be a word of the Lab's line ([`add_words`]).
    Refused(Said),
    /// The Lab ran: its command line, and what the add came to.
    Ran { command: String, result: AddResult },
    /// The Lab still ran at [`ADD_TIMEOUT`] and was left running: it may still be adding.
    LeftRunning { command: String, why: Said },
}

/// The names of `line`'s steps' members `step`, with each step.
fn steps_of(line: &Value) -> Vec<(&str, &Value)> {
    line.get("steps")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|step| Some((step.get("step")?.as_str()?, step)))
        .collect()
}

/// Whether an outcome envelope's category is success, info or warning (a step or an answer that did
/// not refuse or fail).
fn passed(outcome: &Value) -> bool {
    matches!(outcome.get("category").and_then(Value::as_str), Some("success" | "info" | "warning"))
}

/// How the steps say the configuration changed: an `apply` done whose evidence does not say the
/// file was put back (the hot path, `rescue.rs:2028-2043`), else a `swap` or `pause_added` step
/// (the restart or the stopped path, `rescue.rs:1884-1888`); `None` when no step says so.
fn changed_by(steps: &[(&str, &Value)]) -> Option<Route> {
    let applied = steps.iter().any(|(name, step)| {
        *name == "apply"
            && passed(&step["outcome"])
            && step.pointer("/result/evidence/put_back").and_then(Value::as_bool) != Some(true)
    });
    if applied {
        return Some(Route::Hot);
    }
    steps
        .iter()
        .any(|(name, _)| matches!(*name, "swap" | "pause_added"))
        .then_some(Route::Restart)
}

/// The reason of the hold an answer says stays (`hold` `{reason, kept: true}`,
/// `crates/lab-rescue/src/install/hold.rs:404-417`).
fn kept_hold(line: &Value) -> Option<String> {
    let hold = line.get("hold")?;
    (hold.get("kept").and_then(Value::as_bool) == Some(true))
        .then(|| hold.get("reason").and_then(Value::as_str).map(str::to_owned))
        .flatten()
}

/// Judges the Lab's answer to `instance add`: its exit `code`, its result `line` (`None` when it
/// wrote no whole one), and the SHA-256 of the configuration file `before` the run and `after` it.
///
/// - No line, or an exit code that does not go with the outcome's category (exit 0 for success,
///   info or warning, else not: `crates/lab-ops/src/cli_line.rs:171-177`): not known.
/// - `install_operation_interrupted`: interrupted.
/// - Done: added, by the steps: an `apply` done is the hot path, a `swap` the restart path while
///   `runtime_running` is true and the stopped path while it is false; done with neither is not
///   known.
/// - Refused or failed: `post_check_failed` is added and not checked; a step that changed the
///   configuration makes it half-way; no `check_config` step, nothing was written (every refusal
///   before the candidate leaves the root as it was, `rescue.rs:2099-2108`); the file now the
///   candidate (`check_config`'s `result.sha256`) half-way (a restart path that stopped after its
///   swap answers no `swap` step, `rescue.rs:1856-1883`); a refusal of [`UNMOVED`], or the file as
///   it was before, not added; else not known.
pub fn judge(code: Option<i32>, line: Option<&Value>, before: &Result<String, Said>, after: &Result<String, Said>) -> AddResult {
    let Some(line) = line else {
        return AddResult::Unknown {
            why: Said::new("Lab 没有给出完整的一行回答", "the Lab answered no whole result line"),
            lab: None,
        };
    };
    let lab = lab_words(line);
    let outcome = &line["outcome"];
    let ok = passed(outcome);
    let failed = matches!(outcome.get("category").and_then(Value::as_str), Some("error" | "fatal"));
    if !((ok && code == Some(0)) || (failed && code.is_some_and(|code| code != 0))) {
        let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
        return AddResult::Unknown {
            why: Said::new("Lab 的退出码和它回答的结果对不上", "the Lab's exit code does not go with the outcome it answered")
                .with(format!("exit {exit}: {}", lab.outcome)),
            lab: Some(lab),
        };
    }
    let top = outcome.get("code").and_then(Value::as_str);
    let operation_id = outcome
        .pointer("/values/install_operation_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if top == Some(INTERRUPTED) {
        return AddResult::Interrupted { operation_id, lab };
    }
    // Before any swap or SHA: its steps keep the refused swap, which is no change.
    let refusal_code = outcome.pointer("/values/install_refusal").and_then(Value::as_str);
    if top == Some(ROLLED_BACK) || refusal_code == Some(ROLLED_BACK) {
        let flag = |member: &str| line.get("rollback").and_then(|rollback| rollback.get(member)).and_then(Value::as_bool);
        return AddResult::RolledBack {
            operation_id,
            config_restored: flag("config_restored"),
            runtime_running: flag("runtime_running"),
            released: flag("released"),
            lab,
        };
    }
    let steps = steps_of(line);
    let changed = changed_by(&steps);
    if ok {
        let fell_back = steps.iter().any(|(name, step)| matches!(*name, "dry_run" | "apply") && !passed(&step["outcome"]));
        let route = match (top, changed, line.get("runtime_running").and_then(Value::as_bool)) {
            (Some(DONE), Some(Route::Hot), _) => Some(Route::Hot),
            (Some(DONE), Some(_), Some(true)) => Some(Route::Restart),
            (Some(DONE), Some(_), Some(false)) => Some(Route::Stopped),
            _ => None,
        };
        return match route {
            Some(route) => AddResult::Added {
                route,
                fell_back: fell_back && route == Route::Restart,
                operation_id,
                lab,
            },
            None => AddResult::Unknown {
                why: Said::new(
                    "Lab 说做完了，但回答里看不出配置换了没有",
                    "the Lab says it is done, but its answer does not show whether the configuration changed",
                )
                .with(&lab.outcome),
                lab: Some(lab),
            },
        };
    }
    let refusal = outcome
        .pointer("/values/install_refusal")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let hold = kept_hold(line);
    if top == Some(REFUSED) && refusal.as_deref() == Some("post_check_failed") {
        let failed_checks = line
            .get("failed_checks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        return AddResult::Unchecked { operation_id, failed_checks, hold, lab };
    }
    let halfway = |operation_id, hold, lab: LabWords| AddResult::Halfway {
        operation_id,
        hold,
        new_unpaused: lab.next.iter().any(|step| step.key == "pause_added"),
        lab,
    };
    if changed.is_some() {
        return halfway(operation_id, hold, lab);
    }
    let candidate = steps
        .iter()
        .find(|(name, _)| *name == "check_config")
        .and_then(|(_, step)| step.pointer("/result/sha256").and_then(Value::as_str));
    let Some(candidate) = candidate else {
        return AddResult::NotAdded { refusal, hold, lab };
    };
    if after.as_ref().is_ok_and(|after| after.eq_ignore_ascii_case(candidate)) {
        return halfway(operation_id, hold, lab);
    }
    let as_before = matches!((before, after), (Ok(before), Ok(after)) if before.eq_ignore_ascii_case(after));
    if as_before || refusal.as_deref().is_some_and(|refusal| UNMOVED.contains(&refusal)) {
        return AddResult::NotAdded { refusal, hold, lab };
    }
    let shown = |sha: &Result<String, Said>| match sha {
        Ok(sha) => sha.clone(),
        Err(why) => why.to_string(),
    };
    AddResult::Unknown {
        why: Said::new("判不出配置文件换了没有", "whether the configuration file changed cannot be told").with(format!(
            "before {}, after {}, candidate {candidate}; {}",
            shown(before),
            shown(after),
            lab.outcome
        )),
        lab: Some(lab),
    }
}

/// The SHA-256 of the root's configuration file, as [`judge`] compares it.
fn config_sha(root: &Path) -> Result<String, Said> {
    let path = root.join(CONFIG_FILE);
    sha256_file(&path, &mut |_| {})
        .map(|(sha, _)| sha)
        .map_err(|error| Said::new("配置文件读不出", "the configuration file cannot be read").with(format!("{}: {error}", path.display())))
}

/// Adds the instance `request` asks for to `root` with the root's Lab `program`: once
/// `install_guard::clear_to_run` finds no installer operation under the root, `instance add`
/// ([`add_words`]) as `Lab-救急` in the root, never ended ([`ADD_TIMEOUT`]), its answer judged
/// ([`judge`]) with the configuration file's SHA-256 before and after it. Its command line and its
/// whole answer go to `log`. It runs the Lab and waits for it, for minutes: call it off the
/// window's thread, and only with the panel's prerequisites met for the choice
/// ([`Panel::blocker`], [`Panel::idle_gate_for`]) and the root's add mutex held
/// ([`add_mutex_name`]).
pub fn run_add(root: &Path, program: &Path, request: &AddRequest, log: &mut dyn FnMut(Said)) -> AddRun {
    let words = match add_words(request) {
        Ok(words) => words,
        Err(why) => return AddRun::Refused(why),
    };
    let state = install_guard::clear_to_run(root, GUARD_LOOKS_APART);
    if state != InstallState::Idle {
        log(Said::new("安装器有操作在进行，没有跑添加", "an installer operation is under way, so the add was not run").with(state.describe()));
        return AddRun::NotRun(state);
    }
    let before = config_sha(root);
    let spec = lab_spec(program, root, words.as_slice());
    let command = spec.text();
    log(Said::new("用 Lab 添加应用", "adding an application with the Lab").with(&command));
    let answered = lab::answer_or_left(&spec, ADD_TIMEOUT, OnTimeout::Leave, OnHeld::Take);
    let after = config_sha(root);
    let answer = match answered {
        Ok(answer) => answer,
        Err(failed) if failed.left_running => {
            log(Said::new("Lab 的添加超过了监控台等的时间，还在运行，没有结束它", "the Lab's add outlasted the console's wait and still runs; it was not ended")
                .with_said(&failed.reason));
            return AddRun::LeftRunning { command, why: failed.reason };
        }
        Err(failed) => {
            log(Said::new("Lab 的添加没有回答", "the Lab's add gave no answer").with_said(&failed.reason));
            return AddRun::Ran {
                command,
                result: AddResult::Unknown { why: failed.reason, lab: None },
            };
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    let mut result = judge(answer.code, line.as_ref(), &before, &after);
    if answer.held && line.is_none() {
        result = AddResult::Unknown { why: not_whole(&answer), lab: None };
    }
    AddRun::Ran { command, result }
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

/// Whether an add's journal (a `config_replace` whose input names `instance_add`) gave a running
/// Runtime its file without a restart and left that file in place without ending done: it has a
/// step `apply_change` (Runtime 396c62e6 `crates/lab-rescue/src/install/instance_change.rs:
/// 335-341`), it was not undone, its result is not `install_command_done`, and that step's evidence
/// does not say the file was put back (`put_back: true`, `instance_change.rs:636-747`). So its
/// checks after did not pass (`post_check_failed`, the file kept: `instance_change.rs:625-634`), or
/// after a refusal another hand had replaced the file, which was left (`put_back: false`). A
/// journal without steps is not known.
pub fn hot_add_left(journal: &Value) -> Result<bool, Said> {
    let steps = journal
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| Said::new("操作记录缺少 steps", "the operation's journal lacks steps"))?;
    let Some(apply) = steps
        .iter()
        .find(|step| step.get("kind").and_then(Value::as_str) == Some("apply_change"))
    else {
        return Ok(false);
    };
    if journal.get("undo").is_some_and(Value::is_object)
        || journal.pointer("/result/code").and_then(Value::as_str) == Some(DONE)
    {
        return Ok(false);
    }
    Ok(apply.pointer("/evidence/put_back").and_then(Value::as_bool) != Some(true))
}

/// While the Runtime runs and shows no add's hold: the newest operation when it is an add that the
/// hot path left ([`hot_add_left`]), running or unsure while a Lab or a rescue host is at work
/// under the root; `None` otherwise.
fn hot_left(
    program: &Path,
    root: &Path,
    status: &InstallStatus,
    activity: &Result<Activity, Said>,
) -> Result<Option<LeftAdd>, Said> {
    let Some(newest) = status.last_operations.first() else {
        return Ok(None);
    };
    if newest.kind != "config_replace" || newest.result.as_deref() == Some(DONE) {
        return Ok(None);
    }
    let journal = op_journal(program, root, &newest.operation_id)?;
    if !(journal_adds(&journal)? && hot_add_left(&journal)?) {
        return Ok(None);
    }
    if let Some(working) = at_work(activity)? {
        return Ok(Some(working));
    }
    Ok(Some(LeftAdd::HotLeft {
        operation_id: newest.operation_id.clone(),
        result: child::outcome_text(&journal["result"]),
        journal,
    }))
}

/// What an earlier console left of an add: the unfinished operation when it is an add ([`Pending`]);
/// else, while the Runtime runs, an add's hold it shows, or with none a newest operation that is an
/// add the hot path left ([`hot_left`]); else, while it is stopped, a newest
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
                // The hot path holds nothing: what it leaves is read from its journal.
                return hot_left(program, root, status, activity);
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

    fn lab_seen(pid: u32, path: Option<&str>) -> ProcessSeen {
        ProcessSeen { pid, name: "actinglab.exe".to_owned(), path: path.map(str::to_owned), command_line: None }
    }

    #[test]
    fn a_process_whose_path_was_unread_is_looked_at_again_and_one_gone_meanwhile_is_no_one() {
        let here = "X:\\Root\\tools\\actinglab.exe";
        let elsewhere = "Y:\\Check\\tools\\actinglab.exe";
        // 1 read the first time; 2 gone by the second look; 3 read the second time; 4 still unread.
        let first = vec![lab_seen(1, Some(here)), lab_seen(2, None), lab_seen(3, None), lab_seen(4, None)];
        let again = vec![lab_seen(3, Some(elsewhere)), lab_seen(4, None)];
        assert_eq!(merge_recheck(first, &again), vec![lab_seen(1, Some(here)), lab_seen(3, Some(elsewhere)), lab_seen(4, None)]);
        // The same pid under another name is another process: the one looked at is gone.
        let other = ProcessSeen { pid: 2, name: "actingcommand-actingd.exe".to_owned(), path: None, command_line: None };
        assert_eq!(merge_recheck(vec![lab_seen(2, None)], &[other]), Vec::new());
        let query = recheck_query(&[7, 9]);
        assert!(query.contains("-Filter 'ProcessId=7 OR ProcessId=9'"), "{query}");
        assert!(query.contains("ConvertTo-Json -InputObject $rows"), "{query}");
        // Only one still unread blocks, and its words say it was looked at again.
        let unread = activity_under(&[lab_seen(4, None)], Path::new("X:\\Root")).expect_err("unknown");
        assert!(unread.zh.contains("隔一会儿再看仍读不到程序路径"), "{}", unread.zh);
        let elsewhere_only = activity_under(&[lab_seen(3, Some(elsewhere))], Path::new("X:\\Root")).expect("known");
        assert!(elsewhere_only.labs.is_empty() && elsewhere_only.hosts.is_empty());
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

    // -----------------------------------------------------------------------------------------
    // The add (slice D1). The sample answers are of the shapes Runtime 396c62e6 writes
    // (`crates/lab-rescue/src/rescue.rs:838-879, 1680-2071`, its gate `install/gate_513_b1_2.rs`).

    const CANDIDATE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OLD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const OTHER: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

    fn sha(text: &str) -> Result<String, Said> {
        Ok(text.to_owned())
    }

    fn envelope(code: &str, category: &str, values: Value) -> Value {
        json!({"schema_version": "actingcommand.outcome.v1", "code": code, "category": category, "values": values})
    }

    fn done() -> Value {
        envelope("install_command_done", "success", json!({}))
    }

    fn refused(refusal: &str) -> Value {
        envelope("install_command_refused", "error", json!({"install_refusal": refusal}))
    }

    fn step(name: &str, outcome: Value, result: Value) -> Value {
        json!({"step": name, "outcome": outcome, "result": result})
    }

    fn checked() -> Value {
        step("check_config", done(), json!({"file": "actingd.config.json.part-1", "sha256": CANDIDATE}))
    }

    fn dry_run() -> Value {
        step("dry_run", done(), json!({"kind": "add", "instance_alias": "alpha-3"}))
    }

    #[test]
    fn a_configuration_put_back_by_itself_is_not_added_whatever_its_steps_and_files_say() {
        // As Runtime 0.12.170 answers it: the swap refused among the steps, the instance not added
        // under `added`, the new file's SHA, the file now the former one.
        let mut outcome = refused("config_rolled_back");
        outcome["values"]["install_operation_id"] = json!("op-9");
        let swap = step("swap", refused("runtime_start_failed"), json!({}));
        let answer = |released: bool| {
            json!({
                "added": {"alias": "alpha-3"},
                "config_sha256": CANDIDATE,
                "rollback": {"config_restored": true, "runtime_running": true, "released": released},
                "next": if released { json!({}) } else { json!({"release_hold": ["release-hold", "lab-instance-5"]}) },
                "steps": [checked(), swap.clone()],
                "outcome": outcome.clone()
            })
        };
        let whole = answer(true);
        let result = judge(Some(1), Some(&whole), &sha(OLD), &sha(OLD));
        assert_eq!(
            result,
            AddResult::RolledBack {
                operation_id: Some("op-9".to_owned()),
                config_restored: Some(true),
                runtime_running: Some(true),
                released: Some(true),
                lab: lab_words(&whole)
            }
        );
        let said = result.said().expect("a sentence");
        assert!(said.zh.starts_with("没加成：新配置起不来，已经自己退回原来的配置") && said.zh.contains("Runtime 在跑"), "{}", said.zh);
        // Still held: the sentence says so and the Lab's next carries release_hold.
        let held = answer(false);
        let result = judge(Some(1), Some(&held), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(result, AddResult::RolledBack { released: Some(false), .. }), "{result:?}");
        assert!(result.said().expect("a sentence").zh.contains("其他应用还被按着"));
        assert!(result.lab().expect("the Lab's words").next.iter().any(|step| step.key == "release_hold"));
        // A top code of its own is read the same way.
        let mut top = answer(true);
        top["outcome"] = envelope("config_rolled_back", "error", json!({}));
        assert!(matches!(judge(Some(1), Some(&top), &sha(OLD), &sha(OLD)), AddResult::RolledBack { .. }));
    }

    fn top_done(id: &str) -> Value {
        envelope(
            "install_command_done",
            "success",
            json!({"operation": "install_instance_add", "install_operation_id": id, "alias": "alpha-3"}),
        )
    }

    fn request() -> AddRequest {
        AddRequest {
            alias: "alpha-3".to_owned(),
            game: "game.a".to_owned(),
            server: "s1".to_owned(),
            mumu_index: 3,
            touch_backend: "nemu_ipc".to_owned(),
            capture_backend: "nemu_ipc".to_owned(),
            like: None,
        }
    }

    #[test]
    fn the_add_is_the_rows_words_and_refuses_a_value_read_as_an_option() {
        let mut asked = request();
        assert_eq!(
            add_words(&asked).expect("the words"),
            [
                "instance", "add", "alpha-3", "--game", "game.a", "--server", "s1", "--mumu-index", "3",
                "--touch-backend", "nemu_ipc", "--capture-backend", "nemu_ipc"
            ]
        );
        asked.like = Some("alpha-1".to_owned());
        let words = add_words(&asked).expect("the words with like");
        assert_eq!(words[words.len() - 2..], ["--like", "alpha-1"]);
        // A value the Lab's line would read as an option, or none: nothing runs.
        for broken in [
            AddRequest { alias: "-alpha".to_owned(), ..request() },
            AddRequest { server: String::new(), ..request() },
            AddRequest { like: Some("--beta".to_owned()), ..request() },
        ] {
            assert!(add_words(&broken).is_err(), "{broken:?}");
        }
        let said = add_words(&AddRequest { alias: "-alpha".to_owned(), ..request() }).expect_err("refused");
        assert!(said.en.contains("<alias>"), "{said}");
        assert!(ADD_PARAMS.contains(&"like"));
        assert_eq!(status_words("op-9"), ["op", "status", "op-9"]);
    }

    #[test]
    fn the_route_is_hot_for_an_answering_runtime_that_declares_runtime_client_21() {
        let online = RuntimeNow::Online(Online {
            pid: 7,
            idle_action: Ok("close_app".to_owned()),
            pauses: Ok(Vec::new()),
        });
        assert_eq!(route_of(&online, &Ok(true)), Some(Route::Hot));
        assert_eq!(route_of(&online, &Ok(false)), Some(Route::Restart));
        // A manifest that does not read: the Lab reads it as not declaring, so the restart path.
        assert_eq!(route_of(&online, &Err(Said::new("x", "x"))), Some(Route::Restart));
        assert_eq!(route_of(&RuntimeNow::Stopped, &Ok(true)), Some(Route::Stopped));
        for unsettled in [RuntimeNow::Unknown, RuntimeNow::NoAnswer, RuntimeNow::Starting, RuntimeNow::NotThisRoot] {
            assert_eq!(route_of(&unsettled, &Ok(true)), None, "{unsettled:?}");
        }
        let manifest = |range: Value| json!({"interfaces": {"speaks": {"runtime-client": range, "actingd-config": [1, 31]}}});
        assert_eq!(declares_hot(&manifest(json!([18, 27]))), Some(true));
        assert_eq!(declares_hot(&manifest(json!([18, 21]))), Some(true));
        assert_eq!(declares_hot(&manifest(json!([18, 20]))), Some(false));
        assert_eq!(declares_hot(&manifest(json!("27"))), None);
        assert_eq!(declares_hot(&json!({"interfaces": {}})), None);
    }

    fn sibling_config() -> Value {
        json!({
            "instances": [
                {"alias": "phone", "device": {"kind": "handset", "system": "ios"}, "start_emulator": true},
                {"alias": "emu-b", "instance_index": 1},
                {"alias": "emu-c", "instance_index": 2, "device": {"kind": "emulator"}, "start_emulator": true},
                {"alias": "emu-d", "instance_index": 3, "device": null, "start_emulator": true},
                {"alias": "-dash", "instance_index": 4, "start_emulator": true},
                {"alias": "emu-e", "instance_index": 5, "start_emulator": false, "startup_package": "pkg.e"}
            ],
            "policy": {"facts": {"instances": [
                {"instance_id": "phone", "game_id": "game.a", "server_id": "s1"},
                {"instance_id": "emu-b", "game_id": "game.a", "server_id": "s1"},
                {"instance_id": "emu-c", "game_id": "game.a", "server_id": "s1"},
                {"instance_id": "emu-d", "game_id": "game.a", "server_id": "s2"},
                {"instance_id": "-dash", "game_id": "game.a", "server_id": "s1"},
                {"instance_id": "emu-e", "game_id": "game.b", "server_id": "s1"}
            ]}}
        })
    }

    fn sibling(alias: &str, starts_emulator: bool, takes: &[&'static str]) -> Sibling {
        Sibling { alias: alias.to_owned(), starts_emulator, takes: takes.to_vec() }
    }

    #[test]
    fn like_names_an_emulator_of_the_same_game_and_server_one_that_starts_its_emulator_first() {
        let config = sibling_config();
        // The handset and the alias the line would read as an option are left out.
        assert_eq!(
            siblings(&config, "game.a", "s1"),
            [sibling("emu-b", false, &[]), sibling("emu-c", true, &["start_emulator"])]
        );
        assert_eq!(like_sibling(&config, "game.a", "s1"), Some(sibling("emu-c", true, &["start_emulator"])));
        // `device` null, or of kind emulator, is an emulator's entry.
        assert_eq!(like_sibling(&config, "game.a", "s2"), Some(sibling("emu-d", true, &["start_emulator"])));
        // One that does not start its emulator is still named: its packages are wanted.
        assert_eq!(
            like_sibling(&config, "game.b", "s1"),
            Some(sibling("emu-e", false, &["startup_package", "start_emulator"]))
        );
        assert_eq!(like_sibling(&config, "game.b", "s2"), None);
        assert_eq!(like_sibling(&config, "game.c", "s1"), None);
        assert!(any_starter(&config));
        let mut none_starts = config.clone();
        for entry in none_starts["instances"].as_array_mut().expect("instances") {
            entry["start_emulator"] = json!(false);
        }
        assert!(!any_starter(&none_starts));
        assert_eq!(like_sibling(&none_starts, "game.a", "s1"), Some(sibling("emu-b", false, &["start_emulator"])));
        // A sibling with none of the members gives nothing to take: no `--like` (the 12-16 walk).
        let bare = json!({
            "instances": [{"alias": "src", "instance_index": 77, "start_paused": true}],
            "policy": {"facts": {"instances": [{"instance_id": "src", "game_id": "game.a", "server_id": "s1"}]}}
        });
        assert_eq!(siblings(&bare, "game.a", "s1"), [sibling("src", false, &[])]);
        assert_eq!(like_sibling(&bare, "game.a", "s1"), None);
        assert_eq!(like_member_said("start_emulator").zh, "开模拟器设置");
        assert!(siblings(&json!({}), "game.a", "s1").is_empty());
        assert!(starts_emulator_said().zh.contains("自动开这台模拟器"));
    }

    fn root_config(document: Value, idle: Result<&str, Said>) -> Result<RootConfig, Said> {
        Ok(RootConfig {
            document,
            taken: BTreeSet::new(),
            bindings: Vec::new(),
            packs_root: None,
            idle_action: idle.map(str::to_owned),
            unfit: None,
        })
    }

    #[test]
    fn the_idle_gate_lets_stop_emulator_through_only_with_a_sibling_that_starts_its_emulator() {
        let stopped = RuntimeNow::Stopped;
        let online = |effect: Result<&str, Said>| {
            RuntimeNow::Online(Online {
                pid: 7,
                idle_action: effect.map(str::to_owned),
                pauses: Ok(Vec::new()),
            })
        };
        let close = root_config(sibling_config(), Ok("close_app"));
        assert_eq!(idle_gate(&close, &stopped, None), Gate::Met);
        assert_eq!(idle_gate(&close, &stopped, Some(("game.c", "s1"))), Gate::Met);
        assert_eq!(idle_gate(&close, &online(Ok("close_app")), None), Gate::Met);

        let stop = root_config(sibling_config(), Ok("stop_emulator"));
        // Some game and server has a sibling that starts its emulator: a choice may pass.
        assert_eq!(idle_gate(&stop, &stopped, None), Gate::Met);
        assert_eq!(idle_gate(&stop, &stopped, Some(("game.a", "s1"))), Gate::Met);
        assert_eq!(idle_gate(&stop, &online(Ok("stop_emulator")), Some(("game.a", "s2"))), Gate::Met);
        // A sibling that does not start its emulator, or none at all, cannot carry it.
        assert!(matches!(idle_gate(&stop, &stopped, Some(("game.b", "s1"))), Gate::Unmet(_)));
        assert!(matches!(idle_gate(&stop, &stopped, Some(("game.c", "s1"))), Gate::Unmet(_)));
        let mut none_starts = sibling_config();
        for entry in none_starts["instances"].as_array_mut().expect("instances") {
            entry["start_emulator"] = json!(false);
        }
        let stop_alone = root_config(none_starts, Ok("stop_emulator"));
        assert!(matches!(idle_gate(&stop_alone, &stopped, None), Gate::Unmet(_)));

        // Set at run time while the file says another: still no add, whatever the choice.
        let effect = idle_gate(&close, &online(Ok("stop_emulator")), Some(("game.a", "s1")));
        assert!(matches!(&effect, Gate::Unmet(said) if said.zh.contains("临时改成")), "{effect:?}");
        // A value that does not read is not known, never "passes".
        let unread = || Err(Said::new("读不出", "unread"));
        assert!(matches!(idle_gate(&close, &online(unread()), None), Gate::Unknown(_)));
        assert!(matches!(idle_gate(&root_config(sibling_config(), unread()), &stopped, None), Gate::Unknown(_)));
        assert!(matches!(idle_gate(&root_config(sibling_config(), unread()), &online(Ok("stop_emulator")), None), Gate::Unknown(_)));
        assert!(matches!(idle_gate(&Err(Said::new("x", "x")), &stopped, None), Gate::Unknown(_)));
    }

    #[test]
    fn next_forms_keep_the_labs_words_and_only_its_own_rows_get_plain_words() {
        let line = json!({
            "outcome": refused("post_check_failed"),
            "next": {
                "up": ["up"],
                "undo": ["undo", "op-1"],
                "selfcheck": ["emu", "selfcheck", "alpha-3"],
                "instance_add": ["instance", "add", "alpha-3"],
                "release_hold": ["release-hold", "lab-instance-5"],
                "actingctl_release_hold": ["actingctl", "install", "release-hold", "--root", "R", "--reason", "lab-instance-5"],
                "actingctl_resume": [["actingctl", "resume", "--state-root", "S", "--instance", "beta"]],
                "pause_added": ["actingctl", "pause", "--state-root", "S", "--instance", "alpha-3", "--reason", "instance.added"],
                "start": ["install", "start", "--root", "R"],
                "later": ["later"]
            }
        });
        let steps = next_steps(&line);
        let by = |key: &str| steps.iter().find(|step| step.key == key).expect(key).clone();
        for key in ["up", "undo", "selfcheck", "instance_add", "release_hold"] {
            let step = by(key);
            assert_eq!(step.form, line["next"][key], "{key}");
            assert!(step.lab_words.is_some() && step.said.is_some(), "{key}: {step:?}");
        }
        assert_eq!(by("undo").lab_words, Some(vec!["undo".to_owned(), "op-1".to_owned()]));
        // actingctl's forms and an installer form the module did not translate: shown as written,
        // no button, no plain words.
        for key in ["actingctl_release_hold", "actingctl_resume", "pause_added", "start"] {
            let step = by(key);
            assert_eq!(step.form, line["next"][key], "{key}");
            assert_eq!((step.lab_words, step.said), (None, None), "{key}");
        }
        // A name the console does not know: the Lab's row, without plain words.
        assert_eq!(by("later").lab_words, Some(vec!["later".to_owned()]));
        assert_eq!(by("later").said, None);
        assert_eq!(next_said("start"), next_said("up"));
        assert!(next_said("actingctl_resume").is_none());
        assert!(next_steps(&json!({"outcome": done()})).is_empty());
    }

    #[test]
    fn an_add_done_is_added_by_the_path_its_steps_show() {
        // Hot: check-config, the dry run, the apply; no hold, no restart.
        let hot = json!({
            "backup": "actingd.config.json.prev-1",
            "runtime_running": true,
            "added": {"alias": "alpha-3", "start_paused": true, "like": "emu-c", "copied": ["start_emulator"]},
            "steps": [checked(), dry_run(), step("apply", done(), json!({"evidence": {"sent": true, "verified": {"failed": []}}}))],
            "outcome": top_done("op-7")
        });
        let result = judge(Some(0), Some(&hot), &sha(OLD), &sha(CANDIDATE));
        assert_eq!(
            result,
            AddResult::Added {
                route: Route::Hot,
                fell_back: false,
                operation_id: Some("op-7".to_owned()),
                lab: lab_words(&hot)
            }
        );
        assert!(result.said().expect("said").zh.contains("没有重启"));

        // Applied though refused: the Runtime used the new file already, so checked and kept.
        let in_use = json!({
            "runtime_running": true,
            "steps": [checked(), dry_run(), step("apply", done(), json!({"evidence": {
                "refused": envelope("instance_change_refused", "error", json!({"instance_change_problem": "unsupported_change"})),
                "verified": {"failed": []}
            }}))],
            "outcome": top_done("op-7")
        });
        assert!(matches!(judge(Some(0), Some(&in_use), &sha(OLD), &sha(CANDIDATE)), AddResult::Added { route: Route::Hot, .. }));

        // Back from the dry run: its refusal is the path chosen, no failure.
        let restart_tail = [
            step("swap", done(), json!({"backup": "actingd.config.json.prev-2"})),
            step("pause_added", done(), json!({"already_paused": true})),
            step("alive", envelope("watchdog_alive", "success", json!({})), json!({})),
            step("release", done(), json!({})),
        ];
        let mut steps = vec![
            checked(),
            step(
                "dry_run",
                envelope("instance_change_refused", "error", json!({"instance_change_problem": "not_single_instance"})),
                Value::Null,
            ),
        ];
        steps.extend(restart_tail.iter().cloned());
        let fallback = json!({"runtime_running": true, "steps": steps, "outcome": top_done("op-8")});
        let result = judge(Some(0), Some(&fallback), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(result, AddResult::Added { route: Route::Restart, fell_back: true, .. }), "{result:?}");
        assert!(result.said().expect("said").zh.contains("按老办法重启"));

        // Back from the apply: the file put back, then the restart path.
        let mut steps = vec![
            checked(),
            dry_run(),
            step("apply", refused("config_refused_by_target"), json!({"evidence": {"put_back": true}})),
        ];
        steps.extend(restart_tail.iter().cloned());
        let fallback = json!({"runtime_running": true, "steps": steps, "outcome": top_done("op-8")});
        assert!(matches!(
            judge(Some(0), Some(&fallback), &sha(OLD), &sha(CANDIDATE)),
            AddResult::Added { route: Route::Restart, fell_back: true, .. }
        ));

        // A Runtime that declares less: the restart path of before, nothing tried first.
        let mut steps = vec![checked()];
        steps.extend(restart_tail.iter().cloned());
        let before = json!({"runtime_running": true, "steps": steps, "outcome": top_done("op-8")});
        assert!(matches!(
            judge(Some(0), Some(&before), &sha(OLD), &sha(CANDIDATE)),
            AddResult::Added { route: Route::Restart, fell_back: false, .. }
        ));

        // No Runtime: the swap alone.
        let stopped = json!({"runtime_running": false, "steps": [checked(), step("swap", done(), json!({}))], "outcome": top_done("op-9")});
        assert!(matches!(
            judge(Some(0), Some(&stopped), &sha(OLD), &sha(CANDIDATE)),
            AddResult::Added { route: Route::Stopped, fell_back: false, .. }
        ));

        // Done with no step that changed the file, or with no runtime_running: not known.
        let unchanged = json!({"unchanged": true, "steps": [checked()], "outcome": top_done("op-9")});
        assert!(matches!(judge(Some(0), Some(&unchanged), &sha(OLD), &sha(OLD)), AddResult::Unknown { lab: Some(_), .. }));
        let silent = json!({"steps": [checked(), step("swap", done(), json!({}))], "outcome": top_done("op-9")});
        assert!(matches!(judge(Some(0), Some(&silent), &sha(OLD), &sha(CANDIDATE)), AddResult::Unknown { .. }));
    }

    #[test]
    fn a_failed_check_after_the_apply_is_said_in_the_labs_own_words() {
        // The hot path: the file kept, no hold, no next.
        let mut outcome = refused("post_check_failed");
        outcome["values"]["install_operation_id"] = json!("op-7");
        outcome["values"]["alias"] = json!("alpha-3");
        outcome["values"]["count"] = json!(1);
        let hot = json!({"failed_checks": ["pauses"], "steps": [checked(), dry_run()], "outcome": outcome});
        let result = judge(Some(1), Some(&hot), &sha(OLD), &sha(CANDIDATE));
        assert_eq!(
            result,
            AddResult::Unchecked {
                operation_id: Some("op-7".to_owned()),
                failed_checks: vec!["pauses".to_owned()],
                hold: None,
                lab: lab_words(&hot)
            }
        );
        assert_eq!(result.said(), None, "no sentence of the console's own");
        let lab = result.lab().expect("the Lab's words");
        assert!(lab.outcome.contains("install_command_refused") && lab.outcome.contains("post_check_failed"), "{}", lab.outcome);

        // The restart path's: its hold and its next carried as the Lab wrote them.
        let next = json!({
            "release_hold": ["release-hold", "lab-instance-5"],
            "actingctl_release_hold": ["actingctl", "install", "release-hold", "--root", "R", "--reason", "lab-instance-5"]
        });
        let restart = json!({
            "hold": {"reason": "lab-instance-5", "kept": true},
            "next": next,
            "failed_checks": ["bindings"],
            "steps": [checked()],
            "message": "the post-start checks failed",
            "outcome": refused("post_check_failed")
        });
        let AddResult::Unchecked { hold, lab, failed_checks, .. } = judge(Some(1), Some(&restart), &sha(OLD), &sha(CANDIDATE)) else {
            panic!("unchecked");
        };
        assert_eq!(hold.as_deref(), Some("lab-instance-5"));
        assert_eq!(failed_checks, ["bindings"]);
        assert_eq!(lab.message.as_deref(), Some("the post-start checks failed"));
        assert_eq!(lab.next.len(), 2);
        for step in &lab.next {
            assert_eq!(step.form, next[step.key.as_str()]);
        }
    }

    #[test]
    fn a_refused_add_is_half_way_only_when_the_file_changed() {
        // A pause of the new instance refused after the swap: the hold and its ways out stay.
        let paused = json!({
            "hold": {"reason": "lab-instance-5", "kept": true},
            "next": {
                "pause_added": ["actingctl", "pause", "--state-root", "S", "--instance", "alpha-3", "--reason", "instance.added"],
                "release_hold": ["release-hold", "lab-instance-5"]
            },
            "steps": [checked(), step("swap", done(), json!({})), step("pause_added", refused("runtime_not_running"), json!({}))],
            "outcome": refused("runtime_not_running")
        });
        let result = judge(Some(1), Some(&paused), &sha(OLD), &sha(OLD));
        assert!(
            matches!(&result, AddResult::Halfway { hold: Some(reason), new_unpaused: true, .. } if reason == "lab-instance-5"),
            "the steps decide, whatever the files: {result:?}"
        );
        let said = result.said().expect("said");
        assert!(said.zh.contains("还被按住") && said.zh.contains("还没挂上暂停"), "{said}");

        // The restarted Runtime not alive: runtime_not_running, yet the swap is in.
        let alive = json!({
            "steps": [checked(), step("swap", done(), json!({})), step("pause_added", done(), json!({})), step("alive", refused("runtime_not_running"), json!({}))],
            "outcome": refused("runtime_not_running")
        });
        assert!(matches!(judge(Some(1), Some(&alive), &sha(OLD), &sha(CANDIDATE)), AddResult::Halfway { new_unpaused: false, .. }));

        // Stopped after its swap (the start failed): no swap step, so the file decides.
        let start_failed = json!({
            "hold": {"reason": "lab-instance-5", "kept": true},
            "next": {"release_hold": ["release-hold", "lab-instance-5"], "start": ["up"]},
            "added": {"alias": "alpha-3"},
            "steps": [checked()],
            "outcome": refused("runtime_start_failed")
        });
        assert!(matches!(
            judge(Some(1), Some(&start_failed), &sha(OLD), &sha(CANDIDATE)),
            AddResult::Halfway { hold: Some(_), .. }
        ));
        assert!(matches!(
            judge(Some(1), Some(&start_failed), &sha(OLD), &sha(OLD)),
            AddResult::NotAdded { hold: Some(_), .. }
        ));
        let unknown = judge(Some(1), Some(&start_failed), &sha(OLD), &sha(OTHER));
        assert!(matches!(&unknown, AddResult::Unknown { lab: Some(_), .. }), "{unknown:?}");
        let unknown = judge(Some(1), Some(&start_failed), &sha(OLD), &Err(Said::new("读不出", "unread")));
        assert!(matches!(unknown, AddResult::Unknown { .. }));
    }

    #[test]
    fn the_refusals_that_change_nothing_are_told_apart() {
        // Another hand changed the live file: neither as before nor the candidate, and still
        // nothing of the add's.
        let base = json!({"steps": [checked(), dry_run()], "outcome": refused("config_base_changed")});
        let result = judge(Some(1), Some(&base), &sha(OLD), &sha(OTHER));
        assert!(matches!(&result, AddResult::NotAdded { refusal: Some(code), hold: None, .. } if code == "config_base_changed"), "{result:?}");
        assert!(result.said().expect("said").zh.contains("被别处改过"));

        // The dry run refused otherwise: the command refuses before any step is answered.
        let mut outcome = refused("config_refused_by_target");
        outcome["causes"] = json!([{"code": "instance_change_refused", "category": "error", "relation": "caused_by",
            "values": {"instance_change_problem": "candidate_invalid"}}]);
        let dry = json!({"outcome": outcome});
        let result = judge(Some(1), Some(&dry), &sha(OLD), &sha(OLD));
        assert!(matches!(&result, AddResult::NotAdded { refusal: Some(code), .. } if code == "config_refused_by_target"));
        assert!(result.lab().expect("lab").outcome.contains("candidate_invalid"));

        for code in ["state_disk_low", "state_disk_unreadable", "instance_instruction_conflict", "runtime_not_running", "swap_not_reversed"] {
            let line = json!({"steps": [checked()], "outcome": refused(code)});
            let result = judge(Some(1), Some(&line), &sha(OLD), &sha(OTHER));
            assert!(matches!(&result, AddResult::NotAdded { refusal: Some(refusal), .. } if refusal == code), "{code}: {result:?}");
        }
        // A hold whose hand-back failed stays, said so.
        let kept = json!({"hold": {"reason": "lab-instance-5", "kept": true}, "steps": [checked()], "outcome": refused("instance_instruction_conflict")});
        let result = judge(Some(1), Some(&kept), &sha(OLD), &sha(OLD));
        assert!(result.said().expect("said").zh.contains("还被按住"));
        // A hold handed back (kept false) is no hold.
        let back = json!({"hold": {"reason": "lab-instance-5", "kept": false}, "steps": [checked()], "outcome": refused("instance_instruction_conflict")});
        assert!(matches!(judge(Some(1), Some(&back), &sha(OLD), &sha(OLD)), AddResult::NotAdded { hold: None, .. }));
        // Refused before the candidate: nothing written.
        let invalid = json!({"outcome": refused("instance_invalid")});
        assert!(matches!(judge(Some(1), Some(&invalid), &sha(OLD), &sha(OTHER)), AddResult::NotAdded { .. }));
        // A refusal the console does not list, with a candidate: the files decide.
        let other = json!({"steps": [checked()], "outcome": refused("something_new")});
        assert!(matches!(judge(Some(1), Some(&other), &sha(OLD), &sha(OLD)), AddResult::NotAdded { .. }));
        assert!(matches!(judge(Some(1), Some(&other), &sha(OLD), &sha(OTHER)), AddResult::Unknown { .. }));
    }

    #[test]
    fn an_interrupted_add_is_found_again_by_op_status_and_a_mismatch_is_not_known() {
        let interrupted = json!({
            "steps": [checked(), dry_run()],
            "outcome": envelope("install_operation_interrupted", "fatal", json!({"operation": "install_config_replace", "install_operation_id": "op-9"}))
        });
        let result = judge(Some(2), Some(&interrupted), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&result, AddResult::Interrupted { operation_id: Some(id), .. } if id == "op-9"), "{result:?}");
        assert!(result.said().expect("said").zh.contains("op status op-9"));

        assert!(matches!(judge(Some(0), None, &sha(OLD), &sha(OLD)), AddResult::Unknown { lab: None, .. }));
        let hot = json!({"runtime_running": true, "steps": [checked(), dry_run()], "outcome": top_done("op-7")});
        // Exit 1 beside a success, exit 0 beside a refusal, no exit code: not known.
        assert!(matches!(judge(Some(1), Some(&hot), &sha(OLD), &sha(CANDIDATE)), AddResult::Unknown { .. }));
        let base = json!({"outcome": refused("config_base_changed")});
        assert!(matches!(judge(Some(0), Some(&base), &sha(OLD), &sha(OLD)), AddResult::Unknown { .. }));
        assert!(matches!(judge(None, Some(&base), &sha(OLD), &sha(OLD)), AddResult::Unknown { .. }));
        assert!(matches!(judge(Some(1), Some(&json!({"steps": []})), &sha(OLD), &sha(OLD)), AddResult::Unknown { .. }));
    }

    fn hot_journal(evidence: Value, result: Value) -> Value {
        json!({
            "kind": "config_replace",
            "inputs": {"instance_add": {"alias": "alpha-3", "start_paused": true}},
            "steps": [
                {"kind": "stage_file", "state": "done"},
                {"kind": "swap_file", "state": "done"},
                {"kind": "apply_change", "state": "done", "evidence": evidence}
            ],
            "result": result,
            "undo": null
        })
    }

    #[test]
    fn a_hot_add_is_left_when_its_file_stays_without_ending_done() {
        let failed = hot_journal(json!({"sent": true, "verified": {"failed": ["pauses"]}}), refused("post_check_failed"));
        assert_eq!(hot_add_left(&failed), Ok(true));
        let not_reversed = hot_journal(json!({"put_back": false}), refused("config_refused_by_target"));
        assert_eq!(hot_add_left(&not_reversed), Ok(true));
        // Put back: nothing left. Done, or undone: nothing left either.
        assert_eq!(hot_add_left(&hot_journal(json!({"put_back": true}), refused("config_refused_by_target"))), Ok(false));
        assert_eq!(hot_add_left(&hot_journal(json!({"sent": true}), done())), Ok(false));
        let mut undone = failed.clone();
        undone["undo"] = json!({"finished_at_unix_ms": 5});
        assert_eq!(hot_add_left(&undone), Ok(false));
        // The restart path's journal has no apply_change step.
        let restart = json!({"steps": [{"kind": "pause", "state": "done"}, {"kind": "swap_file", "state": "done"}], "result": refused("runtime_start_failed"), "undo": null});
        assert_eq!(hot_add_left(&restart), Ok(false));
        assert!(hot_add_left(&json!({"result": done()})).is_err());

        let left = LeftAdd::HotLeft {
            operation_id: "op-7".to_owned(),
            result: child::outcome_text(&failed["result"]),
            journal: failed,
        };
        let said = left.said();
        assert!(said.zh.contains("op-7") && said.zh.contains("post_check_failed"), "{said}");
        assert!(matches!(left.gate(), Gate::Unmet(_)));
    }
}
