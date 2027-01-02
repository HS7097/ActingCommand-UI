// SPDX-License-Identifier: GPL-3.0-only
//! The console's panel "add an instance" (Workflow #492): its read-only part (slice C1), one
//! function, [`read_panel`], that reads everything the panel shows, and the console draws it
//! (slice C2, whose "Read Again" reads it once more); the add itself (slice D1), [`run_add`], the
//! root's Lab's `instance add` run as `Lab-救急`; what is left to do after one (slice E2),
//! [`run_release`] and [`run_finish`]; and the undo of an add this console made (slice E4),
//! [`run_remove`]. These four are all that changes the installation here: [`read_panel`] writes no
//! file and starts or stops no program of the installation.
//!
//! **The add** ([`run_add`]; Runtime 396c62e6, v0.12.167, for every Runtime line of this
//! paragraph and of the add's items below but the hot-only ones): `instance add <alias> --game <g>
//! --server <s> --mumu-index <n> --touch-backend <b> --capture-backend <b> [--like <sibling>]
//! [--hot-only]` ([`add_words`]; `contracts/lab-operations.json:3869-3896`), run only once
//! `install_guard::clear_to_run` finds no installer operation under the root, and read to the
//! Lab's own end: it is never ended, as it cannot be detached (`crates/lab-rescue/src/rescue.rs:
//! 918-921`). The panel never asks for a restart ([`Way`], [`route_of`]): with the Runtime
//! answering, it sends only `--hot-only` (Runtime 70ec0553, PR #2520:
//! `contracts/lab-operations.json:4226-4228`; `contracts/install-cli.md:1378-1412`), once the
//! root's Lab lists it on the row (`help instance add`, [`HotOnly`]) and the root's Runtime
//! manifest declares `runtime-client` 21 or later; else no add while it runs. `--hot-only` takes
//! one ungrouped emulator live, pinned to the installed owner, and never the stopped or the restart
//! path: anything else is refused before a file moves (`crates/lab-rescue/src/install/
//! instance_hot.rs:167-206, 354-535`). With no Runtime, today's stopped path, the file alone, the
//! new entry starting paused, sent without `--hot-only`, which refuses a stopped Runtime: in the rare
//! case that the Runtime comes up between the press and the Lab's own look, the Lab takes that add
//! its running way, and where the Runtime cannot take it live, holds the other applications and
//! restarts the Runtime ([`Route::Restart`]). The hot-only answer is judged by [`judge_hot`]: added only when it is
//! done, its `apply` step passed and it says `hot_only: true`, `applied: true` and
//! `runtime_restarted: false` (`instance_hot.rs:708-724, 1143-1163`); each refusal in the
//! contract's terms ([`HotRefusal`]); an unanswered one interrupted, its operation id and the `op
//! resume` words shown, never sent again (`instance_hot.rs:700-705`). The stopped path's answer is
//! judged by [`judge`]: added when its `steps` hold a `swap` or an `apply` done whose evidence does
//! not say `put_back: true` (`rescue.rs:1958-2071`); the restart path, which only a Runtime started
//! between the read and the Lab's own look could lead that add to, is still read as the Lab wrote it
//! (`rescue.rs:1754-1756`); `post_check_failed` is added and not checked, said in the Lab's own
//! words; the refusals that change nothing are told apart; an interrupted add is found again by
//! `op status <id>`. `--like` names a sibling of the same game and server ([`like_sibling`];
//! `crates/lab-rescue/src/install/instance_add.rs:300-305, 641-686`), and the idle action is
//! judged by the game and the server chosen ([`Panel::idle_gate_for`]).
//!
//! **After an add** (Runtime bb1e9bdd, v0.12.176, for every Runtime line of this paragraph and of
//! its items below). A new configuration that does not start is put back by the Lab itself
//! (`config_rolled_back`: `crates/lab-rescue/src/install/deploy.rs:813-819, 2094-2102`), so two
//! things are left to a person. [`run_release`] releases the other applications: `release-hold
//! <reason>` (`contracts/lab-operations.json:3620-3634`), after `pause <alias> --reason
//! instance.added` (`crates/lab-rescue/src/rescue.rs:2718-2720`) only when the Runtime's `Status`
//! lists the new application and shows no pause of it ([`Release::pause_first`]). [`run_finish`]
//! finishes an operation stopped half-way: `op resume <id>` (`contracts/lab-operations.json:
//! 3571-3585`), only with the installer's writer lock free and a fresh `op status` naming that
//! operation as the unfinished one, the only one the Lab resumes (`crates/lab-rescue/src/install/
//! mod.rs:619-630`). Each runs as the add does, never ended, and is judged by rules of its own.
//!
//! **Undoing an add** (Runtime 70ec0553, PR #2520, for every Runtime line of this paragraph and of
//! its items below; `contracts/install-cli.md:1378-1412`, "Requiring a hot addition or removal"):
//! [`run_remove`] takes the application an add of this console wrote into the configuration
//! ([`AddResult::in_configuration`]) out again, `instance remove <alias> --hot-only`
//! (`contracts/lab-operations.json:4311-4317`), as the add runs, never ended, and only with a Lab
//! that lists `--hot-only` on the row ([`HotOnly::remove`]). It takes one ungrouped emulator out of
//! a running Runtime without a restart, pinned to the installed owner, and names no restart and no
//! `config replace` (`crates/lab-rescue/src/rescue.rs:2753-2764`; `crates/lab-rescue/src/install/
//! instance_hot.rs:354-535`); every refusal is told by its code in plain words with the code beside
//! them ([`judge_remove`], [`RemoveResult::said`]), and `op resume` of an apply with no answer is
//! shown, never taken: nothing here runs `undo`, a retry or any other step after it.
//!
//! What is read, each read only (Runtime 5afab469, v0.12.108, for every Runtime line below but the
//! add's, which are 396c62e6's):
//!
//! - **The root's own Lab**: `<root>\tools\actinglab.exe`, else `<root>\runtime\actinglab.exe`,
//!   where LAB-7 moves it. Three of its rows and no other: `help` (`help instance add`,
//!   `help emulators` and `help instance remove`, the rows its build embeds, each parameter by
//!   name, `hot_only` among them: Runtime 70ec0553 `contracts/lab-operations.json:4226,
//!   4315`), `emulators` (the live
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
//!   `/interfaces/speaks/runtime-client`): 21 or later lets a running Runtime be asked for an add
//!   without a restart ([`Way::HotOnly`]); below it `--hot-only` refuses `interface_edge`
//!   (Runtime 70ec0553 `crates/lab-rescue/src/install/instance_hot.rs:173-180`).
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

/// `help` reads only the table its build embeds and starts nothing. The read asks three of them
/// (`instance add`, `emulators`, `instance remove`), each bounded by `add_lab_help_seconds` of
/// `acui.toml` (`acui_model::tuning`), 120 s unless the file says otherwise.
fn help_timeout() -> Duration {
    acui_model::tuning::get().add_lab_help()
}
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
/// path takes none. `instance device` takes one of the same form (Runtime bb1e9bdd `rescue.rs:703-706,
/// 1818, 2219-2231`), so a hold whose journal is not found may be either's.
pub const ADD_HOLD_PREFIX: &str = "lab-instance-";
/// The `runtime-client` revision of `ApplyInstanceChange`: a Runtime whose root's Runtime manifest
/// declares it or later is asked to take an added instance without a restart; `--hot-only` refuses
/// one that declares less, `interface_edge` (Runtime 70ec0553 `crates/lab-rescue/src/install/
/// instance_change.rs:169-170`; `instance_hot.rs:173-180`).
pub const HOT_CLIENT_REVISION: u64 = 21;
/// The parameter of `instance add` and `instance remove` that forbids every path but the one
/// without a restart, as `help` names it (Runtime 70ec0553 `contracts/lab-operations.json:4226,
/// 4315`), and its switch on the Lab's line.
pub const HOT_ONLY: &str = "hot_only";
pub const HOT_ONLY_SWITCH: &str = "--hot-only";

/// What the console knows of the root's Runtime, from its own reads (the workbench's `Link`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeNow {
    /// No `Status` read has come back yet.
    Unknown,
    /// It answers: an add is sent only with `--hot-only`, taken without a restart or not at all
    /// ([`Way::HotOnly`]).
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
    /// Its owner epoch, as the wire spells it: with the pid, which owner this is ([`same_runtime`]).
    pub epoch: String,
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

/// The Runtime's state an add would meet now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddPath {
    /// The Runtime runs: an add is sent only with `--hot-only` ([`Way::HotOnly`]).
    Running,
    /// No Runtime: the file alone changes, the new entry starting paused.
    Stopped,
}

/// Which way the panel sends an add ([`route_of`]). There are two and no third: the panel never
/// asks for a restart. Only the file-only add, in the rare case that the Runtime comes up before
/// the Lab looks, can still be taken the restart's way ([`Route::Restart`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// The Runtime answers, the root's Lab lists `--hot-only` on `instance add` and the root's
    /// Runtime manifest declares `runtime-client` [`HOT_CLIENT_REVISION`] or later: `instance add
    /// … --hot-only`, the new entry, starting paused, taken by the running Runtime without a restart
    /// and without holding the others, or refused with nothing changed (Runtime 70ec0553
    /// `contracts/install-cli.md:1378-1390`).
    HotOnly,
    /// No Runtime: the file alone, the new entry starting paused (the stopped path of before),
    /// sent without `--hot-only`, which refuses a stopped Runtime.
    FileOnly,
}

/// Which way the Lab took an add, by its answer ([`AddResult::Added`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The running Runtime took the new entry without a restart.
    Hot,
    /// The others held and the Runtime restarted with the new entry. The panel never asks for it:
    /// only an add sent for the stopped path whose Runtime started before the Lab's own look can be
    /// answered so, as the Lab picks its path by that look alone (Runtime 70ec0553
    /// `crates/lab-rescue/src/rescue.rs:2641-2655`).
    Restart,
    /// No Runtime: the file alone, the new entry starting paused.
    Stopped,
}

/// The way the panel sends an add of an emulator: [`Way::HotOnly`] for an answering Runtime when
/// `hot_only` (the root's Lab lists `--hot-only` and its Runtime manifest declares the revision,
/// [`hot_only_ready`]), [`Way::FileOnly`] with none; `None` while the Runtime's state is not
/// settled, and for an answering Runtime without `hot_only`: no add then, and the Lab's
/// prerequisite says why.
pub fn route_of(runtime: &RuntimeNow, hot_only: bool) -> Option<Way> {
    match runtime {
        RuntimeNow::Online(_) if hot_only => Some(Way::HotOnly),
        RuntimeNow::Stopped => Some(Way::FileOnly),
        _ => None,
    }
}

/// Whether the Runtime `now` is the one a read found (`read`): stopped at both, or answering at
/// both as the same owner, by its pid and its owner epoch. An add and its undo are sent only so, as
/// `--hot-only` itself pins the installed owner before it writes (Runtime 70ec0553
/// `contracts/install-cli.md:1388-1390`; `crates/lab-rescue/src/install/instance_hot.rs:167-206`).
pub fn same_runtime(read: &RuntimeNow, now: &RuntimeNow) -> bool {
    match (read, now) {
        (RuntimeNow::Stopped, RuntimeNow::Stopped) => true,
        (RuntimeNow::Online(read), RuntimeNow::Online(now)) => {
            read.pid == now.pid && !read.epoch.is_empty() && read.epoch == now.epoch
        }
        _ => false,
    }
}

/// Whether the installation folder a press would act on (`now`) is the one the read was made of
/// (`read`), as Windows compares paths.
pub fn same_root(read: &Path, now: &Path) -> bool {
    same_path(&read.to_string_lossy(), &now.to_string_lossy())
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

/// Whether a running Runtime can be sent an add at all: the root's Lab lists `--hot-only` on
/// `instance add` ([`LabFound::hot_only`]) and the root's Runtime manifest declares the revision
/// (`hot`, [`hot_capable`]). Anything not known is no.
pub fn hot_only_ready(lab: &LabLook, hot: &Result<bool, Said>) -> bool {
    let listed = matches!(lab, LabLook::Found(LabFound { hot_only: Ok(HotOnly { add: true, .. }), .. }));
    listed && matches!(hot, Ok(true))
}

/// The prerequisites of the add, in the order the panel names the first one not met (#492 design
/// §3, items 1 to 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {
    /// The root's Lab is there and takes `instance add` and `emulators` as the console calls them;
    /// for the stopped path, it and the live build write and take `start_paused`; for a running
    /// Runtime, its `instance add` takes `--hot-only` and the Runtime's manifest declares
    /// `runtime-client` [`HOT_CLIENT_REVISION`] or later, since the panel never asks a running
    /// Runtime for a restart.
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
    /// The Runtime and the console run as one user with one elevation.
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
    /// Which of its rows take `--hot-only` ([`hot_only_of`]); why it is not known otherwise.
    pub hot_only: Result<HotOnly, Said>,
}

/// Which of the Lab's two rows the panel sends to a running Runtime list `hot_only` in their `help`
/// (Runtime 70ec0553 `contracts/lab-operations.json:4226, 4315`): a Lab before it lists neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotOnly {
    /// `help instance add` names it: an add may be sent to a running Runtime.
    pub add: bool,
    /// `help instance remove` names it (a Lab that lacks the row, not): an add may be undone.
    pub remove: bool,
}

/// [`HotOnly`] by the answers of `help instance add` (`add`) and `help instance remove` (`remove`),
/// each read as [`help_row`] reads it: a row the Lab lacks lists nothing; any other answer that does
/// not describe the row is not known.
pub fn hot_only_of(add: &Answer, remove: &Answer) -> Result<HotOnly, Said> {
    let lists = |answer: &Answer, row: &str| -> Result<bool, Said> {
        Ok(help_row(answer, row)?.is_some_and(|params| params.iter().any(|name| name == HOT_ONLY)))
    };
    Ok(HotOnly { add: lists(add, "instance add")?, remove: lists(remove, "instance remove")? })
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
    /// (`None`: no journal names the alias, or the journal's file is not in place, so the
    /// configuration does not have it). With no `add`, the hold may be a device change's
    /// ([`ADD_HOLD_PREFIX`]), or that of an add no longer among the last operations.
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
    /// The Runtime is stopped and the newest operation is an add that did not end done and left its
    /// file in place, or its hold on ([`stopped_add`] tells which by the journal).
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
            Self::HoldLeft { reason, add: None, .. } => Said::new(
                format!("其他应用还被按住（{reason}），最近几次操作里找不到是哪一次按住的（可能是添加应用，也可能是换设备）。先放开它们。"),
                format!("The other applications are still held ({reason}), and none of the latest operations is the one that held them (an add, or a change of an application's device). Release them first."),
            ),
            Self::HoldLeft { reason, .. } => Said::new(
                format!("上一次添加停在半路，其他应用还被按住（{reason}）。先把它处理完。"),
                format!("The last add stopped half-way and the other applications are still held ({reason}). Deal with it first."),
            ),
            Self::FailedStopped { operation_id, journal } => {
                // `read_left` names it only once the journal reads so; one that does not is said as
                // a file left in place.
                let left = stopped_add(journal).ok().flatten();
                let what = match left.as_ref().map(|left| left.file) {
                    Some(StoppedFile::PutBack) => Said::new(
                        format!("上一次添加没有加成（编号 {operation_id}）：新配置起不来，已经退回原来的配置，Runtime 没在运行。"),
                        format!("The last add did not succeed (operation {operation_id}): the new configuration did not start, the former one was put back, and the Runtime is not running."),
                    ),
                    Some(StoppedFile::NotInPlace) => Said::new(
                        format!("上一次添加没有加成（编号 {operation_id}）：新应用不在配置里，Runtime 已经停了。"),
                        format!("The last add did not succeed (operation {operation_id}): the new application is not in the configuration, and the Runtime was stopped."),
                    ),
                    Some(StoppedFile::InPlace) | None => Said::new(
                        format!("上一次添加没有做完（编号 {operation_id}）：新应用已经写进配置，Runtime 没在运行。"),
                        format!("The last add did not finish (operation {operation_id}): the new application is in the configuration and the Runtime is not running."),
                    ),
                };
                let next = match left.and_then(|left| left.hold) {
                    Some(reason) => Said::new(
                        format!("按 Lab 的记录，其他应用还被按住（{reason}）：先启动 Runtime，再放开它们。"),
                        format!("By the Lab's journal the other applications are still held ({reason}): start the Runtime, then release them."),
                    ),
                    None => Said::new("先把它处理完。", "Deal with it first."),
                };
                sentences(&[what, next])
            }
            Self::HotLeft { operation_id, result, .. } => Said::new(
                format!("上一次添加没有做完（编号 {operation_id}）：新应用的配置已经交给在跑的 Runtime，但没有核对通过，或者被拒后配置没能放回。Lab 记下的结果：{result}。先把它处理完。"),
                format!("The last add did not finish (operation {operation_id}): the running Runtime was given the new application's configuration, but the checks after did not pass, or after a refusal the configuration could not be put back. What the Lab recorded: {result}. Deal with it first."),
            ),
        }
    }
}

impl LeftAdd {
    /// What [`run_release`] is to release, for a hold left ([`LeftAdd::HoldLeft`]); `None` for every
    /// other one.
    pub fn release(&self) -> Option<Release> {
        match self {
            Self::HoldLeft { reason, add, .. } => Some(Release {
                reason: reason.clone(),
                new_alias: add.as_ref().and_then(|(_, journal)| new_alias(journal)).map(str::to_owned),
            }),
            Self::Running { .. }
            | Self::Unsure { .. }
            | Self::Interrupted { .. }
            | Self::HotLeft { .. }
            | Self::FailedStopped { .. } => None,
        }
    }
}

/// Everything the panel shows.
#[derive(Debug, Clone)]
pub struct Panel {
    pub root: PathBuf,
    /// The Runtime's state an add would meet now; `None` while it is not settled.
    pub path: Option<AddPath>,
    /// The way the panel would send it ([`route_of`]); `None` while the Runtime's state is not
    /// settled, or while it runs and cannot be sent an add without a restart.
    pub route: Option<Way>,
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
    // Whether a running Runtime takes an add without a restart: not known is no add while it runs,
    // which the Lab's prerequisite says with its reason.
    let hot = hot_capable(root);
    let lab = match look_for_lab(root) {
        Ok(Some(program)) => {
            let (lacking, hot_only) = lab_rows(&program, root);
            LabLook::Found(LabFound { lacking, starts_paused: starts_paused(&program, root), hot_only, program })
        }
        Ok(None) => LabLook::Missing(lab_places(root).to_vec()),
        Err(why) => LabLook::Unknown(why),
    };
    let route = route_of(&ask.runtime, hot_only_ready(&lab, &hot));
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
        (Item::Lab, lab_gate(&lab, path, &hot)),
        (Item::Layout, layout_gate(&install)),
        (Item::Config, config_gate(&config)),
        (Item::NoOperation, operation_gate(&install, &pending, &activity, &left)),
        (Item::OneAdd, one_add_gate(ask.adding_here, &other_console)),
        (Item::RuntimeSettled, runtime_gate(&ask.runtime)),
        (Item::IdleAction, idle_gate(&config, &ask.runtime, None)),
        (Item::EmulatorsSettled, emulators_gate(&emulators)),
        (Item::SameUser, same_user_gate(root, &ask.runtime, &processes, &elevated)),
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
    /// `--hot-only`: sent to a running Runtime ([`Way::HotOnly`]), never without; not for the
    /// stopped path, which `--hot-only` refuses (`runtime_not_running`).
    pub hot_only: bool,
}

/// Refuses a `value` that cannot be a word of the Lab's line, with its parameter `name`: one that is
/// empty, or begins with `-` and so would be read as an option.
fn check_word(name: &str, value: &str) -> Result<(), Said> {
    if value.is_empty() || value.starts_with('-') {
        return Err(Said::new(
            format!("{name} 的值「{value}」不能作为 Lab 命令里的一个词（空的，或以 - 开头）"),
            format!("the value \"{value}\" of {name} cannot be a word of the Lab's command line (empty, or beginning with -)"),
        ));
    }
    Ok(())
}

/// The Lab's words for `request` after `--json`: `instance add <alias> --game <g> --server <s>
/// --mumu-index <n> --touch-backend <b> --capture-backend <b> [--like <sibling>] [--hot-only]`,
/// each option its parameter's name with `_` written `-` (Runtime 396c62e6
/// `contracts/lab-operations.json:3871-3884`; `apps/actinglab/src/cli_module/words.rs:8-11`;
/// `--hot-only` a switch, Runtime 70ec0553 `contracts/lab-operations.json:4226`). A value that is
/// empty, or begins with `-` and so would be read as an option, is refused with its parameter
/// named: nothing runs.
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
        check_word(name, value)?;
    }
    let mut words = vec!["instance".to_owned(), "add".to_owned(), request.alias.clone()];
    for (name, value) in given {
        words.push(name.to_owned());
        words.push(value.to_owned());
    }
    if request.hot_only {
        words.push(HOT_ONLY_SWITCH.to_owned());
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

/// Prerequisite 1: the Lab found and taking the rows as the console calls them; with the Runtime
/// stopped, `start_paused` written and taken ([`LabFound::starts_paused`]); with it running,
/// [`hot_only_gate`].
fn lab_gate(lab: &LabLook, path: Option<AddPath>, hot: &Result<bool, Said>) -> Gate {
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
    match path {
        Some(AddPath::Running) => return hot_only_gate(found, hot),
        None => return Gate::Met,
        Some(AddPath::Stopped) => {}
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

/// Prerequisite 1 while the Runtime runs: the panel asks for no restart, so an add is sent only with
/// `--hot-only`, which the root's Lab must list on `instance add` (Runtime 70ec0553
/// `contracts/lab-operations.json:4226-4228`) and which a Runtime whose manifest declares
/// `runtime-client` below [`HOT_CLIENT_REVISION`] refuses, `interface_edge` (`crates/lab-rescue/
/// src/install/instance_hot.rs:173-180`). A read of either that failed is not known.
fn hot_only_gate(found: &LabFound, hot: &Result<bool, Said>) -> Gate {
    match &found.hot_only {
        Err(why) => {
            return Gate::Unknown(
                Said::new(
                    "读不出这个安装的 Lab 能不能只做不重启的添加，Runtime 在运行时先不让加",
                    "whether this installation's Lab can add only without a restart cannot be read, so nothing is added while the Runtime runs",
                )
                .with_said(why),
            )
        }
        Ok(HotOnly { add: false, .. }) => {
            return Gate::Unmet(Said::new(
                "这个安装的 Lab 的 instance add 没有 --hot-only，保证不了添加时 Runtime 不重启；监控台只给在跑的 Runtime 做不重启的添加，所以先不让加。",
                "This installation's Lab has no --hot-only on instance add, so it cannot promise an add without a restart; the console adds to a running Runtime only without one, so nothing is added for now.",
            ))
        }
        Ok(HotOnly { add: true, .. }) => {}
    }
    match hot {
        Ok(true) => Gate::Met,
        Ok(false) => Gate::Unmet(Said::new(
            format!("这个安装的 Runtime 不重启就收不下新应用（它的 runtime-client 低于 {HOT_CLIENT_REVISION}），而监控台只给在跑的 Runtime 做不重启的添加，所以先不让加。"),
            format!("This installation's Runtime takes a new application only with a restart (its runtime-client is below {HOT_CLIENT_REVISION}), and the console adds to a running Runtime only without a restart, so nothing is added for now."),
        )),
        Err(why) => Gate::Unknown(
            Said::new(
                "读不出这个安装的 Runtime 能不能不重启就收下新应用，Runtime 在运行时先不让加",
                "whether this installation's Runtime takes a new application without a restart cannot be read, so nothing is added while it runs",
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
            "另一个监控台窗口正在给这个安装添加应用，或者在给一次添加收尾。",
            "Another console window is adding an application to this installation, or finishing up after an add.",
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
        "Runtime 和监控台不是同一个 Windows 用户、同一种权限在运行。从这里添加要以监控台的身份去改这个安装、去认在跑的 Runtime，所以先不让加。",
        "The Runtime and the console do not run as the same Windows user with the same rights. Adding from here acts on this installation, and on its running Runtime, as the console's user, so it is not allowed for now.",
    )
}

/// Prerequisite 9. The Lab that adds runs as the console's user, and `--hot-only` must find the
/// running Runtime's own program under the root by its pid (Runtime 70ec0553
/// `crates/lab-rescue/src/install/instance_hot.rs:189-206`). The panel asks for no restart, so
/// whether the watchdog could start the Runtime from the root's path is not asked any more.
fn same_user_gate(
    root: &Path,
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
/// held is taken only with its result line whole (`acui_host::child`). The rows that change the
/// installation run on the same spec, never ended ([`run_unended`]). The Settings page's list of
/// external runners runs its read-only rows through it too (`crate::external_runners`).
pub(crate) fn run_lab(program: &Path, root: &Path, words: &[&str], timeout: Duration) -> Result<Answer, Said> {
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
pub(crate) fn help_row(answer: &Answer, row: &str) -> Result<Option<Vec<String>>, Said> {
    Ok(help_params(answer, row)?.map(|params| params.into_iter().map(|param| param.name).collect()))
}

/// One parameter of a row as `help` answers it: its name, and its type as the operation table
/// writes it (`enum:errors|run`, `run_ref`, …; Runtime a07f72e6
/// `apps/actinglab/src/cli_help.rs:723-734`), `None` when the answer gives none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HelpParam {
    pub name: String,
    pub kind: Option<String>,
}

/// [`help_row`] with each parameter's type: the problem report asks whether its row's `view` takes
/// a value (`crate::report_export::run_gate`), which the names alone do not say.
pub(crate) fn help_params(answer: &Answer, row: &str) -> Result<Option<Vec<HelpParam>>, Said> {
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
                .map(|param| {
                    Some(HelpParam {
                        name: param.get("name").and_then(Value::as_str)?.to_owned(),
                        kind: param.get("type").and_then(Value::as_str).map(str::to_owned),
                    })
                })
                .collect::<Option<Vec<HelpParam>>>()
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

/// The Lab's `help` of the three rows the panel runs, each read once: what it lacks of what the
/// console calls ([`LabFound::lacking`]), and which rows take `--hot-only` ([`hot_only_of`]).
fn lab_rows(program: &Path, root: &Path) -> (Result<Vec<String>, Said>, Result<HotOnly, Said>) {
    let add = run_lab(program, root, &["help", "instance", "add"], help_timeout());
    let emulators = run_lab(program, root, &["help", "emulators"], help_timeout());
    let remove = run_lab(program, root, &["help", "instance", "remove"], help_timeout());
    let lacking = match (&add, &emulators) {
        (Ok(add), Ok(emulators)) => lab_lacking(add, emulators),
        (Err(why), _) | (_, Err(why)) => Err(why.clone()),
    };
    let hot_only = match (&add, &remove) {
        (Ok(add), Ok(remove)) => hot_only_of(add, remove),
        (Err(why), _) | (_, Err(why)) => Err(why.clone()),
    };
    (lacking, hot_only)
}

fn lab_lacking(add: &Answer, emulators: &Answer) -> Result<Vec<String>, Said> {
    let mut lacking = Vec::new();
    match help_row(add, "instance add")? {
        None => lacking.push("instance add".to_owned()),
        Some(params) => {
            for wanted in ADD_PARAMS {
                if !params.iter().any(|have| have == wanted) {
                    lacking.push(format!("instance add {wanted}"));
                }
            }
        }
    }
    if help_row(emulators, "emulators")?.is_none() {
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
    /// `actingctl` nor `install`), `pause_added` and `resume_global` among them (Runtime bb1e9bdd
    /// `rescue.rs:676-678, 2718-2720`). `None` for any other form: the `resume` of a hold's
    /// instances, a list of rows (`rescue.rs:661-675`), and an older Lab's `actingctl` forms. No
    /// button runs one by its key: the console puts its own rows together ([`run_release`],
    /// [`run_finish`]).
    pub lab_words: Option<Vec<String>>,
    /// The console's plain words for it ([`next_said`]); `None` for a form that is no row of the
    /// Lab's, or a name the console does not know: the panel shows those as the Lab wrote them.
    pub said: Option<Said>,
}

/// The plain words of a `next` form by its name: the module's `release-hold`, the start (`start`
/// of a hold kept, `up` of an add done with no Runtime to check it), `alive`, `undo`, an add's
/// `selfcheck` and `instance_add` again (`crates/lab-rescue/src/install/instance_change.rs:
/// 1022-1040, 641`), `op resume` and `op status`; the new application's `pause_added`, the global
/// pause's `resume_global` (Runtime bb1e9bdd `rescue.rs:649-678, 1895-1904, 2718-2720`) and the
/// `config_replace` of a candidate the Lab staged (`crates/lab-rescue/src/install/
/// instance_remove.rs:185-205`); `None` for any other name, `actingctl_*` among them.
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
        "pause_added" => ("先给新应用挂上暂停", "pause the new application first"),
        "resume_global" => (
            "只解除全局暂停，按住的其他应用不会放开",
            "lift the global pause alone; the other applications stay held",
        ),
        "config_replace" => ("换上 Lab 备好的那份配置文件", "put the configuration file the Lab prepared in place"),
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

/// What an add's answer says of the new application's pause ([`paused_of`]): the panel says it is
/// paused until it is resumed only when the answer says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paused {
    /// `added.start_paused: true`: written to start paused, held with `instance.added` until a
    /// person resumes it (Runtime 70ec0553 `contracts/install-cli.md:1384-1385`: "An addition
    /// starts paused").
    StartPaused,
    /// No `start_paused: true`, but the restart path's `pause_added` step passed: paused once the
    /// restarted Runtime was up.
    AfterStart,
    /// `added.start_paused: false`, and no pause step that passed.
    NotPaused,
    /// The answer names no `added.start_paused`, and no pause step that passed.
    Unsaid,
}

impl Paused {
    /// Whether the answer says the new application is held until a person resumes it.
    pub fn held(self) -> bool {
        matches!(self, Self::StartPaused | Self::AfterStart)
    }
}

/// What the answer `line` of an add says of the new application's pause: its
/// `added.start_paused`, else whether the restart path's `pause_added` step passed.
pub fn paused_of(line: &Value) -> Paused {
    let pause_step = steps_of(line)
        .iter()
        .any(|(name, step)| *name == "pause_added" && passed(&step["outcome"]));
    match line.pointer("/added/start_paused").and_then(Value::as_bool) {
        Some(true) => Paused::StartPaused,
        _ if pause_step => Paused::AfterStart,
        Some(false) => Paused::NotPaused,
        None => Paused::Unsaid,
    }
}

/// The sentence of what the answer says of the new application's pause, after "added"; `stopped`:
/// the add wrote the file alone, the Runtime not running.
fn paused_said(paused: Paused, stopped: bool) -> Said {
    match (paused, stopped) {
        (Paused::StartPaused, false) => Said::new(
            "新应用先暂停着（instance.added），恢复后才开始调度。",
            "The new application is paused (instance.added) until it is resumed.",
        ),
        (Paused::StartPaused, true) => Said::new(
            "下次启动后新应用先暂停着（instance.added），恢复后才开始调度。",
            "Once the Runtime starts, the new application is paused (instance.added) until it is resumed.",
        ),
        (Paused::AfterStart, _) => Said::new(
            "Runtime 起来以后，Lab 给新应用挂上了暂停，恢复后才开始调度。",
            "Once the Runtime was up, the Lab paused the new application until it is resumed.",
        ),
        (Paused::NotPaused, _) => Said::new(
            "可 Lab 的回答写的是 start_paused: false：新应用启动时不挂暂停，可能马上就开始调度。",
            "Yet the Lab's answer says start_paused: false: the new application was written to start without a pause and may be scheduled at once.",
        ),
        (Paused::Unsaid, _) => Said::new(
            "Lab 的回答没有写新应用启动时挂不挂暂停（没有 added.start_paused）；「重读」看一下它有没有暂停。",
            "The Lab's answer does not say whether the new application starts with a pause (no added.start_paused); press \"Read Again\" to see whether it has one.",
        ),
    }
}

/// What an add came to, by its answer ([`judge`], [`judge_hot`]).
#[derive(Debug, Clone, PartialEq)]
pub enum AddResult {
    /// Added: the new entry is in the configuration, and the Runtime took it ([`Route::Hot`],
    /// [`Route::Restart`]) or reads it at its next start ([`Route::Stopped`]). `paused`: what the
    /// answer says of its pause, which the sentence follows ([`paused_of`]). `fell_back`: the hot
    /// path was tried and the Runtime could not take the change, so the Lab restarted it (a
    /// `dry_run` or `apply` step refused, which is the path chosen and no failure).
    Added { route: Route, fell_back: bool, paused: Paused, operation_id: Option<String>, lab: LabWords },
    /// `post_check_failed`: the new entry is in the configuration and the Runtime took it, but a
    /// check after did not pass (`failed_checks`; `instance_change.rs:560-635`). Said in the Lab's
    /// own words alone ([`AddResult::said`] is `None`), but for `new_unpaused`: `next` names
    /// `pause_added`, the new application not paused (Runtime bb1e9bdd `rescue.rs:1916-1935`, which
    /// answers no `failed_checks`). `hold`: the restart path's hold, when it stays.
    Unchecked {
        operation_id: Option<String>,
        failed_checks: Vec<String>,
        hold: Option<String>,
        new_unpaused: bool,
        lab: LabWords,
    },
    /// The configuration changed (a `swap` or `pause_added` step, an `apply` done, or the file now
    /// the candidate) and the add stopped before its end. `hold`: the reason of the hold that stays
    /// on the other applications; `new_unpaused`: `next` names `pause_added`, the new instance not
    /// paused.
    Halfway { operation_id: Option<String>, hold: Option<String>, new_unpaused: bool, lab: LabWords },
    /// Refused, the configuration as it was. `refusal`: its `install_refusal`, when the outcome
    /// carries one; `runtime_stopped`: the answer says no Runtime runs ([`runtime_stopped`]): closed
    /// before the file changed, or the former file put back and not started either; `hold`: the
    /// reason of a hold that stays (its hand-back failed, or the Runtime is stopped); `hot`: the
    /// refusal of an add sent with `--hot-only`, in the contract's terms ([`judge_hot`]).
    NotAdded {
        refusal: Option<String>,
        runtime_stopped: bool,
        hold: Option<String>,
        hot: Option<HotRefusal>,
        lab: LabWords,
    },
    /// `config_rolled_back`: the new configuration did not start, and the operation put the former
    /// file back by itself. Its answer keeps the refused swap among its `steps`, the instance that
    /// was not added under `added` and the new file's `config_sha256`, so none of them is read: only
    /// `rollback`'s `config_restored`, `runtime_running` and `released` (Runtime 55c400e2
    /// `crates/lab-rescue/src/install/deploy.rs`, `config_rollback_value`). When `released` is
    /// false, `next` names `release_hold`, shown as the Lab wrote it, and `hold` is its reason.
    RolledBack {
        operation_id: Option<String>,
        config_restored: Option<bool>,
        runtime_running: Option<bool>,
        released: Option<bool>,
        hold: Option<String>,
        lab: LabWords,
    },
    /// Interrupted (`install_operation_interrupted`): its journal stays, `op status <id>` reads it
    /// ([`status_words`]), `op resume` or `undo` ends it; the file may have changed. `resume`: the
    /// words of `op resume` as the Lab's `next` names them; `hot`: sent with `--hot-only`, whose
    /// unanswered request is never sent again, not even by `op resume` (Runtime 70ec0553
    /// `contracts/install-cli.md:1402-1412`).
    Interrupted { operation_id: Option<String>, resume: Option<String>, hot: bool, lab: LabWords },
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

    /// The reason of the hold the answer says stays on the other applications.
    pub fn hold(&self) -> Option<&str> {
        match self {
            Self::Unchecked { hold, .. }
            | Self::Halfway { hold, .. }
            | Self::NotAdded { hold, .. }
            | Self::RolledBack { hold, .. } => hold.as_deref(),
            Self::Added { .. } | Self::Interrupted { .. } | Self::Unknown { .. } => None,
        }
    }

    /// What [`run_release`] is to release after the add of `alias`; `None` when no hold stays.
    pub fn release(&self, alias: &str) -> Option<Release> {
        self.hold().map(|reason| Release {
            reason: reason.to_owned(),
            new_alias: Some(alias.to_owned()),
        })
    }

    /// The console's sentence for it; `None` for [`AddResult::Unchecked`], which the panel says in
    /// the Lab's own words ([`AddResult::lab`]), but when the new application is not paused, which
    /// those words name only as a next step.
    pub fn said(&self) -> Option<Said> {
        Some(match self {
            Self::Added { route: Route::Hot, paused, .. } => sentences(&[
                Said::new(
                    "加上了，不重启就生效：在跑的 Runtime 直接收下了新应用，其他应用照常运行。",
                    "Added, in effect without a restart: the running Runtime took the new application and the other applications ran on.",
                ),
                paused_said(*paused, false),
            ]),
            Self::Added { route: Route::Restart, fell_back, paused, .. } => {
                let mut parts = vec![Said::new(
                    "加上了：Runtime 重启过一次，其他应用已经放开。",
                    "Added: the Runtime restarted once and the other applications are released.",
                )];
                if *fell_back {
                    parts.push(Said::new(
                        "Runtime 收不了不重启的添加，所以按老办法重启了。",
                        "The Runtime could not take the add without a restart, so it was restarted.",
                    ));
                }
                parts.push(paused_said(*paused, false));
                sentences(&parts)
            }
            Self::Added { route: Route::Stopped, paused, .. } => sentences(&[
                Said::new(
                    "加上了：Runtime 没在运行，只改了配置文件。",
                    "Added: the Runtime is not running, so only the configuration file changed.",
                ),
                paused_said(*paused, true),
            ]),
            Self::Unchecked { new_unpaused: true, hold, .. } => {
                let mut parts = vec![Said::new(
                    "新应用加上了，但检查没有通过，它还没挂上暂停。",
                    "The new application was added, but the checks did not pass and it is not paused yet.",
                )];
                if let Some(reason) = hold {
                    parts.push(still_held(reason, false));
                }
                sentences(&parts)
            }
            Self::Unchecked { .. } => return None,
            Self::RolledBack { config_restored, runtime_running, released, hold, .. } => {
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
                    // The panel offers the release by the hold's reason (`AddResult::release`).
                    said = said.with_said(&match hold {
                        Some(_) => Said::new(
                            "其他应用还被按着：先「重读」，再按「放开其他应用」",
                            "the other applications are still held: press \"Read Again\", then \"Release the Other Applications\"",
                        ),
                        None => Said::new(
                            "其他应用还被按着，照下面 Lab 给的下一步放开",
                            "the other applications are still held: release them with the Lab's next step below",
                        ),
                    });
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
            Self::NotAdded { hot: Some(refusal), .. } => hot_refused_said(HotEdit::Add, refusal),
            Self::NotAdded { refusal, runtime_stopped, hold, .. } => {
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
                    Some("runtime_start_failed") => (
                        "没有加上：新配置起不来，已经退回原来的配置，但 Runtime 还是没有起来。",
                        "Not added: the new configuration did not start and the former one was put back, but the Runtime did not start on it either.",
                    ),
                    _ => ("没有加上，配置没有改。", "Not added, the configuration unchanged."),
                };
                let mut parts = vec![Said::new(zh, en)];
                if *runtime_stopped {
                    parts.push(Said::new("Runtime 现在没在运行。", "The Runtime is not running now."));
                }
                if let Some(reason) = hold {
                    parts.push(still_held(reason, *runtime_stopped));
                }
                sentences(&parts)
            }
            Self::Interrupted { operation_id, resume, hot: true, .. } => {
                // No "meanwhile the watchdog leaves the Runtime alone" here, unlike the stopped
                // path's: since Runtime 0.12.205 (7cc0893a `crates/watchdog/src/install_state.rs:
                // 161-251`; `contracts/runtime-watchdog.md:166-174`) a tick starts a Runtime beside
                // a `--hot-only` change whose swap is done and whose apply was sent with no answer
                // or a success, and stands aside for every other state, so the sentence would be
                // true of some of these stops and false of the likeliest one.
                let id = operation_id.as_deref().unwrap_or("?");
                sentences(&[
                    Said::new(
                        format!("添加停在半路（install_operation_interrupted，编号 {id}）：不知道在跑的 Runtime 收没收下新配置，配置文件可能已经换了。发出去的请求不会再发一次。"),
                        format!("The add stopped half-way (install_operation_interrupted, operation {id}): whether the running Runtime took the new configuration is not known, and the configuration file may have changed. What was sent is never sent again."),
                    ),
                    hot_resume_said(resume.as_deref()),
                    Said::new("做完之前不要再加。", "Add nothing until it is finished."),
                ])
            }
            Self::Interrupted { operation_id, resume, hot: false, .. } => {
                let id = operation_id.as_deref().unwrap_or("?");
                let mut parts = vec![Said::new(
                    format!("添加在半路中断了（编号 {id}），配置文件可能已经换了，看门狗在这期间不管 Runtime。先「重读」，再按「接着做完」；做完之前不要再加。"),
                    format!("The add was interrupted half-way (operation {id}); the configuration file may have changed, and meanwhile the watchdog leaves the Runtime alone. Press \"Read Again\", then \"Finish the Operation\"; add nothing until it is finished."),
                )];
                if let Some(words) = resume {
                    parts.push(Said::new(format!("Lab 给的下一步是 {words}。"), format!("The next step the Lab gives is {words}.")));
                }
                sentences(&parts)
            }
            Self::Unknown { why, .. } => Said::new(
                "不知道应用加上没有，弄清楚之前不要再加",
                "Whether the application was added is not known; add nothing until it is clear",
            )
            .with_said(why),
        })
    }
}

/// What the console says of `op resume` of an operation sent with `--hot-only` that stopped
/// half-way, its words `resume` as the Lab's `next` names them: it only checks, puts back the
/// operation's own file and returns its own pause, and never sends a pause or an apply again
/// (Runtime 70ec0553 `contracts/install-cli.md:1402-1412`); the console never takes it by itself.
fn hot_resume_said(resume: Option<&str>) -> Said {
    match resume {
        Some(words) => Said::new(
            format!("Lab 给的下一步是 {words}：它只核对，能放回的只有这次操作自己的文件和暂停，什么都不会再发；监控台不会自己去做，「重读」以后可以在这里按「接着做完」。"),
            format!("The next step the Lab gives is {words}: it only checks, puts back no more than the operation's own file and pause, and sends nothing again; the console does not take it by itself, and after \"Read Again\", \"Finish the Operation\" can be pressed here."),
        ),
        None => Said::new("Lab 没有给出接着做的命令。", "The Lab gives no command to finish it."),
    }
}

/// Whole sentences one after another, each language's after its own.
fn sentences(parts: &[Said]) -> Said {
    Said::new(
        parts.iter().map(|part| part.zh.as_str()).collect::<Vec<_>>().concat(),
        parts.iter().map(|part| part.en.as_str()).collect::<Vec<_>>().join(" "),
    )
}

/// The sentence for a hold that stays, and that the Runtime must run first when it does not.
fn still_held(reason: &str, runtime_stopped: bool) -> Said {
    if runtime_stopped {
        Said::new(
            format!("其他应用还被按住（{reason}）：先启动 Runtime，再放开它们。"),
            format!("The other applications are still held ({reason}): start the Runtime, then release them."),
        )
    } else {
        Said::new(
            format!("其他应用还被按住（{reason}）。"),
            format!("The other applications are still held ({reason})."),
        )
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

/// Whether a refused answer says no Runtime runs (Runtime bb1e9bdd): its `rollback` says none
/// answers (`runtime_running`, `crates/lab-rescue/src/install/deploy.rs:1140-1166, 1879-1888`), or
/// its `next` names the `start` of a hold kept with the Runtime closed (`deploy.rs:106-120`). A close
/// refused, `runtime_stop_failed`, names `start` too while its Runtime may still run
/// (`deploy.rs:650-661`): not counted.
fn runtime_stopped(line: &Value, refusal: Option<&str>) -> bool {
    match line.pointer("/rollback/runtime_running").and_then(Value::as_bool) {
        Some(running) => !running,
        None => line.pointer("/next/start").is_some() && refusal != Some("runtime_stop_failed"),
    }
}

/// The texts of the list `value`; none when it is no list.
fn texts(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// A Lab's answer as every judgment here first takes it: its result line, the Lab's words in it, and
/// whether it passed; else why it cannot be told, with the Lab's words when it answered a line: no
/// whole line, or an exit code that does not go with the outcome's category (exit 0 for success,
/// info or warning, else not: `crates/lab-ops/src/cli_line.rs:171-177`).
fn heard(code: Option<i32>, line: Option<&Value>) -> Result<(&Value, LabWords, bool), (Said, Option<LabWords>)> {
    let Some(line) = line else {
        return Err((Said::new("Lab 没有给出完整的一行回答", "the Lab answered no whole result line"), None));
    };
    let lab = lab_words(line);
    let ok = passed(&line["outcome"]);
    let failed = matches!(line["outcome"].get("category").and_then(Value::as_str), Some("error" | "fatal"));
    if (ok && code == Some(0)) || (failed && code.is_some_and(|code| code != 0)) {
        return Ok((line, lab, ok));
    }
    let exit = code.map_or_else(|| "(none)".to_owned(), |code| code.to_string());
    let why = Said::new("Lab 的退出码和它回答的结果对不上", "the Lab's exit code does not go with the outcome it answered")
        .with(format!("exit {exit}: {}", lab.outcome));
    Err((why, Some(lab)))
}

/// Judges the Lab's answer to `instance add`: its exit `code`, its result `line` (`None` when it
/// wrote no whole one), and the SHA-256 of the configuration file `before` the run and `after` it.
///
/// - No line, or an exit code that does not go with the outcome's category ([`heard`]): not known.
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
    judge_as(code, line, before, after, false)
}

/// Judges the Lab's answer to `instance add … --hot-only` as [`judge`] does, by the answers of
/// Runtime 70ec0553 (`crates/lab-rescue/src/install/instance_hot.rs:354-535, 700-724, 1143-1163`):
///
/// - Done: added without a restart only when its `apply` step passed and the answer says
///   `hot_only: true`, `applied: true` and `runtime_restarted: false`; a done that does not say all
///   of it is not known.
/// - Interrupted: an unanswered request, or checks that did not pass after it, kept by the Lab
///   under its operation id for `op resume`, which sends nothing again ([`hot_resume_said`]).
/// - Refused: nothing changed and nothing restarted, whatever the refusal (the operation's own file
///   is put back and checked before it ends refused, `instance_hot.rs:972-1038`; every other
///   refusal comes before a file moves), unless the file is now the candidate; the refusal is said
///   in the contract's terms ([`HotRefusal`]).
pub fn judge_hot(code: Option<i32>, line: Option<&Value>, before: &Result<String, Said>, after: &Result<String, Said>) -> AddResult {
    judge_as(code, line, before, after, true)
}

/// The words of `op resume` as the Lab's `next` names them (`next.resume`), joined.
fn resume_of(lab: &LabWords) -> Option<String> {
    lab.next
        .iter()
        .find(|step| step.key == "resume")
        .and_then(|step| step.lab_words.as_ref())
        .map(|words| words.join(" "))
}

/// What a done answer of `--hot-only` lacks of what says it was taken without a restart
/// ([`judge_hot`]); empty when nothing.
fn hot_done_lacks(line: &Value) -> Vec<&'static str> {
    let mut lacks = Vec::new();
    if line.get(HOT_ONLY).and_then(Value::as_bool) != Some(true) {
        lacks.push("hot_only: true");
    }
    if line.get("applied").and_then(Value::as_bool) != Some(true) {
        lacks.push("applied: true");
    }
    if line.get("runtime_restarted").and_then(Value::as_bool) != Some(false) {
        lacks.push("runtime_restarted: false");
    }
    lacks
}

fn judge_as(code: Option<i32>, line: Option<&Value>, before: &Result<String, Said>, after: &Result<String, Said>, hot: bool) -> AddResult {
    let (line, lab, ok) = match heard(code, line) {
        Ok(heard) => heard,
        Err((why, lab)) => return AddResult::Unknown { why, lab },
    };
    let outcome = &line["outcome"];
    let top = outcome.get("code").and_then(Value::as_str);
    let operation_id = outcome
        .pointer("/values/install_operation_id")
        .and_then(Value::as_str)
        .or_else(|| line.get("operation_id").and_then(Value::as_str))
        .map(str::to_owned);
    if top == Some(INTERRUPTED) {
        return AddResult::Interrupted { operation_id, resume: resume_of(&lab), hot, lab };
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
            hold: kept_hold(line),
            lab,
        };
    }
    let steps = steps_of(line);
    let changed = changed_by(&steps);
    if ok && hot {
        // Sent with `--hot-only`: its own answer must say it was taken without a restart.
        let lacks = hot_done_lacks(line);
        if top == Some(DONE) && changed == Some(Route::Hot) && lacks.is_empty() {
            return AddResult::Added { route: Route::Hot, fell_back: false, paused: paused_of(line), operation_id, lab };
        }
        let mut missing = lacks;
        if top != Some(DONE) {
            missing.push(DONE);
        }
        if changed != Some(Route::Hot) {
            missing.push("an apply step that passed");
        }
        return AddResult::Unknown {
            why: Said::new(
                "Lab 说做完了，但回答里看不出新应用是不重启就加上的",
                "the Lab says it is done, but its answer does not show the new application was taken without a restart",
            )
            .with(format!("lacking {}; {}", missing.join(", "), lab.outcome)),
            lab: Some(lab),
        };
    }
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
                paused: paused_of(line),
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
    let new_unpaused = lab.next.iter().any(|step| step.key == "pause_added");
    let runtime_stopped = runtime_stopped(line, refusal.as_deref());
    if top == Some(REFUSED) && refusal.as_deref() == Some("post_check_failed") {
        let failed_checks = texts(line.get("failed_checks"));
        return AddResult::Unchecked { operation_id, failed_checks, hold, new_unpaused, lab };
    }
    let halfway = |operation_id, hold, lab| AddResult::Halfway { operation_id, hold, new_unpaused, lab };
    if changed.is_some() {
        return halfway(operation_id, hold, lab);
    }
    let hot_refusal = hot.then(|| hot_refusal_of(outcome));
    let candidate = steps
        .iter()
        .find(|(name, _)| *name == "check_config")
        .and_then(|(_, step)| step.pointer("/result/sha256").and_then(Value::as_str));
    let Some(candidate) = candidate else {
        return AddResult::NotAdded { refusal, runtime_stopped, hold, hot: hot_refusal, lab };
    };
    if after.as_ref().is_ok_and(|after| after.eq_ignore_ascii_case(candidate)) {
        return halfway(operation_id, hold, lab);
    }
    let as_before = matches!((before, after), (Ok(before), Ok(after)) if before.eq_ignore_ascii_case(after));
    if as_before || hot || refusal.as_deref().is_some_and(|refusal| UNMOVED.contains(&refusal)) {
        return AddResult::NotAdded { refusal, runtime_stopped, hold, hot: hot_refusal, lab };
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

/// What a row that changes the installation came to, run to its own end ([`run_unended`]).
enum Came {
    /// It ended: its exit code and its whole result line; `None` when it wrote none.
    Answered { code: Option<i32>, line: Option<Value> },
    /// It gave no answer that can be read: why.
    Nothing(Said),
    /// It still ran at [`ADD_TIMEOUT`] and was left running.
    LeftRunning(Said),
}

/// The root's Lab `program` run with `words` as `Lab-救急` in the root, never ended
/// ([`ADD_TIMEOUT`]): its command line, and what it came to. `doing` with its command line goes to
/// `log` before it, its whole answer after it.
fn run_unended(program: &Path, root: &Path, words: &[String], doing: Said, log: &mut dyn FnMut(Said)) -> (String, Came) {
    let spec = lab_spec(program, root, words);
    let command = spec.text();
    log(doing.with(&command));
    let answer = match lab::answer_or_left(&spec, ADD_TIMEOUT, OnTimeout::Leave, OnHeld::Take) {
        Ok(answer) => answer,
        Err(failed) if failed.left_running => {
            log(Said::new("Lab 超过了监控台等的时间，还在运行，没有结束它", "the Lab outlasted the console's wait and still runs; it was not ended")
                .with_said(&failed.reason));
            return (command, Came::LeftRunning(failed.reason));
        }
        Err(failed) => {
            log(Said::new("Lab 没有回答", "the Lab gave no answer").with_said(&failed.reason));
            return (command, Came::Nothing(failed.reason));
        }
    };
    match answer.log_stdout() {
        Some(stdout) => log(Said::new("Lab 的回答", "the Lab's answer").with(format!("exit {:?}: {stdout}", answer.code))),
        None => log(Said::new("Lab 没有回答任何内容", "the Lab answered nothing").with(answer.reason())),
    }
    let line = if answer.held { whole_line(&answer.stdout) } else { answer.line.clone() };
    if answer.held && line.is_none() {
        return (command, Came::Nothing(not_whole(&answer)));
    }
    (command, Came::Answered { code: answer.code, line })
}

/// Adds the instance `request` asks for to `root` with the root's Lab `program`: once
/// `install_guard::clear_to_run` finds no installer operation under the root, `instance add`
/// ([`add_words`]) as `Lab-救急` in the root, never ended ([`ADD_TIMEOUT`]), once, its answer judged
/// ([`judge_hot`] for `--hot-only`, else [`judge`]) with the configuration file's SHA-256 before and
/// after it: one end for one send, and nothing sent again whatever it came to. Its command line and
/// its whole answer go to `log`. It runs the Lab and waits for it, for minutes: call it off the
/// window's thread, and only with the panel's prerequisites met for the choice
/// ([`Panel::blocker`], [`Panel::idle_gate_for`]), the Runtime and the root still those the read
/// found ([`same_runtime`], [`same_root`]) and the root's add mutex held ([`add_mutex_name`]).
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
    let doing = Said::new("用 Lab 添加应用", "adding an application with the Lab");
    let (command, came) = run_unended(program, root, &words, doing, log);
    let after = config_sha(root);
    let result = match came {
        Came::Answered { code, line } if request.hot_only => judge_hot(code, line.as_ref(), &before, &after),
        Came::Answered { code, line } => judge(code, line.as_ref(), &before, &after),
        Came::Nothing(why) => AddResult::Unknown { why, lab: None },
        Came::LeftRunning(why) => return AddRun::LeftRunning { command, why },
    };
    AddRun::Ran { command, result }
}

// ---------------------------------------------------------------------------------------------
// What is left to do after an add (slice E2; Runtime bb1e9bdd, v0.12.176, for every Runtime line of
// this section).

/// The answer's top code of a pause the Runtime took, whatever its links say
/// (`crates/lab-ops/src/core_ops.rs:1690-1723`).
const PAUSED: &str = "runtime_scheduling_paused";
/// In such an answer's links: a person's resume lifted the pause again before the answer
/// (`contracts/scheduling-pause.md:382`).
const PAUSE_LIFTED: &str = "scheduling_pause_lifted_by_resume";
/// The top code of a line the Lab could not use: `op resume` of an operation that is not the
/// unfinished one among them (`crates/lab-rescue/src/install/mod.rs:565-568, 623-630`).
const USAGE_INVALID: &str = "actingctl_usage_invalid";

/// What [`run_release`] is to release: the hold an add left on the other applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The hold's reason, `lab-instance-<ms>` ([`ADD_HOLD_PREFIX`]).
    pub reason: String,
    /// The application that add added, or was to add; `None` when no journal names it.
    pub new_alias: Option<String>,
}

/// What the Runtime's newest `Status` shows, as the console read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenStatus {
    /// Every application it lists, by its alias.
    pub listed: BTreeSet<String>,
    /// Every pause it shows.
    pub pauses: Vec<SeenPause>,
}

impl Release {
    /// The new application when it must be paused before the others are released, else it would be
    /// scheduled at once: `seen` lists it and shows no pause of it, whatever the reason (the Runtime
    /// refuses a second one, `scheduling_already_paused`: `contracts/scheduling-pause.md:853`). One
    /// not listed is not in the running configuration.
    pub fn pause_first(&self, seen: &SeenStatus) -> Option<&str> {
        let alias = self.new_alias.as_deref()?;
        let paused = seen.pauses.iter().any(|pause| pause.alias.as_deref() == Some(alias));
        (seen.listed.contains(alias) && !paused).then_some(alias)
    }
}

/// `pause <alias> --reason instance.added`, the pause the add itself sets
/// (`crates/lab-rescue/src/rescue.rs:2718-2720`).
pub fn pause_words(alias: &str) -> Result<Vec<String>, Said> {
    check_word("<alias>", alias)?;
    Ok(["pause", alias, "--reason", INSTANCE_ADDED_PAUSE_REASON].map(str::to_owned).to_vec())
}

/// `release-hold <reason>` (`contracts/lab-operations.json:3620-3624`).
pub fn release_words(reason: &str) -> Result<Vec<String>, Said> {
    check_word("<reason>", reason)?;
    Ok(["release-hold", reason].map(str::to_owned).to_vec())
}

/// `op resume <id>` (`contracts/lab-operations.json:3571-3575`).
pub fn finish_words(operation_id: &str) -> Result<Vec<String>, Said> {
    check_word("<op>", operation_id)?;
    Ok(["op", "resume", operation_id].map(str::to_owned).to_vec())
}

/// Why nothing runs under the root while `install_guard` finds it so.
fn not_clear(state: &InstallState) -> Said {
    match state {
        InstallState::Idle | InstallState::Working => Said::new(
            "安装器正在做事，Lab 没有跑。等它做完，「重读」后再试。",
            "The installer is at work, so the Lab did not run. Once it is done, press \"Read Again\" and try again.",
        ),
        InstallState::Unfinished { .. } => Said::new(
            "这个安装有一次操作没收尾，Lab 没有跑。先接着做完它。",
            "An operation of this installation is not finished, so the Lab did not run. Finish it first.",
        ),
        InstallState::Unreadable(why) => Said::new(
            "读不出安装器的写锁，Lab 没有跑",
            "The installer's writer lock cannot be tried, so the Lab did not run",
        )
        .with(why),
    }
}

/// Whether `outcome` or one of its links, at any depth, is one that `is` takes.
fn any_outcome(outcome: &Value, is: &dyn Fn(&Value) -> bool) -> bool {
    is(outcome)
        || outcome
            .get("causes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|link| any_outcome(link, is))
}

/// Judges the answer to the new application's pause: `Ok` when it is paused. The pause stands though
/// the application is not quiet yet (`scheduling_pause_standing`, exit 0:
/// `contracts/lab-operations.json:509`), but not one a resume lifted meanwhile ([`PAUSE_LIFTED`]);
/// else why, with the Lab's words when it answered a line.
fn judge_pause(code: Option<i32>, line: Option<&Value>) -> Result<(), (Said, Option<LabWords>)> {
    let (line, lab, ok) = heard(code, line)?;
    let outcome = &line["outcome"];
    let is = |wanted: &str| outcome.get("code").and_then(Value::as_str) == Some(wanted);
    let why = if !ok {
        Said::new("Runtime 没有收下这次暂停", "the Runtime did not take the pause")
    } else if !is(PAUSED) {
        Said::new("回答里看不出暂停挂上没有", "the answer does not show whether the pause was set")
    } else if any_outcome(outcome, &|link: &Value| link.get("code").and_then(Value::as_str) == Some(PAUSE_LIFTED)) {
        Said::new("暂停刚挂上就被解除了", "the pause was lifted again as soon as it was set")
    } else {
        return Ok(());
    };
    Err((why.with(&lab.outcome), Some(lab)))
}

/// What `release-hold` came to, by its answer ([`judge_release`]).
#[derive(Debug, Clone, PartialEq)]
pub enum ReleaseResult {
    /// Done: the hold is off. `resumed`: the applications it resumed; `held_again`: those the Runtime
    /// held again with `instance.added` instead, which stay paused until a person resumes them
    /// (`crates/lab-rescue/src/install/hold.rs:1166-1170`).
    Released { resumed: Vec<String>, held_again: Vec<String>, lab: LabWords },
    /// Refused. `refusal`: its `install_refusal`, when the outcome carries one; `resumed`: what was
    /// released all the same (each is asked, whatever became of the one before:
    /// `contracts/install-cli.md:674-679`); `unreleased`: every application that stays paused with
    /// the hold's reason, as the answer names them (its `unreleased`, and the `left` the Lab did not
    /// pause itself and so does not touch, `deploy.rs:1746-1763`); `global_left`: the hold's global
    /// pause stays on, which `unreleased` never names ([`global_left`]).
    StillHeld {
        refusal: Option<String>,
        resumed: Vec<String>,
        unreleased: Vec<String>,
        global_left: bool,
        lab: LabWords,
    },
    /// `install_operation_interrupted`: the release itself stopped half-way, to be finished by its id
    /// ([`run_finish`]).
    Interrupted { operation_id: Option<String>, lab: LabWords },
    /// Whether they were released cannot be told: why; the Lab's words when it answered a line.
    Unknown { why: Said, lab: Option<LabWords> },
}

/// Whether a release that asked the Runtime could not lift the hold's global pause: the answer's
/// `unreleased` names applications alone (`hold.rs:985-988`), and the global pause's own refusal, at
/// the top or a link of it, is the one without an `alias` (`hold.rs:904-957`;
/// `contracts/install-cli.md:3452-3454`).
fn global_left(outcome: &Value) -> bool {
    any_outcome(outcome, &|refused: &Value| {
        matches!(
            refused.pointer("/values/install_refusal").and_then(Value::as_str),
            Some("runtime_not_running" | "hold_release_refused")
        ) && refused.pointer("/values/alias").is_none()
    })
}

/// Judges the answer to `release-hold`.
///
/// - No line, or an exit code that does not go with it ([`heard`]): not known.
/// - `install_operation_interrupted`: interrupted.
/// - Done: released, by the answer's `release` (`deploy.rs:2043-2053`), unless it says the hold
///   stays, which is not known.
/// - Refused, or failed with a `hold`: still held, by the hold's `release` (`deploy.rs:149-172`;
///   `hold.rs:959-975`), absent when the Runtime was asked nothing.
/// - Any other failure: not known.
fn judge_release(code: Option<i32>, line: Option<&Value>) -> ReleaseResult {
    let (line, lab, ok) = match heard(code, line) {
        Ok(heard) => heard,
        Err((why, lab)) => return ReleaseResult::Unknown { why, lab },
    };
    let outcome = &line["outcome"];
    let top = outcome.get("code").and_then(Value::as_str);
    let value = |name: &str| outcome["values"].get(name).and_then(Value::as_str).map(str::to_owned);
    if top == Some(INTERRUPTED) {
        return ReleaseResult::Interrupted { operation_id: value("install_operation_id"), lab };
    }
    if ok && top == Some(DONE) && kept_hold(line).is_none() {
        let held_again = line
            .pointer("/release/held_again")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|row| row.get("alias")?.as_str().map(str::to_owned))
            .collect();
        return ReleaseResult::Released { resumed: texts(line.pointer("/release/resumed")), held_again, lab };
    }
    if !ok && (matches!(top, Some(REFUSED | USAGE_INVALID)) || line.get("hold").is_some()) {
        let asked = line.pointer("/hold/release");
        let mut unreleased = texts(line.pointer("/hold/release/unreleased"));
        unreleased.extend(texts(line.pointer("/hold/release/left")));
        return ReleaseResult::StillHeld {
            refusal: value("install_refusal"),
            resumed: texts(line.pointer("/hold/release/resumed")),
            unreleased,
            global_left: asked.is_some() && global_left(outcome),
            lab,
        };
    }
    ReleaseResult::Unknown {
        why: Said::new("从 Lab 的回答看不出放开了没有", "the Lab's answer does not show whether they were released")
            .with(&lab.outcome),
        lab: Some(lab),
    }
}

/// A sentence that names applications.
fn naming(zh: &str, en: &str, aliases: &[String]) -> Said {
    Said::new(format!("{zh}：{}。", aliases.join("、")), format!("{en}: {}.", aliases.join(", ")))
}

impl ReleaseResult {
    /// The Lab's own words of the answer; `None` when it answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::Released { lab, .. } | Self::StillHeld { lab, .. } | Self::Interrupted { lab, .. } => Some(lab),
            Self::Unknown { lab, .. } => lab.as_ref(),
        }
    }

    /// The console's sentences for it.
    pub fn said(&self) -> Said {
        match self {
            Self::Released { resumed, held_again, .. } => {
                let mut parts = vec![if resumed.is_empty() {
                    Said::new("其他应用已经放开。", "The other applications are released.")
                } else {
                    naming("其他应用已经放开", "The other applications are released", resumed)
                }];
                if !held_again.is_empty() {
                    parts.push(naming(
                        "新加的还先暂停着，恢复后才开始调度",
                        "Newly added and still paused until resumed",
                        held_again,
                    ));
                }
                sentences(&parts)
            }
            Self::StillHeld { refusal, resumed, unreleased, global_left, .. } => {
                let refusal = refusal.as_deref();
                let nothing = resumed.is_empty() && unreleased.is_empty();
                let mut parts = vec![match refusal {
                    Some("runtime_not_running") if nothing => Said::new(
                        "没有放开：Runtime 没有回答。等它在运行了再放开一次。",
                        "Not released: the Runtime did not answer. Release them again once it runs.",
                    ),
                    Some("operation_unfinished") => Said::new(
                        "没有放开：这个安装有一次操作没收尾。先接着做完它。",
                        "Not released: an operation of this installation is not finished. Finish it first.",
                    ),
                    Some("hold_not_owned") if unreleased.is_empty() => Said::new(
                        "没有放开：Lab 的记录里没有这一次按住，它不动别人挂的暂停。",
                        "Not released: no journal of the Lab's records this hold, and it leaves pauses it did not set alone.",
                    ),
                    Some("hold_not_owned") => Said::new(
                        "Lab 自己按住的都放开了，但还有同一个理由的暂停不是它挂的，它没有动。",
                        "What the Lab itself held is released, but pauses with the same reason that it did not set are left as they are.",
                    ),
                    _ if resumed.is_empty() => Said::new("没有放开。", "Not released."),
                    _ => Said::new("没有全部放开。", "Not all were released."),
                }];
                if !unreleased.is_empty() {
                    parts.push(naming("还按着", "Still held", unreleased));
                }
                if refusal == Some("instances_not_idle") {
                    parts.push(Said::new(
                        "有设备正忙，等空下来再放开一次。",
                        "A device is busy; release again once it is free.",
                    ));
                }
                if *global_left {
                    parts.push(Said::new("全局暂停也还挂着。", "The global pause is still on too."));
                }
                if !resumed.is_empty() {
                    parts.push(naming("已经放开", "Released", resumed));
                }
                sentences(&parts)
            }
            Self::Interrupted { operation_id, .. } => {
                let id = operation_id.as_deref().unwrap_or("?");
                Said::new(
                    format!("放开在半路中断了（编号 {id}）。先接着做完它。"),
                    format!("The release was interrupted half-way (operation {id}). Finish it first."),
                )
            }
            Self::Unknown { why, .. } => Said::new(
                "不知道其他应用放开了没有，先「重读」",
                "Whether the other applications were released is not known; press \"Read Again\" first",
            )
            .with_said(why),
        }
    }
}

/// What [`run_release`] came to.
#[derive(Debug, Clone, PartialEq)]
pub enum ReleaseRun {
    /// Nothing ran: an installer operation is under way or unfinished under the root, its writer
    /// lock cannot be tried, or the reason or the alias cannot be a word of the Lab's line.
    NotRun(Said),
    /// The new application's pause failed, so `release-hold` did not run and every hold stays: the
    /// pause's command line, why, and the Lab's words when it answered a line.
    NotPaused { command: String, why: Said, lab: Option<LabWords> },
    /// `release-hold` ran: its command line and what it came to; `paused`: the new application, when
    /// it was paused first.
    Ran { paused: Option<String>, command: String, result: ReleaseResult },
    /// The pause or the release still ran at [`ADD_TIMEOUT`] and was left running: which, by its
    /// command line. A pause left running is never followed by the release.
    LeftRunning { command: String, why: Said },
}

impl ReleaseRun {
    /// The Lab's own words; `None` when it did not run or answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::NotRun(_) | Self::LeftRunning { .. } => None,
            Self::NotPaused { lab, .. } => lab.as_ref(),
            Self::Ran { result, .. } => result.lab(),
        }
    }

    /// The console's sentences for it.
    pub fn said(&self) -> Said {
        match self {
            Self::NotRun(why) => Said::new("没有放开其他应用", "The other applications were not released").with_said(why),
            Self::NotPaused { why, .. } => Said::new(
                "新应用没能先挂上暂停，放开后它会马上开始调度，所以其他应用还按着",
                "The new application could not be paused first and would be scheduled at once, so the other applications stay held",
            )
            .with_said(why),
            Self::Ran { paused: Some(alias), result, .. } => sentences(&[
                Said::new(
                    format!("新应用「{alias}」先暂停着，恢复后才开始调度。"),
                    format!("The new application \"{alias}\" is paused until it is resumed."),
                ),
                result.said(),
            ]),
            Self::Ran { paused: None, result, .. } => result.said(),
            Self::LeftRunning { why, .. } => Said::new(
                "Lab 很久还没做完，没有停下它，它可能还在放开；「重读」能看到它还在不在做",
                "The Lab is not done after a long wait; it was not stopped and may still be releasing them; \"Read Again\" shows whether it still runs",
            )
            .with_said(why),
        }
    }
}

/// Releases the other applications that an add still holds at `root`, with the root's Lab `program`:
/// once `install_guard::clear_to_run` finds no installer operation under the root (`release-hold`
/// refuses beside an unfinished one, `deploy.rs:2710`, and the pause would then be for nothing), the
/// new application paused first when `seen` says so ([`Release::pause_first`], [`pause_words`]), and
/// only then `release-hold` ([`release_words`]); a pause that fails ends it there. Both as
/// `Lab-救急` in the root, never ended, their command lines and whole answers to `log`. It needs a
/// Runtime that answers. It runs the Lab and waits for it, for minutes (the pause drains the new
/// application's runs for up to 300 s, `contracts/lab-operations.json:497`): call it off the
/// window's thread, with the root's add mutex held ([`add_mutex_name`]) and `seen` just read.
pub fn run_release(root: &Path, program: &Path, release: &Release, seen: &SeenStatus, log: &mut dyn FnMut(Said)) -> ReleaseRun {
    let first = release.pause_first(seen);
    let words = release_words(&release.reason).and_then(|words| Ok((words, first.map(pause_words).transpose()?)));
    let ready = words.and_then(|words| match install_guard::clear_to_run(root, GUARD_LOOKS_APART) {
        InstallState::Idle => Ok(words),
        state => Err(not_clear(&state)),
    });
    let (words, pause) = match ready {
        Ok(ready) => ready,
        Err(why) => {
            log(Said::new("没有跑放开其他应用", "the release of the other applications was not run").with_said(&why));
            return ReleaseRun::NotRun(why);
        }
    };
    if let Some(pause) = pause {
        let doing = Said::new("先用 Lab 给新应用挂上暂停", "pausing the new application first with the Lab");
        let (command, came) = run_unended(program, root, &pause, doing, log);
        let failed = match came {
            Came::Answered { code, line } => judge_pause(code, line.as_ref()).err(),
            Came::Nothing(why) => Some((why, None)),
            Came::LeftRunning(why) => return ReleaseRun::LeftRunning { command, why },
        };
        if let Some((why, lab)) = failed {
            log(Said::new("新应用没有挂上暂停，没有放开其他应用", "the new application was not paused, so the others were not released")
                .with_said(&why));
            return ReleaseRun::NotPaused { command, why, lab };
        }
    }
    let doing = Said::new("用 Lab 放开其他应用", "releasing the other applications with the Lab");
    let (command, came) = run_unended(program, root, &words, doing, log);
    let result = match came {
        Came::Answered { code, line } => judge_release(code, line.as_ref()),
        Came::Nothing(why) => ReleaseResult::Unknown { why, lab: None },
        Came::LeftRunning(why) => return ReleaseRun::LeftRunning { command, why },
    };
    ReleaseRun::Ran { paused: first.map(str::to_owned), command, result }
}

/// Whether an operation that [`run_finish`] ran leaves its hold on the other applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldAfter {
    /// No: it took none, or the answer says it was handed back.
    NotHeld,
    /// Yes, by the answer: its reason, for [`run_release`].
    Left(String),
    /// The answer does not say (an operation that had ended before and was only wrapped up answers
    /// its end alone, `crates/lab-rescue/src/install/mod.rs:632-648`; so does one interrupted outside
    /// its return, `rescue.rs:434-458`): the reason its journal records, `None` when the journal did
    /// not read.
    Unsaid(Option<String>),
}

impl HoldAfter {
    /// The hold's reason, when it is on or may be.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::NotHeld => None,
            Self::Left(reason) => Some(reason),
            Self::Unsaid(reason) => reason.as_deref(),
        }
    }

    fn said(&self, runtime_stopped: bool) -> Said {
        match self {
            Self::NotHeld => Said::new("它没有按住别的应用。", "It holds no other application."),
            Self::Left(reason) => still_held(reason, runtime_stopped),
            Self::Unsaid(Some(reason)) => Said::new(
                format!("Lab 没说它按住的其他应用放开了没有（{reason}），「重读」看一下。"),
                format!("The Lab does not say whether the other applications it held are released ({reason}); press \"Read Again\" to see."),
            ),
            Self::Unsaid(None) => Said::new(
                "看不出它有没有按住别的应用，「重读」看一下。",
                "Whether it holds other applications cannot be told; press \"Read Again\" to see.",
            ),
        }
    }
}

/// The reason of the hold an operation's journal records (`inputs.hold`); `None` when it took none.
/// A journal without inputs, or with one of another shape, is not known.
fn held_by(journal: &Value) -> Result<Option<String>, Said> {
    let inputs = journal
        .get("inputs")
        .filter(|inputs| inputs.is_object())
        .ok_or_else(|| Said::new("操作记录缺少 inputs", "the operation's journal lacks inputs"))?;
    match inputs.get("hold") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(reason)) => Ok(Some(reason.clone())),
        Some(other) => Err(Said::new("操作记录里的 hold 看不懂", "the journal's hold has another shape").with(other)),
    }
}

/// What `op resume` came to, by its answer ([`judge_finish`]).
#[derive(Debug, Clone, PartialEq)]
pub enum FinishResult {
    /// Its steps are done. `unchecked`: with no Runtime to check the change (`next` names `up`:
    /// `crates/lab-rescue/src/install/instance_change.rs:1003-1032`). `added`: when the operation is
    /// an add, the application its journal names, now in the configuration ([`FinishResult::naming`]);
    /// the answer names none.
    Finished { unchecked: bool, added: Option<String>, hold: HoldAfter, lab: LabWords },
    /// `config_rolled_back`: every step of the return to the former configuration ran, an end as good
    /// as [`FinishResult::Finished`] though the Lab answers it as a refusal (`deploy.rs:2086-2102`).
    /// The two members as `rollback` says them; `None` when it was only wrapped up now.
    Returned { config_restored: Option<bool>, runtime_running: Option<bool>, hold: HoldAfter, lab: LabWords },
    /// It ended refused and is unfinished no more (`deploy.rs:1866-1905`): `refusal`, its
    /// `install_refusal`; `failed_checks`, the checks that did not pass; `runtime_stopped`, the
    /// answer says no Runtime runs.
    Ended {
        refusal: Option<String>,
        failed_checks: Vec<String>,
        runtime_stopped: bool,
        hold: HoldAfter,
        lab: LabWords,
    },
    /// Refused before any step: the operation is as it was, unfinished. One begun with no Runtime is
    /// resumed only with none (`crates/lab-rescue/src/install/update.rs:955-968`).
    NotResumed { refusal: Option<String>, lab: LabWords },
    /// Stopped half-way again (`install_operation_interrupted`): its cause, which the Lab's words
    /// name, has to go first.
    Interrupted { hold: HoldAfter, lab: LabWords },
    /// Whether it was finished cannot be told: why; the Lab's words when it answered a line.
    Unknown { why: Said, lab: Option<LabWords> },
}

/// Judges the answer to `op resume` of `operation_id`, whose journal recorded the hold `held` before
/// the run.
///
/// - No line, or an exit code that does not go with it ([`heard`]): not known.
/// - `install_operation_interrupted`: interrupted again.
/// - `config_rolled_back`, at the top or as the refusal: returned, whatever its exit code.
/// - Done: finished.
/// - Refused: ended when the refusal names this operation, which every end of one records
///   (`deploy.rs:1891-1897`; `mod.rs:632-648`); else refused before any step, as the stopped rule's
///   refusals are, which name none (`crates/lab-rescue/src/install/launch.rs:101-128`).
/// - Any other failure: not known.
///
/// The hold is the answer's `hold` when it has one, else by the journal ([`HoldAfter`]).
fn judge_finish(code: Option<i32>, line: Option<&Value>, operation_id: &str, held: &Result<Option<String>, Said>) -> FinishResult {
    let (line, lab, ok) = match heard(code, line) {
        Ok(heard) => heard,
        Err((why, lab)) => return FinishResult::Unknown { why, lab },
    };
    let outcome = &line["outcome"];
    let top = outcome.get("code").and_then(Value::as_str);
    let refusal = outcome.pointer("/values/install_refusal").and_then(Value::as_str);
    let hold = match (line.pointer("/hold/kept").and_then(Value::as_bool), kept_hold(line), held) {
        (Some(false), _, _) => HoldAfter::NotHeld,
        (_, Some(reason), _) => HoldAfter::Left(reason),
        (_, None, Ok(None)) => HoldAfter::NotHeld,
        (_, None, Ok(Some(reason))) => HoldAfter::Unsaid(Some(reason.clone())),
        (_, None, Err(_)) => HoldAfter::Unsaid(None),
    };
    if top == Some(INTERRUPTED) {
        return FinishResult::Interrupted { hold, lab };
    }
    if top == Some(ROLLED_BACK) || refusal == Some(ROLLED_BACK) {
        let flag = |member: &str| line.get("rollback").and_then(|rollback| rollback.get(member)).and_then(Value::as_bool);
        return FinishResult::Returned {
            config_restored: flag("config_restored"),
            runtime_running: flag("runtime_running"),
            hold,
            lab,
        };
    }
    if ok && top == Some(DONE) {
        return FinishResult::Finished { unchecked: line.pointer("/next/up").is_some(), added: None, hold, lab };
    }
    if !ok && matches!(top, Some(REFUSED | USAGE_INVALID)) {
        let refusal = refusal.map(str::to_owned);
        if outcome.pointer("/values/install_operation_id").and_then(Value::as_str) != Some(operation_id) {
            return FinishResult::NotResumed { refusal, lab };
        }
        return FinishResult::Ended {
            failed_checks: texts(line.get("failed_checks")),
            runtime_stopped: runtime_stopped(line, refusal.as_deref()),
            refusal,
            hold,
            lab,
        };
    }
    FinishResult::Unknown {
        why: Said::new("从 Lab 的回答看不出做完了没有", "the Lab's answer does not show whether it was finished").with(&lab.outcome),
        lab: Some(lab),
    }
}

impl FinishResult {
    /// The result, naming the application `added` by the operation's journal ([`new_alias`]) when it
    /// is an add and is finished; every other end says itself that the application is not in, or
    /// that it is not known.
    fn naming(mut self, alias: Option<&str>) -> Self {
        if let Self::Finished { added, .. } = &mut self {
            *added = alias.map(str::to_owned);
        }
        self
    }

    /// The Lab's own words of the answer; `None` when it answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::Finished { lab, .. }
            | Self::Returned { lab, .. }
            | Self::Ended { lab, .. }
            | Self::NotResumed { lab, .. }
            | Self::Interrupted { lab, .. } => Some(lab),
            Self::Unknown { lab, .. } => lab.as_ref(),
        }
    }

    /// Whether a hold is left; `None` when the operation was not resumed, or that is not known.
    pub fn hold(&self) -> Option<&HoldAfter> {
        match self {
            Self::Finished { hold, .. }
            | Self::Returned { hold, .. }
            | Self::Ended { hold, .. }
            | Self::Interrupted { hold, .. } => Some(hold),
            Self::NotResumed { .. } | Self::Unknown { .. } => None,
        }
    }

    /// The console's sentences for it.
    pub fn said(&self) -> Said {
        let stopped_said = || Said::new("Runtime 现在没在运行。", "The Runtime is not running now.");
        match self {
            Self::Finished { unchecked, added, hold, .. } => {
                let mut parts = vec![match added {
                    Some(alias) => Said::new(
                        format!("添加做完了：新应用「{alias}」已经写进配置。"),
                        format!("The add is finished: the new application \"{alias}\" is in the configuration."),
                    ),
                    None => Said::new("这次操作做完了。", "The operation is finished."),
                }];
                if *unchecked {
                    parts.push(Said::new(
                        "Runtime 没在运行，改动还没有核对过。",
                        "The Runtime is not running, so the change was not checked.",
                    ));
                }
                parts.push(hold.said(*unchecked));
                sentences(&parts)
            }
            Self::Returned { config_restored, runtime_running, hold, .. } => {
                let mut parts = vec![Said::new(
                    "这次操作收尾了：新配置起不来，已经退回原来的配置。",
                    "The operation is finished: the new configuration did not start, and the former one was put back.",
                )];
                if *config_restored == Some(false) {
                    parts.push(Said::new(
                        "可 Lab 说原来的配置没有放回去。",
                        "Yet the Lab says the former configuration is not back.",
                    ));
                }
                let stopped = *runtime_running == Some(false);
                if stopped {
                    parts.push(stopped_said());
                }
                parts.push(hold.said(stopped));
                sentences(&parts)
            }
            Self::Ended { refusal, runtime_stopped, hold, .. } => {
                let mut parts = vec![match refusal.as_deref() {
                    Some("post_check_failed") => Said::new(
                        "这次操作收尾了，但检查没有通过，新配置留着。",
                        "The operation has ended, but its checks did not pass; the new configuration stays.",
                    ),
                    _ => Said::new("这次操作收尾了，但没有做成。", "The operation has ended, but it did not succeed."),
                }];
                if *runtime_stopped {
                    parts.push(stopped_said());
                }
                parts.push(hold.said(*runtime_stopped));
                sentences(&parts)
            }
            Self::NotResumed { refusal, .. } => match refusal.as_deref() {
                Some("runtime_running" | "owner_lock_held") => Said::new(
                    "没有接着做：这次操作是 Runtime 停着时开始的，要等 Runtime 停下才能接着做。",
                    "Not resumed: the operation began with the Runtime stopped, and can go on only once it is stopped again.",
                ),
                _ => Said::new(
                    "没有接着做：Lab 拒绝了，什么都没有动，操作还没收尾。",
                    "Not resumed: the Lab refused it and changed nothing; the operation is still unfinished.",
                ),
            },
            Self::Interrupted { hold, .. } => sentences(&[
                Said::new(
                    "又停在半路了。先除掉 Lab 说的起因，再接着做一次；在那之前不要再加应用。",
                    "It stopped half-way again. Clear the cause the Lab names, then finish it again; add no application before that.",
                ),
                hold.said(false),
            ]),
            Self::Unknown { why, .. } => Said::new(
                "不知道这次操作做完了没有，先「重读」",
                "Whether the operation was finished is not known; press \"Read Again\" first",
            )
            .with_said(why),
        }
    }
}

/// What [`run_finish`] came to.
#[derive(Debug, Clone, PartialEq)]
pub enum FinishRun {
    /// Not run: the installer's writer lock is held or cannot be tried, a fresh `op status` does not
    /// name the operation as the unfinished one or did not read, or the id cannot be a word of the
    /// Lab's line.
    NotRun(Said),
    /// `op resume` ran: its command line and what it came to.
    Ran { command: String, result: FinishResult },
    /// It still ran at [`ADD_TIMEOUT`] and was left running.
    LeftRunning { command: String, why: Said },
}

impl FinishRun {
    /// The Lab's own words; `None` when it did not run or answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::NotRun(_) | Self::LeftRunning { .. } => None,
            Self::Ran { result, .. } => result.lab(),
        }
    }

    /// The console's sentences for it.
    pub fn said(&self) -> Said {
        match self {
            Self::NotRun(why) => Said::new("没有接着做", "The operation was not resumed").with_said(why),
            Self::Ran { result, .. } => result.said(),
            Self::LeftRunning { why, .. } => Said::new(
                "Lab 很久还没做完，没有停下它，它可能还在做；「重读」能看到它还在不在做",
                "The Lab is not done after a long wait; it was not stopped and may still be working; \"Read Again\" shows whether it still runs",
            )
            .with_said(why),
        }
    }
}

/// Whether the installer's writer lock is free by `state`; why the Lab may not run otherwise.
fn lock_free(state: &InstallState) -> Result<(), Said> {
    match state {
        InstallState::Idle | InstallState::Unfinished { .. } => Ok(()),
        InstallState::Working | InstallState::Unreadable(_) => Err(not_clear(state)),
    }
}

/// Whether `status` names `operation_id` as the unfinished operation; what it names otherwise.
fn names_unfinished(status: &InstallStatus, operation_id: &str) -> Result<(), Said> {
    match &status.unfinished {
        Some(operation) if operation.operation_id == operation_id => Ok(()),
        Some(other) => Err(Said::new(
            format!("现在没收尾的是另一次操作（编号 {}），不是 {operation_id}。「重读」看一下。", other.operation_id),
            format!("The unfinished operation now is another one ({}), not {operation_id}. Press \"Read Again\" to see.", other.operation_id),
        )),
        None => Err(Said::new(
            format!("这次操作（编号 {operation_id}）已经不是没收尾的了。「重读」看一下。"),
            format!("The operation {operation_id} is not unfinished any more. Press \"Read Again\" to see."),
        )),
    }
}

/// Whether `op resume` of `operation_id` may run at `root`: the writer lock free at two looks, a fresh
/// `op status` naming that operation as the unfinished one, and the lock still free after it. Answers
/// the operation's journal, read before that `op status`.
fn clear_to_finish(root: &Path, program: &Path, operation_id: &str) -> Result<Result<Value, Said>, Said> {
    lock_free(&install_guard::lock_at_rest(root, GUARD_LOOKS_APART))?;
    let journal = op_journal(program, root, operation_id);
    names_unfinished(&read_status(program, root)?, operation_id)?;
    lock_free(&install_guard::install_state(root))?;
    Ok(journal)
}

/// Finishes the operation `operation_id` that stopped half-way at `root` ([`LeftAdd::Interrupted`],
/// [`AddResult::Interrupted`]) with the root's Lab `program`: `op resume <id>` ([`finish_words`]),
/// only when [`clear_to_finish`] allows it, as `Lab-救急` in the root, never ended, its command line
/// and whole answer to `log`. `install_guard::clear_to_run` is not asked: it stops at the very marker
/// this ends. It may take all of the add's restart path: call it off the window's thread, with the
/// root's add mutex held ([`add_mutex_name`]), and read the panel again after it: the steps of the
/// journal are all it runs, so a hold it leaves is still to be released ([`FinishResult::hold`]).
pub fn run_finish(root: &Path, program: &Path, operation_id: &str, log: &mut dyn FnMut(Said)) -> FinishRun {
    let ready = finish_words(operation_id).and_then(|words| Ok((words, clear_to_finish(root, program, operation_id)?)));
    let (words, journal) = match ready {
        Ok(ready) => ready,
        Err(why) => {
            log(Said::new("没有跑接着做完", "the operation was not resumed").with_said(&why));
            return FinishRun::NotRun(why);
        }
    };
    let held = journal.as_ref().map_err(Said::clone).and_then(held_by);
    let alias = journal.as_ref().ok().and_then(new_alias);
    if let Err(why) = &held {
        log(Said::new("读不出这次操作按住了谁", "what the operation holds cannot be read").with_said(why));
    }
    let doing = Said::new("用 Lab 接着做完停在半路的操作", "finishing the operation stopped half-way with the Lab");
    let (command, came) = run_unended(program, root, &words, doing, log);
    let result = match came {
        Came::Answered { code, line } => judge_finish(code, line.as_ref(), operation_id, &held).naming(alias),
        Came::Nothing(why) => FinishResult::Unknown { why, lab: None },
        Came::LeftRunning(why) => return FinishRun::LeftRunning { command, why },
    };
    FinishRun::Ran { command, result }
}

// ---------------------------------------------------------------------------------------------
// The refusals of `--hot-only` (Runtime 70ec0553 for every Runtime line of this section:
// `contracts/install-cli.md:1378-1412`, "Requiring a hot addition or removal", whose answers the
// Lab's own gates `crates/lab-rescue/src/install/gate_513_b1_2.rs` and `gate_513_b1_3b.rs` hold).

/// The problems of the Runtime's refusal of a change that only a restart answers
/// (`crates/lab-rescue/src/install/instance_change.rs:173-182`): `--hot-only` takes no restart, so
/// it refuses them, `config_refused_by_target` (`instance_hot.rs:472-488`).
pub const RESTART_PROBLEMS: [&str; 3] = ["not_single_instance", "subsystems_changed", "unsupported_change"];
/// The value of the Runtime's refusal of a change that says why (`instance_change.rs:186-187`).
const CHANGE_PROBLEM: &str = "instance_change_problem";
/// The client's code of a Runtime that does not know the request, refused as those problems are.
const REQUEST_UNKNOWN: &str = "runtime_operation_unsupported";
/// The reason the removal pauses the application with until the apply takes it away, when it has no
/// lasting pause of its own to use (`contracts/install-cli.md:1385-1386`).
pub const REMOVING_PAUSE_REASON: &str = "instance.removing";

/// Which of the two rows a refusal of `--hot-only` answered: the words differ by what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotEdit {
    Add,
    Remove,
}

/// A refusal of an add or a removal sent with `--hot-only`, by its answer ([`hot_refusal_of`]).
/// None of them restarts the Runtime or names a way that does: the Lab names no `config replace`,
/// no restart and no `next` at all (`instance_hot.rs:472-488`; its gate asserts no `next`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotRefusal {
    /// Its `install_refusal`, else the top code.
    pub code: String,
    /// The Runtime's `instance_change_problem`, in the outcome or a link of it
    /// (`contracts/runtime-interface.md:1685-1695`).
    pub problem: Option<String>,
    /// A link says the Runtime does not know the request ([`REQUEST_UNKNOWN`]).
    pub unknown_request: bool,
    /// The other applications the change would reach (`aliases`), as the Runtime names them.
    pub aliases: Vec<String>,
}

/// The texts of the first list `name` of `outcome` or of a link of it, at any depth.
fn any_list(outcome: &Value, name: &str) -> Vec<String> {
    let own = texts(outcome["values"].get(name));
    if !own.is_empty() {
        return own;
    }
    outcome
        .get("causes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|link| any_list(link, name))
        .find(|list| !list.is_empty())
        .unwrap_or_default()
}

/// The [`HotRefusal`] of a refused answer's `outcome`.
fn hot_refusal_of(outcome: &Value) -> HotRefusal {
    let code = outcome
        .pointer("/values/install_refusal")
        .or_else(|| outcome.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_owned();
    HotRefusal {
        code,
        problem: any_value(outcome, CHANGE_PROBLEM).map(str::to_owned),
        unknown_request: any_outcome(outcome, &|link: &Value| link.get("code").and_then(Value::as_str) == Some(REQUEST_UNKNOWN)),
        aliases: any_list(outcome, "aliases"),
    }
}

/// Why `--hot-only` was refused, in the contract's terms, the code beside the words: one ungrouped
/// emulator alone is eligible, pinned to the installed owner and its selection, and a Runtime that
/// would have to restart, a rejected dry run and a change of another application refuse it
/// (`contracts/install-cli.md:1378-1390`; `contracts/lab-operations.json:4226, 4315`; the problems
/// `contracts/runtime-interface.md:1220-1228, 1659-1664, 1685-1695`). `restart`: only a restart
/// would take it.
fn hot_reason(edit: HotEdit, refusal: &HotRefusal) -> (Said, bool) {
    let problem = refusal.problem.as_deref();
    let said = |zh: &str, en: &str| Said::new(zh, en);
    match refusal.code.as_str() {
        "interface_edge" => (
            said(
                "这个安装的 Runtime 不支持不重启就加减应用，Lab 没有去问它（interface_edge）",
                "this installation's Runtime cannot add or remove an application without a restart, so the Lab did not ask it (interface_edge)",
            ),
            true,
        ),
        "runtime_not_running" => (
            said(
                "没有这个安装的 Runtime 以装好的那个身份回答（runtime_not_running）",
                "no Runtime answered as this installation's installed owner (runtime_not_running)",
            ),
            false,
        ),
        "config_base_changed" => (
            said(
                "这期间配置文件、Runtime 在用的配置或 Runtime 本身变了，或者别的应用有了变化（config_base_changed）",
                "the configuration file, the one the Runtime uses or the Runtime itself changed meanwhile, or another application did (config_base_changed)",
            ),
            false,
        ),
        "processes_unreadable" => (
            said(
                "读不出这个安装下在跑的程序，认不准在跑的 Runtime（processes_unreadable）",
                "the programs running under this installation cannot be read, so the running Runtime cannot be told for sure (processes_unreadable)",
            ),
            false,
        ),
        "instance_invalid" if edit == HotEdit::Remove => (
            said(
                "只有一台不在设备组里的模拟器应用能这样拿掉，它不能挂着外部程序，身上也不能有带期限或还没停稳的暂停（instance_invalid）",
                "only one emulator application in no device group can be taken out so, with no external runner attached and no pause on it that has a deadline or has not gone quiet (instance_invalid)",
            ),
            false,
        ),
        "instance_invalid" => (
            said(
                "只有一台不在设备组里的模拟器应用能这样加，这个新应用的名字、游戏、服或模拟器 Lab 不收（instance_invalid）",
                "only one emulator application in no device group can be added so, and the Lab does not take this one's name, game, server or emulator (instance_invalid)",
            ),
            false,
        ),
        "hold_not_owned" => (
            said(
                "它身上的暂停在这期间变了，不是这次操作自己的（hold_not_owned）",
                "the pause on it changed meanwhile and is not this operation's own (hold_not_owned)",
            ),
            false,
        ),
        "runtime_stop_failed" => (
            said("Runtime 没有让它停下来（runtime_stop_failed）", "the Runtime did not let it go quiet (runtime_stop_failed)"),
            false,
        ),
        "guard_failed" => (
            said("Lab 认准在跑的 Runtime 这一关没有过（guard_failed）", "the Lab's guard on the running Runtime did not pass (guard_failed)"),
            false,
        ),
        "operation_unfinished" => (
            said("这个安装有一次操作没收尾（operation_unfinished）", "an operation of this installation is not finished (operation_unfinished)"),
            false,
        ),
        "writer_lock_failed" => (
            said("没拿到安装器的写锁（writer_lock_failed）", "the installer's writer lock was not taken (writer_lock_failed)"),
            false,
        ),
        "config_refused_by_target" if refusal.unknown_request && problem.is_none() => (
            said(
                "在跑的 Runtime 不认识这个请求（runtime_operation_unsupported）",
                "the running Runtime does not know the request (runtime_operation_unsupported)",
            ),
            true,
        ),
        "config_refused_by_target" => match problem {
            Some("not_single_instance") => (
                said(
                    "新配置和在用的那份不止差这一个应用（not_single_instance）",
                    "the new configuration differs from the one in use in more than this one application (not_single_instance)",
                ),
                true,
            ),
            Some("other_instances_affected") => {
                let (zh, en) = match refusal.aliases.as_slice() {
                    [] => (String::new(), String::new()),
                    aliases => (format!("：{}", aliases.join("、")), format!(": {}", aliases.join(", "))),
                };
                (
                    Said::new(
                        format!("这次改动会牵连好几个应用{zh}（other_instances_affected）"),
                        format!("the change would reach several applications{en} (other_instances_affected)"),
                    ),
                    false,
                )
            }
            Some("subsystems_changed") => (
                said(
                    "这次改动会改变 Runtime 开着哪些子系统，比如第一台或最后一台靠发现找到的模拟器（subsystems_changed）",
                    "the change would change which of the Runtime's subsystems run, as the first or the last emulator found by discovery does (subsystems_changed)",
                ),
                true,
            ),
            Some("unsupported_change") => (
                said(
                    "这种改动 Runtime 只在启动时才收，比如设备组里的应用（unsupported_change）",
                    "the Runtime takes a change of this kind only at a start, one in a device group among them (unsupported_change)",
                ),
                true,
            ),
            Some("instance_not_quiet") => (
                said("它手上的事还没停下来（instance_not_quiet）", "it had not gone quiet (instance_not_quiet)"),
                false,
            ),
            Some(other) => (
                Said::new(
                    format!("Runtime 不收（config_refused_by_target，{other}）"),
                    format!("the Runtime does not take it (config_refused_by_target, {other})"),
                ),
                false,
            ),
            None => (
                said("Runtime 不收（config_refused_by_target）", "the Runtime does not take it (config_refused_by_target)"),
                false,
            ),
        },
        other => (Said::new(format!("Lab 拒绝了（{other}）"), format!("the Lab refused it ({other})")), false),
    }
}

/// The sentence of a refusal of `--hot-only`: not done, nothing changed, the reason in the
/// contract's terms ([`hot_reason`]); when only a restart would take it, that this request
/// (`--hot-only`) allows none and so none was made. No other way is named.
fn hot_refused_said(edit: HotEdit, refusal: &HotRefusal) -> Said {
    let (reason, restart) = hot_reason(edit, refusal);
    let (zh, en) = match edit {
        HotEdit::Add => ("没有加上，什么都没改", "Not added, nothing changed"),
        HotEdit::Remove => ("没有撤回，什么都没改", "Not undone, nothing changed"),
    };
    let (tail_zh, tail_en) = if restart {
        (
            "；不重启就做不了，而这次请求（--hot-only）不许重启，所以 Runtime 没有重启。",
            "; it cannot be done without a restart, and this request (--hot-only) allows none, so the Runtime was not restarted.",
        )
    } else {
        ("。", ".")
    };
    Said::new(format!("{zh}：{}{tail_zh}", reason.zh), format!("{en}: {}{tail_en}", reason.en))
}

// ---------------------------------------------------------------------------------------------
// Undoing an add (slice E4; Runtime 70ec0553 for every Runtime line of this section:
// `contracts/install-cli.md:1378-1412`, with "Removing an instance" below it).

impl AddResult {
    /// Whether the add ended with the new application in the configuration: added, or added and not
    /// checked (`post_check_failed`, the file kept). Only such an add is offered to be undone
    /// ([`run_remove`]); one half-way, interrupted or not known is not.
    pub fn in_configuration(&self) -> bool {
        matches!(self, Self::Added { .. } | Self::Unchecked { .. })
    }
}

/// `instance remove <alias> --hot-only` (`contracts/lab-operations.json:4311-4317`): the removal
/// without a restart alone, which names no `config replace` and no restart.
pub fn remove_words(alias: &str) -> Result<Vec<String>, Said> {
    check_word("<alias>", alias)?;
    Ok(["instance", "remove", alias, HOT_ONLY_SWITCH].map(str::to_owned).to_vec())
}

/// What became of the pause the removal set on the application, by the answer: its own pause and
/// its hand-back, each with the Runtime's reply (`pause` and `hand_back`, `instance_hot.rs:
/// 708-724`: `reply.paused`, `reply.returned`), else a `hold` the answer says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveHold {
    /// The answer says no pause of the removal's own: none was set (it used the application's own
    /// lasting pause, or stopped before), or none is said.
    Unsaid,
    /// Handed back: the application is as it was before the hold.
    HandedBack,
    /// It stays, with its reason.
    Kept(String),
}

/// The [`RemoveHold`] of a removal's answer.
fn remove_hold(line: &Value) -> RemoveHold {
    let kept = || line.pointer("/hold/reason").and_then(Value::as_str).unwrap_or(REMOVING_PAUSE_REASON).to_owned();
    match line.pointer("/hold/kept").and_then(Value::as_bool) {
        Some(true) => return RemoveHold::Kept(kept()),
        Some(false) => return RemoveHold::HandedBack,
        None => {}
    }
    if line.pointer("/hand_back/reply/returned").is_some() {
        RemoveHold::HandedBack
    } else if line.pointer("/pause/reply/paused").is_some() {
        RemoveHold::Kept(REMOVING_PAUSE_REASON.to_owned())
    } else {
        RemoveHold::Unsaid
    }
}

/// What `instance remove --hot-only` came to, by its answer ([`judge_remove`]).
#[derive(Debug, Clone, PartialEq)]
pub enum RemoveResult {
    /// Done: the application is out of the configuration and out of the running Runtime, which did
    /// not restart, and the Lab's checks after the apply passed; its pause went with it
    /// (`contracts/install-cli.md:1387-1388`).
    Removed { operation_id: Option<String>, lab: LabWords },
    /// `post_check_failed` at the top: the Runtime applied the new file, which is kept, but a check
    /// after did not pass (`failed_checks`: `bindings`, `pauses`, `config`). `--hot-only` answers
    /// such a check interrupted instead; this is read as the Lab wrote it all the same.
    Unchecked { operation_id: Option<String>, failed_checks: Vec<String>, lab: LabWords },
    /// Refused, nothing changed and nothing restarted: why, in the contract's terms
    /// ([`HotRefusal`]); `hold`: the pause the removal set, handed back; `selfcheck_failed`: the
    /// answer's `failed_checks` names `selfcheck`, the self-check after that hand-back that did not
    /// pass (`contracts/install-cli.md:1409-1411`).
    Refused { refusal: HotRefusal, hold: RemoveHold, selfcheck_failed: bool, lab: LabWords },
    /// `install_operation_interrupted`: a step had no answer that settles it, an apply with no
    /// answer among them, or the checks after it did not pass; the file and the pause may stay, the
    /// journal unfinished, and nothing is sent again. `resume`: the words of `op resume` as the
    /// Lab's `next` names them (`instance_hot.rs:700-705`).
    Interrupted { operation_id: Option<String>, resume: Option<String>, lab: LabWords },
    /// Whether it was undone cannot be told: why; the Lab's words when it answered a line.
    Unknown { why: Said, lab: Option<LabWords> },
}

/// The first value `name` of `outcome` or of a link of it, at any depth.
fn any_value<'a>(outcome: &'a Value, name: &str) -> Option<&'a str> {
    outcome["values"].get(name).and_then(Value::as_str).or_else(|| {
        outcome
            .get("causes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|link| any_value(link, name))
    })
}

/// Judges the answer to `instance remove --hot-only` (Runtime 70ec0553 `crates/lab-rescue/src/
/// install/instance_hot.rs:354-535, 700-724, 1143-1163`).
///
/// - No line, or an exit code that does not go with it ([`heard`]): not known.
/// - `install_operation_interrupted`: interrupted, with the `op resume` words its `next` names.
/// - Done, with no hold said to stay and the answer saying `hot_only: true`, `applied: true` and
///   `runtime_restarted: false`: removed. A done that does not say all of it is not known.
/// - Refused `post_check_failed`: removed and not checked.
/// - Any other refusal, or a line the Lab could not use: refused, by its code and its links
///   ([`HotRefusal`]).
/// - Any other answer: not known.
pub fn judge_remove(code: Option<i32>, line: Option<&Value>) -> RemoveResult {
    let (line, lab, ok) = match heard(code, line) {
        Ok(heard) => heard,
        Err((why, lab)) => return RemoveResult::Unknown { why, lab },
    };
    let outcome = &line["outcome"];
    let top = outcome.get("code").and_then(Value::as_str);
    let refusal = outcome.pointer("/values/install_refusal").and_then(Value::as_str);
    let operation_id = outcome
        .pointer("/values/install_operation_id")
        .and_then(Value::as_str)
        .or_else(|| line.get("operation_id").and_then(Value::as_str))
        .map(str::to_owned);
    if top == Some(INTERRUPTED) {
        return RemoveResult::Interrupted { operation_id, resume: resume_of(&lab), lab };
    }
    if ok && top == Some(DONE) {
        let lacks = hot_done_lacks(line);
        if kept_hold(line).is_none() && lacks.is_empty() {
            return RemoveResult::Removed { operation_id, lab };
        }
        let lacking = if lacks.is_empty() { "a hold kept".to_owned() } else { format!("lacking {}", lacks.join(", ")) };
        return RemoveResult::Unknown {
            why: Said::new(
                "Lab 说做完了，但回答里看不出是不重启就撤回的",
                "the Lab says it is done, but its answer does not show it was undone without a restart",
            )
            .with(format!("{lacking}; {}", lab.outcome)),
            lab: Some(lab),
        };
    }
    if !ok && top == Some(REFUSED) && refusal == Some("post_check_failed") {
        return RemoveResult::Unchecked { operation_id, failed_checks: texts(line.get("failed_checks")), lab };
    }
    if !ok && (refusal.is_some() || top == Some(USAGE_INVALID)) {
        let selfcheck_failed = texts(line.get("failed_checks")).iter().any(|check| check == "selfcheck");
        return RemoveResult::Refused { refusal: hot_refusal_of(outcome), hold: remove_hold(line), selfcheck_failed, lab };
    }
    RemoveResult::Unknown {
        why: Said::new("从 Lab 的回答看不出撤回了没有", "the Lab's answer does not show whether it was undone").with(&lab.outcome),
        lab: Some(lab),
    }
}

/// The plain words of a check after a removal's apply that did not pass, by its name
/// (`instance_change.rs:576-582`).
fn removal_check_said(name: &str) -> Said {
    let (zh, en) = match name {
        "bindings" => ("Runtime 还登记着它", "the Runtime still registers it"),
        "pauses" => ("还看得到它的暂停，或者读不出暂停", "a pause of it still shows, or the pauses could not be read"),
        "config" => ("Runtime 用的还不是新配置", "the Runtime does not use the new configuration"),
        _ => return Said::new(name, name),
    };
    Said::new(format!("{name}（{zh}）"), format!("{name} ({en})"))
}

impl RemoveResult {
    /// The Lab's own words of the answer; `None` when it answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::Removed { lab, .. }
            | Self::Unchecked { lab, .. }
            | Self::Refused { lab, .. }
            | Self::Interrupted { lab, .. } => Some(lab),
            Self::Unknown { lab, .. } => lab.as_ref(),
        }
    }

    /// The console's sentences for it, of the application `alias`: every refusal in words with its
    /// code beside them; no way that restarts the Runtime, which the Lab names none of either.
    pub fn said(&self, alias: &str) -> Said {
        match self {
            Self::Removed { .. } => Said::new(
                format!("撤回了，不重启就生效：「{alias}」已经从配置里拿掉，在跑的 Runtime 也直接放下了它；其他应用照常运行。"),
                format!("Undone, in effect without a restart: \"{alias}\" is out of the configuration and the running Runtime let it go; the other applications ran on."),
            ),
            Self::Unchecked { failed_checks, .. } => {
                let mut parts = vec![Said::new(
                    format!("「{alias}」已经从配置文件里拿掉，新配置留着，但之后的检查没有通过（post_check_failed）。"),
                    format!("\"{alias}\" is out of the configuration file and the new configuration stays, but the checks after did not pass (post_check_failed)."),
                )];
                if !failed_checks.is_empty() {
                    let named: Vec<Said> = failed_checks.iter().map(|name| removal_check_said(name)).collect();
                    parts.push(Said::new(
                        format!("没通过的：{}。", named.iter().map(|said| said.zh.as_str()).collect::<Vec<_>>().join("、")),
                        format!("Not passed: {}.", named.iter().map(|said| said.en.as_str()).collect::<Vec<_>>().join(", ")),
                    ));
                }
                sentences(&parts)
            }
            Self::Refused { refusal, hold, selfcheck_failed, .. } => {
                refused_removal_said(alias, refusal, hold, *selfcheck_failed)
            }
            Self::Interrupted { operation_id, resume, .. } => {
                let id = operation_id.as_deref().unwrap_or("?");
                let reason = REMOVING_PAUSE_REASON;
                sentences(&[
                    Said::new(
                        format!("撤回停在半路（install_operation_interrupted，编号 {id}）：配置文件可能已经换成没有「{alias}」的那份，它也可能还被暂停着（{reason}）。发出去的请求不会再发一次。"),
                        format!("The undo stopped half-way (install_operation_interrupted, operation {id}): the configuration file may already be the one without \"{alias}\", and it may still be paused ({reason}). What was sent is never sent again."),
                    ),
                    hot_resume_said(resume.as_deref()),
                ])
            }
            Self::Unknown { why, .. } => Said::new(
                "不知道撤回了没有，弄清楚之前不要再按",
                "Whether it was undone is not known; press nothing until it is clear",
            )
            .with_said(why),
        }
    }
}

/// The sentences of a refused removal of `alias`: not undone and nothing changed, why in the
/// contract's terms with its code ([`hot_refused_said`]), and what became of the pause the removal
/// set on it. No way that restarts the Runtime is named.
fn refused_removal_said(alias: &str, refusal: &HotRefusal, hold: &RemoveHold, selfcheck_failed: bool) -> Said {
    let mut parts = vec![hot_refused_said(HotEdit::Remove, refusal)];
    match hold {
        RemoveHold::Unsaid => {}
        RemoveHold::HandedBack => parts.push(Said::new(
            format!("这次给「{alias}」挂上的暂停已经交还。"),
            format!("The pause this undo set on \"{alias}\" is handed back."),
        )),
        RemoveHold::Kept(reason) => parts.push(Said::new(
            format!("这次给「{alias}」挂上的暂停还在（{reason}），见下面 Lab 的回答。"),
            format!("The pause this undo set on \"{alias}\" stays ({reason}); see the Lab's answer below."),
        )),
    }
    if selfcheck_failed {
        parts.push(Said::new(
            "交还以后的自检没有通过（selfcheck），见下面 Lab 的回答。",
            "The self-check after the hand-back did not pass (selfcheck); see the Lab's answer below.",
        ));
    }
    sentences(&parts)
}

/// What [`run_remove`] came to.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoveRun {
    /// Nothing ran: an installer operation is under way or unfinished under the root, its writer
    /// lock cannot be tried, or the alias cannot be a word of the Lab's line.
    NotRun(Said),
    /// `instance remove` ran: the application it was for, its command line and what it came to.
    Ran { alias: String, command: String, result: RemoveResult },
    /// It still ran at [`ADD_TIMEOUT`] and was left running.
    LeftRunning { command: String, why: Said },
}

impl RemoveRun {
    /// The Lab's own words; `None` when it did not run or answered no line.
    pub fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::NotRun(_) | Self::LeftRunning { .. } => None,
            Self::Ran { result, .. } => result.lab(),
        }
    }

    /// The console's sentences for it.
    pub fn said(&self) -> Said {
        match self {
            Self::NotRun(why) => Said::new("没有撤回", "Not undone").with_said(why),
            Self::Ran { alias, result, .. } => result.said(alias),
            Self::LeftRunning { why, .. } => Said::new(
                "Lab 很久还没做完，没有停下它，它可能还在撤回；「重读」能看到它还在不在做",
                "The Lab is not done after a long wait; it was not stopped and may still be undoing it; \"Read Again\" shows whether it still runs",
            )
            .with_said(why),
        }
    }
}

/// Takes `alias`, the application an add of this console just wrote into the configuration
/// ([`AddResult::in_configuration`]), out of `root` again with the root's Lab `program`: once
/// `install_guard::clear_to_run` finds no installer operation under the root (the Lab refuses beside
/// an unfinished one), `instance remove <alias> --hot-only` ([`remove_words`]) as `Lab-救急` in the
/// root, never ended, its command line and whole answer to `log`, its answer judged
/// ([`judge_remove`]). One run, one end, nothing after it: no retry, no `undo`, no `op resume`,
/// whatever the answer names. It needs a Runtime that answers and a Lab that lists `--hot-only` on
/// the row ([`HotOnly::remove`]), and runs the Lab and waits for it, for minutes (check-config, the
/// dry run, the drain of the application's runs, the apply): call it off the window's thread, with
/// the Runtime and the root still those the read found and the root's add mutex held
/// ([`add_mutex_name`]).
pub fn run_remove(root: &Path, program: &Path, alias: &str, log: &mut dyn FnMut(Said)) -> RemoveRun {
    let ready = remove_words(alias).and_then(|words| match install_guard::clear_to_run(root, GUARD_LOOKS_APART) {
        InstallState::Idle => Ok(words),
        state => Err(not_clear(&state)),
    });
    let words = match ready {
        Ok(words) => words,
        Err(why) => {
            log(Said::new("没有跑撤回这次添加", "the undo of the add was not run").with_said(&why));
            return RemoveRun::NotRun(why);
        }
    };
    let doing = Said::new("用 Lab 撤回刚加上的应用", "taking the application just added out again with the Lab");
    let (command, came) = run_unended(program, root, &words, doing, log);
    let result = match came {
        Came::Answered { code, line } => judge_remove(code, line.as_ref()),
        Came::Nothing(why) => RemoveResult::Unknown { why, lab: None },
        Came::LeftRunning(why) => return RemoveRun::LeftRunning { command, why },
    };
    RemoveRun::Ran { alias: alias.to_owned(), command, result }
}

// ---------------------------------------------------------------------------------------------
// An add left half-done (#492 design §8).

/// `left` when the unfinished `operation` is an add, by its kind and its journal; `None` otherwise.
fn pending_add(operation: &Operation, journal: &Value, left: LeftAdd) -> Result<Option<LeftAdd>, Said> {
    Ok((operation.kind == "config_replace" && journal_adds(journal)?).then_some(left))
}

/// Whether `operation`, with its `journal`, is one the panel itself runs and so offers to finish
/// when a read finds it unfinished, whoever ran it: an add (a `config_replace` whose input names
/// `instance_add`), an undo of one, "Hold to Undo This Add" (a `config_replace` whose input names
/// `instance_remove`, which an apply with no answer leaves for `op resume`: Runtime
/// `contracts/install-cli.md`, "Removing an instance"), or a release of an add's hold, "Release the
/// Other Applications": a
/// `release_hold` whose input `hold` is a `lab-instance-<ms>` reason ([`ADD_HOLD_PREFIX`]). The
/// Lab's `release-hold <reason>` is its own journalled operation of that kind, with that input and
/// one step `release_hold`, resumed by `op resume` (Runtime 8be4a82e
/// `crates/lab-rescue/src/install/deploy.rs:3009-3074`; `crates/lab-rescue/src/install/mod.rs:
/// 640-688`; `contracts/install-cli.md:560-563, 3160`). A journal that does not read is no such
/// operation.
pub fn panel_runs(operation: &Operation, journal: &Value) -> bool {
    match operation.kind.as_str() {
        "config_replace" => {
            journal_adds(journal).unwrap_or(false)
                || journal.pointer("/inputs/instance_remove").is_some()
        }
        "release_hold" => journal
            .pointer("/inputs/hold")
            .and_then(Value::as_str)
            .is_some_and(|reason| reason.starts_with(ADD_HOLD_PREFIX)),
        _ => false,
    }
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

/// The alias an add's journal records (`inputs.instance_add.alias`).
fn new_alias(journal: &Value) -> Option<&str> {
    journal.pointer("/inputs/instance_add/alias").and_then(Value::as_str)
}

/// Whether the new application of an add's `journal` has its `instance.added` pause among `pauses`;
/// `None` when the journal names no alias, or its file is not in place (put back, or never swapped
/// in), so the configuration does not have it.
fn added_paused(journal: &Value, pauses: &[SeenPause]) -> Result<Option<bool>, Said> {
    if !journal_swapped(journal)? {
        return Ok(None);
    }
    Ok(new_alias(journal).map(|alias| {
        pauses
            .iter()
            .any(|pause| pause.alias.as_deref() == Some(alias) && pause.reason == INSTANCE_ADDED_PAUSE_REASON)
    }))
}

/// Where the new configuration file is after an add that ended with the Runtime stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoppedFile {
    /// In place: the new application is in the configuration.
    InPlace,
    /// It did not start, and the Lab put the former file back.
    PutBack,
    /// Not in place: the add stopped once the Runtime was closed and before the swap, or was undone.
    NotInPlace,
}

/// What an add that ended leaves while the Runtime is stopped ([`stopped_add`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoppedAdd {
    pub file: StoppedFile,
    /// The reason of the hold its journal leaves on the other applications, which the Runtime's next
    /// start restores (Runtime bb1e9bdd `contracts/install-cli.md:1659-1662`).
    pub hold: Option<String>,
}

/// What the journal of an add that did not end done leaves while the Runtime is stopped; `None` when
/// nothing is left. With no Runtime no `Status` shows a hold, so it is read from the journal (Runtime
/// bb1e9bdd `crates/lab-rescue/src/install/`):
///
/// - its `swap_file` still done: the new file is in place;
/// - `rollback.reversed_at_unix_ms` set: the file was put back (`deploy.rs:1078-1088`; the swap then
///   `undone`), and something is left only while the hold is on, the former file not started either;
/// - neither, yet the Runtime was closed: `s0.head` is read only after the close went through
///   (`deploy.rs:680-706`), and `ledger_head_unreadable` is that read's refusal. A close refused
///   leaves neither, and hands the hold back (`deploy.rs:650-661`).
///
/// The hold (`inputs.hold`) is on until a `release_hold` step of the journal `resumed` it
/// (`deploy.rs:1146-1148`); one skipped or never begun keeps it, and so does an undo
/// (`contracts/install-cli.md:1687-1690`). A journal without inputs or steps is not known.
pub fn stopped_add(journal: &Value) -> Result<Option<StoppedAdd>, Said> {
    let swapped = journal_swapped(journal)?;
    let released = journal.get("steps").and_then(Value::as_array).into_iter().flatten().any(|step| {
        step.get("kind").and_then(Value::as_str) == Some("release_hold")
            && step.pointer("/evidence/resumed").is_some_and(Value::is_array)
    });
    let hold = held_by(journal)?.filter(|_| !released);
    let put_back = journal.pointer("/rollback/reversed_at_unix_ms").is_some_and(Value::is_u64);
    let closed = journal.pointer("/s0/head").is_some_and(Value::is_u64)
        || journal.pointer("/result/values/install_refusal").and_then(Value::as_str) == Some("ledger_head_unreadable");
    let file = if swapped {
        StoppedFile::InPlace
    } else if hold.is_some() && put_back {
        StoppedFile::PutBack
    } else if hold.is_some() && closed {
        StoppedFile::NotInPlace
    } else {
        return Ok(None);
    };
    Ok(Some(StoppedAdd { file, hold }))
}

/// What an earlier console left of an add: the unfinished operation when it is an add ([`Pending`]);
/// else, while the Runtime runs, an add's hold it shows, or with none a newest operation that is an
/// add the hot path left ([`hot_left`]); else, while it is stopped, a newest
/// operation that is an add which did not end done and left its file in place or its hold on
/// ([`stopped_add`]). Wherever a Lab is at work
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
            let new_paused = match &add {
                Some((_, journal)) => added_paused(journal, pauses)?,
                None => None,
            };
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
            if !journal_adds(&journal)? || stopped_add(&journal)?.is_none() {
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
                "hold": {"reason": "lab-instance-5", "kept": !released},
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
                hold: None,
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
        assert_eq!(result.hold(), Some("lab-instance-5"));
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
            hot_only: false,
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
        // To a running Runtime: the switch last, a word of its own with no value (Runtime 70ec0553
        // `contracts/lab-operations.json:4226`, `"form": "switch"`).
        asked.hot_only = true;
        let words = add_words(&asked).expect("the words with the switch");
        assert_eq!(words[words.len() - 3..], ["--like", "alpha-1", "--hot-only"]);
        assert_eq!(words.iter().filter(|word| *word == HOT_ONLY_SWITCH).count(), 1);
        assert!(!add_words(&request()).expect("the stopped path's words").contains(&HOT_ONLY_SWITCH.to_owned()));
    }

    fn online_as(pid: u32, epoch: &str) -> RuntimeNow {
        RuntimeNow::Online(Online {
            pid,
            epoch: epoch.to_owned(),
            idle_action: Ok("close_app".to_owned()),
            pauses: Ok(Vec::new()),
        })
    }

    #[test]
    fn a_running_runtime_is_sent_an_add_only_with_hot_only_and_never_one_that_restarts_it() {
        let online = online_as(7, "epoch-1");
        assert_eq!(route_of(&online, true), Some(Way::HotOnly));
        // A Lab or a Runtime that cannot promise no restart: no way at all while it runs.
        assert_eq!(route_of(&online, false), None);
        // With no Runtime, the file alone, as before, whatever the Lab lists.
        assert_eq!(route_of(&RuntimeNow::Stopped, false), Some(Way::FileOnly));
        assert_eq!(route_of(&RuntimeNow::Stopped, true), Some(Way::FileOnly));
        for unsettled in [RuntimeNow::Unknown, RuntimeNow::NoAnswer, RuntimeNow::Starting, RuntimeNow::NotThisRoot] {
            assert_eq!(route_of(&unsettled, true), None, "{unsettled:?}");
        }
        let manifest = |range: Value| json!({"interfaces": {"speaks": {"runtime-client": range, "actingd-config": [1, 31]}}});
        assert_eq!(declares_hot(&manifest(json!([18, 27]))), Some(true));
        assert_eq!(declares_hot(&manifest(json!([18, 21]))), Some(true));
        assert_eq!(declares_hot(&manifest(json!([18, 20]))), Some(false));
        assert_eq!(declares_hot(&manifest(json!("27"))), None);
        assert_eq!(declares_hot(&json!({"interfaces": {}})), None);
    }

    fn help_answer(code: Option<i32>, line: Value) -> Answer {
        Answer {
            command: "actinglab --json help".to_owned(),
            code,
            line: Some(line),
            outcome: Default::default(),
            stdout: String::new(),
            stderr: String::new(),
            held: false,
        }
    }

    /// `help <row>`'s answer with the parameters named, `hot_only` a switch as the table writes it
    /// (Runtime 70ec0553 `contracts/lab-operations.json:4226, 4315`).
    fn help_of(row: &str, params: &[&str]) -> Value {
        let params: Vec<Value> = params
            .iter()
            .map(|name| match *name {
                HOT_ONLY => json!({"name": name, "form": "switch", "type": "boolean", "required": false}),
                _ => json!({"name": name, "form": "option", "type": "string"}),
            })
            .collect();
        json!({"command": {"name": row, "module": "rescue", "params": params}})
    }

    #[test]
    fn hot_only_is_read_from_the_help_of_each_row() {
        let mut with_switch = ADD_PARAMS.to_vec();
        with_switch.push(HOT_ONLY);
        let add = help_answer(Some(0), help_of("instance add", &with_switch));
        let remove = help_answer(Some(0), help_of("instance remove", &["alias", HOT_ONLY]));
        assert_eq!(hot_only_of(&add, &remove), Ok(HotOnly { add: true, remove: true }));
        // A Lab before Runtime 70ec0553: the rows without the switch.
        let old_add = help_answer(Some(0), help_of("instance add", &ADD_PARAMS));
        let old_remove = help_answer(Some(0), help_of("instance remove", &["alias"]));
        assert_eq!(hot_only_of(&old_add, &old_remove), Ok(HotOnly { add: false, remove: false }));
        assert_eq!(hot_only_of(&add, &old_remove), Ok(HotOnly { add: true, remove: false }));
        // A Lab that lacks `instance remove` answers the group: it lists nothing.
        let group = help_answer(Some(0), json!({"group": "instance"}));
        assert_eq!(hot_only_of(&add, &group), Ok(HotOnly { add: true, remove: false }));
        // Any other answer is not known, never "lacks it".
        let crashed = help_answer(Some(2), json!({"outcome": {"code": "internal_error", "category": "fatal"}}));
        assert!(hot_only_of(&crashed, &remove).is_err());
        assert!(hot_only_of(&add, &crashed).is_err());
        // What the console must find on instance add is as before: the switch is asked of the
        // running path alone.
        let emulators = help_answer(Some(0), help_of("emulators", &[]));
        assert_eq!(lab_lacking(&old_add, &emulators), Ok(Vec::new()));
        assert!(!ADD_PARAMS.contains(&HOT_ONLY));
    }

    fn found(hot_only: Result<HotOnly, Said>) -> LabLook {
        LabLook::Found(LabFound {
            program: PathBuf::from("tools/actinglab.exe"),
            lacking: Ok(Vec::new()),
            starts_paused: Ok(true),
            hot_only,
        })
    }

    #[test]
    fn with_the_runtime_running_the_lab_must_list_hot_only_and_the_runtime_take_it() {
        let both = found(Ok(HotOnly { add: true, remove: true }));
        let running = Some(AddPath::Running);
        assert_eq!(lab_gate(&both, running, &Ok(true)), Gate::Met);
        assert!(hot_only_ready(&both, &Ok(true)));
        // A Lab without the switch on instance add: not met, whatever the Runtime declares.
        let old = found(Ok(HotOnly { add: false, remove: true }));
        let gate = lab_gate(&old, running, &Ok(true));
        assert!(
            matches!(&gate, Gate::Unmet(said) if said.zh.contains("--hot-only") && said.en.contains("without a restart")),
            "{gate:?}"
        );
        assert!(!hot_only_ready(&old, &Ok(true)));
        // A Runtime below runtime-client 21, which `--hot-only` refuses `interface_edge`.
        let gate = lab_gate(&both, running, &Ok(false));
        assert!(matches!(&gate, Gate::Unmet(said) if said.zh.contains("低于 21") && said.zh.contains("做不重启的添加") && said.en.contains("below 21")), "{gate:?}");
        assert!(!hot_only_ready(&both, &Ok(false)));
        // Not known, either of them: no add while it runs.
        let rows_unread = || found(Err(Said::new("读不出", "unread")));
        let manifest_unread: Result<bool, Said> = Err(Said::new("读不出", "unread"));
        assert!(matches!(lab_gate(&rows_unread(), running, &Ok(true)), Gate::Unknown(_)));
        assert!(matches!(lab_gate(&both, running, &manifest_unread), Gate::Unknown(_)));
        assert!(!hot_only_ready(&rows_unread(), &Ok(true)) && !hot_only_ready(&both, &manifest_unread));
        // The stopped path asks neither: the file alone, as before.
        assert_eq!(lab_gate(&old, Some(AddPath::Stopped), &Ok(false)), Gate::Met);
        assert_eq!(lab_gate(&rows_unread(), Some(AddPath::Stopped), &manifest_unread), Gate::Met);
        assert_eq!(lab_gate(&old, None, &Ok(false)), Gate::Met);
    }

    #[test]
    fn an_add_or_its_undo_is_sent_only_to_the_root_and_the_runtime_the_read_found() {
        let read = online_as(7, "epoch-1");
        assert!(same_runtime(&read, &online_as(7, "epoch-1")));
        // Restarted since, or another process: another owner.
        assert!(!same_runtime(&read, &online_as(7, "epoch-2")));
        assert!(!same_runtime(&read, &online_as(8, "epoch-1")));
        // An epoch not read tells no owner.
        assert!(!same_runtime(&online_as(7, ""), &online_as(7, "")));
        assert!(same_runtime(&RuntimeNow::Stopped, &RuntimeNow::Stopped));
        for other in [RuntimeNow::Stopped, RuntimeNow::Unknown, RuntimeNow::NoAnswer, RuntimeNow::Starting] {
            assert!(!same_runtime(&read, &other) && !same_runtime(&other, &read), "{other:?}");
        }
        assert!(!same_runtime(&RuntimeNow::Unknown, &RuntimeNow::Unknown));
        assert!(same_root(Path::new("D:\\Fake\\Root"), Path::new("d:/fake/root\\")));
        assert!(!same_root(Path::new("D:\\Fake\\Root"), Path::new("D:\\Fake\\Other")));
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
                epoch: "epoch-1".to_owned(),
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
                "pause_added": ["pause", "alpha-3", "--reason", "instance.added"],
                "resume_global": ["resume"],
                "config_replace": ["config", "replace", "actingd.config.json.part-1"],
                "resume": [["resume", "beta"]],
                "start": ["install", "start", "--root", "R"],
                "later": ["later"]
            }
        });
        let steps = next_steps(&line);
        let by = |key: &str| steps.iter().find(|step| step.key == key).expect(key).clone();
        for key in ["up", "undo", "selfcheck", "instance_add", "release_hold", "pause_added", "resume_global", "config_replace"] {
            let step = by(key);
            assert_eq!(step.form, line["next"][key], "{key}");
            assert!(step.lab_words.is_some() && step.said.is_some(), "{key}: {step:?}");
        }
        assert_eq!(by("undo").lab_words, Some(vec!["undo".to_owned(), "op-1".to_owned()]));
        // An older Lab's actingctl forms, an installer form the module did not translate and the
        // list of a hold's instances to resume: shown as written, without plain words.
        for key in ["actingctl_release_hold", "actingctl_resume", "resume", "start"] {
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
                paused: Paused::StartPaused,
                operation_id: Some("op-7".to_owned()),
                lab: lab_words(&hot)
            }
        );
        assert!(result.said().expect("said").zh.contains("不重启就生效"));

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
                new_unpaused: false,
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
                "pause_added": ["pause", "alpha-3", "--reason", "instance.added"],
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
        let said = result.said().expect("said");
        assert!(said.zh.contains("op-9") && said.zh.contains("「接着做完」"), "{said}");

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

    // After an add (slice E2). The sample answers and journals are of the shapes Runtime bb1e9bdd,
    // v0.12.176, writes in its own tests under `crates/lab-rescue/src/install/`, named at each.

    const HOLD: &str = "lab-instance-5";

    fn linked(mut outcome: Value, relation: &str, mut link: Value) -> Value {
        link["relation"] = json!(relation);
        if outcome["causes"].is_null() {
            outcome["causes"] = json!([]);
        }
        outcome["causes"].as_array_mut().expect("causes").push(link);
        outcome
    }

    fn with_value(mut outcome: Value, name: &str, value: Value) -> Value {
        outcome["values"][name] = value;
        outcome
    }

    fn list(aliases: &[&str]) -> Vec<String> {
        aliases.iter().map(|alias| (*alias).to_owned()).collect()
    }

    /// An add's journal on the restart path: its configuration swap's state, the ledger head read
    /// after the close, its rollback, its return's release step and its result.
    fn restart_journal(swap: &str, head: Value, rollback: Value, release: Value, result: Value) -> Value {
        json!({
            "kind": "config_replace",
            "inputs": {"hold": HOLD, "instance_add": {"alias": "alpha-3", "start_paused": true}},
            "s0": {"head": head, "epoch": "e-1", "pauses": [], "instructions": null},
            "steps": [
                {"n": 1, "kind": "pause", "state": "done"},
                {"n": 2, "kind": "close", "state": "done"},
                {"n": 3, "kind": "stage_file", "state": "done"},
                {"n": 4, "kind": "swap_file", "state": swap},
                release
            ],
            "undo": null,
            "rollback": rollback,
            "result": result,
            "finished_at_unix_ms": 9
        })
    }

    fn reversed() -> Value {
        json!({"started_at_unix_ms": 5, "to": "sha256:b", "failed": ["ready"], "reversed_at_unix_ms": 6})
    }

    fn release_step(state: &str, evidence: Value) -> Value {
        json!({"n": 5, "kind": "release_hold", "state": state, "evidence": evidence})
    }

    #[test]
    fn an_add_whose_former_file_did_not_start_either_is_left_by_its_hold_with_the_runtime_stopped() {
        let planned = || release_step("planned", Value::Null);
        // gate_515_start_rollback.rs, t3: the return's start ended too; the hold stays.
        let returned = restart_journal("undone", json!(41), reversed(), planned(), refused("runtime_start_failed"));
        assert_eq!(
            stopped_add(&returned),
            Ok(Some(StoppedAdd { file: StoppedFile::PutBack, hold: Some(HOLD.to_owned()) }))
        );
        let said = LeftAdd::FailedStopped { operation_id: "op-7".to_owned(), journal: returned.clone() }.said();
        assert!(said.zh.contains("已经退回原来的配置") && said.zh.contains(HOLD) && !said.zh.contains("写进配置"), "{said}");
        // t1: every step of the return ran and the hold was handed back: nothing is left.
        let resumed = release_step("done", json!({"reason": HOLD, "resumed": ["beta"], "global_resumed": true}));
        let released = restart_journal("undone", json!(41), reversed(), resumed, refused("config_rolled_back"));
        assert_eq!(stopped_add(&released), Ok(None));
        // The return's checks did not pass: its release is skipped, the hold stays.
        let skipped = release_step("done", json!({"reason": HOLD, "skipped": "post_check_failed"}));
        let kept = restart_journal("undone", json!(41), reversed(), skipped, refused("config_rolled_back"));
        assert!(matches!(stopped_add(&kept), Ok(Some(StoppedAdd { file: StoppedFile::PutBack, hold: Some(_) }))));

        // Closed, then refused before the swap: the ledger's head unread, or read and the owner lock
        // still held. The hold stays.
        for (head, refusal) in [(Value::Null, "ledger_head_unreadable"), (json!(41), "owner_lock_held")] {
            let closed = restart_journal("planned", head, Value::Null, planned(), refused(refusal));
            assert_eq!(
                stopped_add(&closed),
                Ok(Some(StoppedAdd { file: StoppedFile::NotInPlace, hold: Some(HOLD.to_owned()) })),
                "{refusal}"
            );
            let said = LeftAdd::FailedStopped { operation_id: "op-7".to_owned(), journal: closed }.said();
            assert!(said.zh.contains("不在配置里") && said.zh.contains("先启动 Runtime"), "{said}");
        }
        // The close itself refused: the hold was handed back, so nothing is left.
        let refused_close = restart_journal("planned", Value::Null, Value::Null, planned(), refused("runtime_stop_failed"));
        assert_eq!(stopped_add(&refused_close), Ok(None));

        // The new file in place, as before, now with its hold.
        let in_place = restart_journal("done", json!(41), Value::Null, planned(), refused("writer_lock_failed"));
        assert_eq!(
            stopped_add(&in_place),
            Ok(Some(StoppedAdd { file: StoppedFile::InPlace, hold: Some(HOLD.to_owned()) }))
        );
        let said = LeftAdd::FailedStopped { operation_id: "op-7".to_owned(), journal: in_place }.said();
        assert!(said.zh.contains("已经写进配置") && said.zh.contains(HOLD), "{said}");
        assert!(stopped_add(&json!({"inputs": {}})).is_err(), "no steps: not known");
        assert!(stopped_add(&json!({"steps": []})).is_err(), "no inputs: not known");
    }

    #[test]
    fn the_new_application_of_a_hold_left_is_looked_for_only_while_its_file_is_in_place() {
        let pause = |alias: &str, reason: &str| SeenPause { alias: Some(alias.to_owned()), reason: reason.to_owned() };
        let journal = |swap: &str| restart_journal(swap, json!(41), Value::Null, release_step("planned", Value::Null), done());
        let added = [pause("beta", HOLD), pause("alpha-3", "instance.added")];
        assert_eq!(added_paused(&journal("done"), &added), Ok(Some(true)));
        assert_eq!(added_paused(&journal("done"), &added[..1]), Ok(Some(false)));
        assert_eq!(added_paused(&journal("undone"), &added[..1]), Ok(None), "put back: not in the configuration");

        let left = |add: Option<(String, Value)>| LeftAdd::HoldLeft { reason: HOLD.to_owned(), add, release: None, new_paused: None };
        let known = left(Some(("op-7".to_owned(), journal("done"))));
        assert!(known.said().zh.contains("上一次添加"));
        assert_eq!(known.release(), Some(Release { reason: HOLD.to_owned(), new_alias: Some("alpha-3".to_owned()) }));
        // No journal: the hold may be a device change's, so it is not called an add's.
        let unknown = left(None);
        assert!(!unknown.said().zh.contains("上一次添加") && unknown.said().zh.contains("换设备"), "{}", unknown.said());
        assert!(!unknown.said().en.contains("last add"), "{}", unknown.said());
        assert_eq!(unknown.release(), Some(Release { reason: HOLD.to_owned(), new_alias: None }));
        assert_eq!(LeftAdd::Interrupted { operation_id: "op-7".to_owned(), journal: journal("done") }.release(), None);
    }

    #[test]
    fn an_add_not_added_says_when_the_runtime_is_stopped() {
        // gate_515_start_rollback.rs, t3: both starts ended, the former file back in place.
        let both = json!({
            "added": {"alias": "alpha-3"},
            "hold": {"reason": HOLD, "kept": true},
            "next": {"start": ["up"], "release_hold": ["release-hold", HOLD]},
            "rollback": {"config_restored": true, "runtime_running": false, "released": false},
            "steps": [checked()],
            "outcome": refused("runtime_start_failed")
        });
        let result = judge(Some(1), Some(&both), &sha(OLD), &sha(OLD));
        assert!(matches!(&result, AddResult::NotAdded { runtime_stopped: true, hold: Some(reason), .. } if reason == HOLD), "{result:?}");
        let said = result.said().expect("said");
        assert!(said.zh.contains("没在运行") && said.zh.contains("先启动 Runtime") && said.zh.contains("退回原来的配置"), "{said}");
        assert_eq!(result.release("alpha-3"), Some(Release { reason: HOLD.to_owned(), new_alias: Some("alpha-3".to_owned()) }));

        // Closed, then refused before the swap: `next` names the start.
        let mut closed = both.clone();
        closed.as_object_mut().expect("an answer").remove("rollback");
        closed["outcome"] = refused("ledger_head_unreadable");
        assert!(matches!(judge(Some(1), Some(&closed), &sha(OLD), &sha(OLD)), AddResult::NotAdded { runtime_stopped: true, .. }));
        // The close refused: `next` names it too, but the Runtime may still run.
        closed["outcome"] = refused("runtime_stop_failed");
        closed["hold"]["kept"] = json!(false);
        let result = judge(Some(1), Some(&closed), &sha(OLD), &sha(OLD));
        assert!(matches!(&result, AddResult::NotAdded { runtime_stopped: false, hold: None, .. }), "{result:?}");
        assert_eq!(result.release("alpha-3"), None);
    }

    #[test]
    fn an_add_not_checked_says_when_the_new_application_is_not_paused() {
        // gate_421_inst5.rs, inst5b_a_refused_pause_of_the_added_instance_keeps_the_global_pause_and_the_hold.
        let unpaused = json!({
            "added": {"alias": "alpha-3"},
            "hold": {"reason": HOLD, "kept": true},
            "next": {
                "pause_added": ["pause", "alpha-3", "--reason", "instance.added"],
                "release_hold": ["release-hold", HOLD],
                "resume": [["resume", "beta"]],
                "resume_global": ["resume"]
            },
            "steps": [checked(), step("swap", done(), json!({})), step("pause_added", refused("post_check_failed"), json!({"set": false}))],
            "outcome": with_value(refused("post_check_failed"), "alias", json!("alpha-3"))
        });
        let result = judge(Some(1), Some(&unpaused), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&result, AddResult::Unchecked { new_unpaused: true, hold: Some(_), failed_checks, .. } if failed_checks.is_empty()), "{result:?}");
        let said = result.said().expect("said");
        assert!(said.zh.contains("还没挂上暂停") && said.zh.contains(HOLD), "{said}");
    }

    #[test]
    fn the_new_application_is_paused_first_only_when_status_lists_it_unpaused() {
        let release = |alias: Option<&str>| Release { reason: HOLD.to_owned(), new_alias: alias.map(str::to_owned) };
        let seen = |listed: &[&str], paused: &[(Option<&str>, &str)]| SeenStatus {
            listed: listed.iter().map(|alias| (*alias).to_owned()).collect(),
            pauses: paused
                .iter()
                .map(|(alias, reason)| SeenPause { alias: alias.map(str::to_owned), reason: (*reason).to_owned() })
                .collect(),
        };
        // The global pause and the others' holds are not its own pause.
        let unpaused = seen(&["beta", "alpha-3"], &[(None, HOLD), (Some("beta"), HOLD)]);
        assert_eq!(release(Some("alpha-3")).pause_first(&unpaused), Some("alpha-3"));
        for reason in ["instance.added", "someone-else"] {
            let paused = seen(&["beta", "alpha-3"], &[(Some("alpha-3"), reason)]);
            assert_eq!(release(Some("alpha-3")).pause_first(&paused), None, "{reason}");
        }
        assert_eq!(release(Some("alpha-3")).pause_first(&seen(&["beta"], &[])), None, "not listed: not in the configuration");
        assert_eq!(release(None).pause_first(&unpaused), None);

        assert_eq!(pause_words("alpha-3").expect("words"), ["pause", "alpha-3", "--reason", "instance.added"]);
        assert_eq!(release_words(HOLD).expect("words"), ["release-hold", HOLD]);
        assert_eq!(finish_words("op-9").expect("words"), ["op", "resume", "op-9"]);
        assert!(pause_words("-x").is_err() && release_words("").is_err() && finish_words("--op").is_err());
    }

    #[test]
    fn a_pause_holds_though_not_quiet_yet_but_not_once_lifted_or_refused() {
        let paused = envelope(PAUSED, "success", json!({}));
        assert_eq!(judge_pause(Some(0), Some(&json!({"outcome": paused}))), Ok(()));
        // apps/actinglab/src/tests/gate_480_pg2c.rs: the receipt's outcome, its own cause below it.
        let because = |code: &str| {
            let receipt = linked(
                envelope("request_pause_scheduling_completed", "success", json!({})),
                "caused_by",
                envelope(code, "info", json!({"pause_stage": "paused"})),
            );
            json!({"outcome": linked(paused.clone(), "caused_by", receipt)})
        };
        assert_eq!(judge_pause(Some(0), Some(&because("scheduling_pause_standing"))), Ok(()));
        let (why, lab) = judge_pause(Some(0), Some(&because(PAUSE_LIFTED))).expect_err("lifted again");
        assert!(why.zh.contains("被解除") && lab.is_some(), "{why}");

        let denied = json!({"outcome": envelope("scheduling_already_paused", "error", json!({}))});
        let (why, lab) = judge_pause(Some(1), Some(&denied)).expect_err("denied");
        assert!(why.zh.contains("scheduling_already_paused"), "{why}");
        let run = ReleaseRun::NotPaused { command: "pause".to_owned(), why, lab };
        assert!(run.said().zh.contains("其他应用还按着") && run.lab().is_some(), "{}", run.said());
        assert!(judge_pause(Some(0), Some(&json!({"outcome": done()}))).is_err(), "another answer's code");
        assert!(judge_pause(Some(0), None).is_err());
        assert!(judge_pause(Some(1), Some(&json!({"outcome": paused}))).is_err(), "the exit code does not go with it");
    }

    #[test]
    fn a_release_done_names_what_it_resumed_and_what_stays_paused() {
        // gate_434_lab3.rs: two released; gate_453_s3.rs: one held again with instance.added.
        let answer = json!({
            "operation_id": "op-8",
            "release": {
                "reason": HOLD, "resumed": ["beta"], "global_resumed": true,
                "held_again": [{"alias": "alpha-3", "reason": "instance.added", "revision": 4}],
                "handed_back": {"instances": []}
            },
            "hold": {"reason": HOLD, "kept": false, "release": {"reason": HOLD, "resumed": ["beta"]}},
            "outcome": with_value(done(), "count", json!(1))
        });
        let result = judge_release(Some(0), Some(&answer));
        assert_eq!(
            result,
            ReleaseResult::Released { resumed: list(&["beta"]), held_again: list(&["alpha-3"]), lab: lab_words(&answer) }
        );
        let said = ReleaseRun::Ran { paused: Some("alpha-3".to_owned()), command: "release-hold".to_owned(), result }.said();
        assert!(said.zh.starts_with("新应用「alpha-3」先暂停着") && said.zh.contains("已经放开：beta。"), "{said}");
        // A done that says the hold stays is not taken for a release.
        let mut kept = answer.clone();
        kept["hold"]["kept"] = json!(true);
        assert!(matches!(judge_release(Some(0), Some(&kept)), ReleaseResult::Unknown { .. }));
        assert!(matches!(judge_release(None, Some(&answer)), ReleaseResult::Unknown { lab: Some(_), .. }));
        assert!(matches!(judge_release(Some(0), None), ReleaseResult::Unknown { lab: None, .. }));
    }

    /// A refused `release-hold` whose hold stays.
    fn unreleased(outcome: Value, release: Value) -> Value {
        json!({
            "hold": {"reason": HOLD, "kept": true, "release": release},
            "next": {"release_hold": ["release-hold", HOLD]},
            "outcome": outcome
        })
    }

    #[test]
    fn a_release_refused_names_what_unreleased_names_and_the_global_pause() {
        // gate_install_busy.rs, ib_hr_release_hold_asks_every_instance_and_names_the_busy_one.
        let busy = with_value(refused("instances_not_idle"), "aliases", json!(["alpha-1"]));
        let result = judge_release(Some(1), Some(&unreleased(busy.clone(), json!({"resumed": ["beta"], "unreleased": ["alpha-1"], "global": true}))));
        assert!(
            matches!(&result, ReleaseResult::StillHeld { resumed, unreleased, global_left: false, .. }
                if *resumed == list(&["beta"]) && *unreleased == list(&["alpha-1"])),
            "{result:?}"
        );
        let said = result.said();
        assert!(said.zh.contains("还按着：alpha-1。") && said.zh.contains("正忙") && said.zh.contains("已经放开：beta。"), "{said}");
        assert!(said.en.contains("Still held: alpha-1."), "{said}");

        // ib_hr_another_refusal_of_an_answering_runtime_is_hold_release_refused: one refused, one busy.
        let both = linked(with_value(refused("hold_release_refused"), "alias", json!("alpha-1")), "related", busy.clone());
        let result = judge_release(Some(1), Some(&unreleased(both, json!({"resumed": [], "unreleased": ["alpha-1", "alpha-2"]}))));
        assert!(
            matches!(&result, ReleaseResult::StillHeld { unreleased, global_left: false, .. } if *unreleased == list(&["alpha-1", "alpha-2"])),
            "{result:?}"
        );
        // The global pause refused: no alias names it, at the top or in a link, and `unreleased` does not.
        for outcome in [refused("hold_release_refused"), linked(busy, "related", refused("hold_release_refused"))] {
            let result = judge_release(Some(1), Some(&unreleased(outcome, json!({"resumed": ["beta"], "unreleased": []}))));
            assert!(matches!(&result, ReleaseResult::StillHeld { global_left: true, .. }), "{result:?}");
            assert!(result.said().zh.contains("全局暂停也还挂着"), "{}", result.said());
        }

        // gate_434_lab3.rs: no Runtime answers: nothing was asked, the hold stays.
        let mut early = unreleased(refused("runtime_not_running"), Value::Null);
        early["hold"].as_object_mut().expect("the hold").remove("release");
        let result = judge_release(Some(1), Some(&early));
        assert!(matches!(&result, ReleaseResult::StillHeld { global_left: false, unreleased, .. } if unreleased.is_empty()), "{result:?}");
        assert!(result.said().zh.contains("Runtime 没有回答"), "{}", result.said());
        // Not the Lab's own hold; its own released and another's pause of the same reason left.
        let result = judge_release(Some(1), Some(&json!({"outcome": refused("hold_not_owned")})));
        assert!(result.said().zh.contains("没有这一次按住"), "{}", result.said());
        let left = json!({
            "hold": {"reason": HOLD, "kept": false, "release": {"resumed": ["beta"], "left": ["alpha-1"]}},
            "outcome": refused("hold_not_owned")
        });
        let result = judge_release(Some(1), Some(&left));
        assert!(matches!(&result, ReleaseResult::StillHeld { unreleased, .. } if *unreleased == list(&["alpha-1"])), "{result:?}");
        assert!(result.said().zh.contains("不是它挂的"), "{}", result.said());
        let interrupted = json!({"outcome": envelope(INTERRUPTED, "fatal", json!({"install_operation_id": "op-8"}))});
        assert!(matches!(judge_release(Some(2), Some(&interrupted)), ReleaseResult::Interrupted { operation_id: Some(id), .. } if id == "op-8"));
    }

    #[test]
    fn an_operation_is_resumed_only_with_the_lock_free_and_op_status_naming_it() {
        assert_eq!(lock_free(&InstallState::Unfinished { kind: None }), Ok(()));
        assert_eq!(lock_free(&InstallState::Idle), Ok(()));
        assert!(lock_free(&InstallState::Working).is_err());
        let unread = lock_free(&InstallState::Unreadable("denied".to_owned())).expect_err("unread");
        assert!(unread.en.contains("denied"), "{unread}");

        let status = |unfinished: Option<&str>| InstallStatus {
            layout: "single".to_owned(),
            adopted: true,
            unfinished: unfinished.map(|id| Operation { operation_id: id.to_owned(), kind: "config_replace".to_owned(), result: None }),
            last_operations: Vec::new(),
        };
        assert_eq!(names_unfinished(&status(Some("op-9")), "op-9"), Ok(()));
        let other = names_unfinished(&status(Some("op-10")), "op-9").expect_err("another");
        assert!(other.zh.contains("op-10") && other.zh.contains("op-9"), "{other}");
        assert!(names_unfinished(&status(None), "op-9").is_err());
    }

    fn resumed_done() -> Value {
        let done = with_value(done(), "install_operation_id", json!("op-9"));
        linked(with_value(done.clone(), "operation", json!("install_resume")), "related", done)
    }

    fn ended(refusal: &str) -> Value {
        with_value(refused(refusal), "install_operation_id", json!("op-9"))
    }

    #[test]
    fn a_resumed_operation_is_finished_and_says_whether_its_hold_is_left() {
        let held = Ok(Some(HOLD.to_owned()));
        let finish = |code: i32, line: &Value| judge_finish(Some(code), Some(line), "op-9", &held);
        // The restart path: the journal's steps are done, the hold stays until it is released.
        let kept = json!({
            "operation_id": "op-9",
            "hold": {"reason": HOLD, "kept": true},
            "next": {"release_hold": ["release-hold", HOLD]},
            "outcome": resumed_done()
        });
        let result = finish(0, &kept);
        assert_eq!(
            result,
            FinishResult::Finished { unchecked: false, added: None, hold: HoldAfter::Left(HOLD.to_owned()), lab: lab_words(&kept) }
        );
        assert!(result.said().zh.contains("做完了") && result.said().zh.contains(HOLD), "{}", result.said());
        assert_eq!(result.hold().and_then(HoldAfter::reason), Some(HOLD));

        // gate_513_b1_2.rs, b12_t5: the hot path takes no hold; with no Runtime nothing is checked.
        let checked = json!({"post_check": {"verified": {"failed": []}}, "outcome": resumed_done()});
        let result = judge_finish(Some(0), Some(&checked), "op-9", &Ok(None));
        assert!(matches!(&result, FinishResult::Finished { unchecked: false, hold: HoldAfter::NotHeld, .. }), "{result:?}");
        let unchecked = json!({"next": {"up": ["up"], "undo": ["undo", "op-9"]}, "outcome": resumed_done()});
        let result = judge_finish(Some(0), Some(&unchecked), "op-9", &Ok(None));
        assert!(matches!(&result, FinishResult::Finished { unchecked: true, .. }), "{result:?}");
        assert!(result.said().zh.contains("没有核对过"), "{}", result.said());
        assert!(result.said().zh.starts_with("这次操作做完了。"), "{}", result.said());

        // The walk of 12-19 on an installation with no Runtime: the answer names no application, the
        // journal does; a finished add says which is in, and no other end does.
        let stopped = json!({"operation_id": "op-9", "backup": null, "outcome": resumed_done()});
        let named = judge_finish(Some(0), Some(&stopped), "op-9", &Ok(None)).naming(Some("alpha-3"));
        assert!(matches!(&named, FinishResult::Finished { added: Some(alias), .. } if alias == "alpha-3"), "{named:?}");
        assert!(named.said().zh.starts_with("添加做完了：新应用「alpha-3」已经写进配置。"), "{}", named.said());
        assert!(named.said().en.contains("\"alpha-3\" is in the configuration"), "{}", named.said());
        let back = finish(1, &json!({"outcome": ended("config_rolled_back")})).naming(Some("alpha-3"));
        assert!(!back.said().zh.contains("alpha-3"), "{}", back.said());

        // gate_515_start_rollback.rs, t2 and t7: the return goes on to its end, the hold handed back.
        let mut returned = json!({
            "rollback": {"config_restored": true, "runtime_running": true, "released": true},
            "hold": {"reason": HOLD, "kept": false},
            "outcome": ended("config_rolled_back")
        });
        let result = finish(1, &returned);
        assert!(
            matches!(&result, FinishResult::Returned { config_restored: Some(true), runtime_running: Some(true), hold: HoldAfter::NotHeld, .. }),
            "{result:?}"
        );
        assert!(result.said().zh.contains("收尾了") && result.said().zh.contains("退回原来的配置"), "{}", result.said());
        returned["hold"]["kept"] = json!(true);
        assert!(matches!(finish(1, &returned), FinishResult::Returned { hold: HoldAfter::Left(_), .. }));
        // Ended before and only wrapped up now: its end alone, so the journal names the hold.
        let wrapped = json!({"outcome": ended("config_rolled_back")});
        let result = finish(1, &wrapped);
        assert!(matches!(&result, FinishResult::Returned { hold: HoldAfter::Unsaid(Some(reason)), .. } if reason == HOLD), "{result:?}");
        let unread = judge_finish(Some(1), Some(&wrapped), "op-9", &Err(Said::new("读不出", "unread")));
        assert_eq!(unread.hold(), Some(&HoldAfter::Unsaid(None)));
    }

    #[test]
    fn a_resume_refused_is_told_from_an_operation_that_ended_refused() {
        let held = Ok(Some(HOLD.to_owned()));
        let finish = |code: i32, line: &Value| judge_finish(Some(code), Some(line), "op-9", &held);
        // The return's own start ended too: the operation is over, the Runtime stopped, the hold on.
        let over = json!({
            "hold": {"reason": HOLD, "kept": true},
            "next": {"start": ["up"], "release_hold": ["release-hold", HOLD]},
            "rollback": {"config_restored": true, "runtime_running": false, "released": false},
            "outcome": ended("runtime_start_failed")
        });
        let result = finish(1, &over);
        assert!(
            matches!(&result, FinishResult::Ended { refusal: Some(code), runtime_stopped: true, hold: HoldAfter::Left(_), .. } if code == "runtime_start_failed"),
            "{result:?}"
        );
        assert!(result.said().zh.contains("先启动 Runtime"), "{}", result.said());
        let unchecked = json!({"failed_checks": ["bindings"], "outcome": ended("post_check_failed")});
        let result = judge_finish(Some(1), Some(&unchecked), "op-9", &Ok(None));
        assert!(
            matches!(&result, FinishResult::Ended { failed_checks, hold: HoldAfter::NotHeld, .. } if *failed_checks == list(&["bindings"])),
            "{result:?}"
        );

        // gate_453_s3.rs, s3_fix1_resume_of_a_cold_commit_applies_the_stopped_rule: nothing moved.
        for refusal in ["owner_lock_held", "runtime_running"] {
            let result = finish(1, &json!({"outcome": refused(refusal)}));
            assert!(matches!(&result, FinishResult::NotResumed { refusal: Some(code), .. } if code == refusal), "{result:?}");
            assert!(result.said().zh.contains("等 Runtime 停下") && result.hold().is_none(), "{}", result.said());
        }
        // Another operation is the unfinished one: its id is not this one's.
        let other = with_value(refused("operation_unfinished"), "install_operation_id", json!("op-10"));
        assert!(matches!(finish(1, &json!({"outcome": other})), FinishResult::NotResumed { .. }));
        let usage = json!({"outcome": envelope(USAGE_INVALID, "error", json!({"argument": "--operation"}))});
        assert!(matches!(finish(1, &usage), FinishResult::NotResumed { refusal: None, .. }));

        // Stopped half-way again: with the return's members, the hold kept; without them, not said.
        let interrupted = envelope(INTERRUPTED, "fatal", json!({"install_operation_id": "op-9"}));
        let again = json!({
            "operation_id": "op-9",
            "rollback": {"config_restored": false, "runtime_running": false, "stopped_at": {"n": 9, "kind": "close"}},
            "hold": {"reason": HOLD, "kept": true},
            "next": {"resume": ["op", "resume", "op-9"]},
            "outcome": interrupted.clone()
        });
        assert!(matches!(finish(2, &again), FinishResult::Interrupted { hold: HoldAfter::Left(_), .. }));
        let bare = finish(2, &json!({"outcome": interrupted}));
        assert!(matches!(&bare, FinishResult::Interrupted { hold: HoldAfter::Unsaid(Some(_)), .. }), "{bare:?}");
        assert!(bare.said().zh.contains("又停在半路"), "{}", bare.said());
        assert!(matches!(finish(0, &json!({"outcome": refused("runtime_running")})), FinishResult::Unknown { .. }));
        assert!(matches!(judge_finish(Some(0), None, "op-9", &held), FinishResult::Unknown { lab: None, .. }));
    }

    // The add without a restart (`--hot-only`). The sample answers are of the shapes Runtime 70ec0553
    // writes (`crates/lab-rescue/src/install/instance_hot.rs:354-535, 700-724, 1143-1163`), as its
    // gate `crates/lab-rescue/src/install/gate_513_b1_2.rs` holds them, named at each.

    /// What every answer of an operation of `--hot-only` carries beside `members`
    /// (`instance_hot.rs:708-724`).
    fn hot_answer(id: &str, mut members: Value, outcome: Value) -> Value {
        members["operation_id"] = json!(id);
        members["hot_only"] = json!(true);
        members["runtime_restarted"] = json!(false);
        members["outcome"] = outcome;
        members
    }

    /// One request of it as the answer names it (`pause`, `apply`, `hand_back`): its ids and the
    /// Runtime's reply, `null` when none came.
    fn attempt(reply: Value) -> Value {
        json!({"request_id": "req-1", "correlation_id": "cor-1", "reply": reply})
    }

    fn applied_reply(kind: &str) -> Value {
        json!({"applied": {"terminal": {"event_id": "ev-1", "sequence": 4}, "change": {"dry_run": false, "kind": kind, "instance_alias": "alpha-3"}}})
    }

    fn change_refused(problem: &str) -> Value {
        envelope("instance_change_refused", "error", json!({"instance_change_problem": problem}))
    }

    /// b12_t1 (`gate_513_b1_2.rs:536-590`): the dry run and the apply, nothing else.
    fn hot_added() -> Value {
        let apply = attempt(applied_reply("add"));
        hot_answer(
            "op-7",
            json!({
                "apply": apply.clone(),
                "applied": true,
                "runtime_running": true,
                "backup": "actingd.config.json.prev-1",
                "added": {"alias": "alpha-3", "start_paused": true, "hot_only": true},
                "steps": [checked(), dry_run(), step("apply", top_done("op-7"), apply)]
            }),
            top_done("op-7"),
        )
    }

    #[test]
    fn an_add_without_a_restart_is_added_only_when_its_answer_says_so() {
        let line = hot_added();
        let result = judge_hot(Some(0), Some(&line), &sha(OLD), &sha(CANDIDATE));
        assert_eq!(
            result,
            AddResult::Added {
                route: Route::Hot,
                fell_back: false,
                paused: Paused::StartPaused,
                operation_id: Some("op-7".to_owned()),
                lab: lab_words(&line)
            }
        );
        let said = result.said().expect("said");
        assert!(said.zh.starts_with("加上了，不重启就生效") && said.en.starts_with("Added, in effect without a restart"), "{said}");
        assert!(result.in_configuration() && result.hold().is_none());
        // A done that does not say all of it is not known, whatever its steps show.
        for (member, value) in [("runtime_restarted", json!(true)), ("hot_only", json!(false)), ("applied", json!(false))] {
            let mut odd = hot_added();
            odd[member] = value;
            let result = judge_hot(Some(0), Some(&odd), &sha(OLD), &sha(CANDIDATE));
            assert!(matches!(&result, AddResult::Unknown { why, lab: Some(_) } if why.en.contains(member)), "{member}: {result:?}");
        }
        let mut silent = hot_added();
        silent.as_object_mut().expect("an answer").remove("runtime_restarted");
        assert!(matches!(judge_hot(Some(0), Some(&silent), &sha(OLD), &sha(CANDIDATE)), AddResult::Unknown { .. }));
        // The restart path's steps are never an add without a restart.
        let restarted = hot_answer(
            "op-8",
            json!({"runtime_running": true, "applied": true, "steps": [checked(), step("swap", done(), json!({}))]}),
            top_done("op-8"),
        );
        let result = judge_hot(Some(0), Some(&restarted), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&result, AddResult::Unknown { why, .. } if why.en.contains("an apply step that passed")), "{result:?}");
        // No line, or an exit that does not go with it: not known.
        assert!(matches!(judge_hot(Some(0), None, &sha(OLD), &sha(OLD)), AddResult::Unknown { lab: None, .. }));
        assert!(matches!(judge_hot(Some(1), Some(&line), &sha(OLD), &sha(CANDIDATE)), AddResult::Unknown { .. }));
    }

    #[test]
    fn an_add_says_the_new_application_is_paused_only_when_its_answer_says_start_paused() {
        let zh_paused = "先暂停着";
        // `added.start_paused: true`, as the journal's record the answer carries (Runtime 70ec0553
        // `crates/lab-rescue/src/install/instance_hot.rs:1143-1163`, gate_513_b1_2.rs b12_t1).
        let line = hot_added();
        assert_eq!(paused_of(&line), Paused::StartPaused);
        let result = judge_hot(Some(0), Some(&line), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&result, AddResult::Added { paused: Paused::StartPaused, .. }), "{result:?}");
        let said = result.said().expect("said");
        assert!(said.zh.contains("新应用先暂停着（instance.added），恢复后才开始调度"), "{said}");
        assert!(said.en.contains("is paused (instance.added) until it is resumed"), "{said}");
        // `false`: added all the same, said as the answer says it, never "paused".
        let mut unpaused = hot_added();
        unpaused["added"]["start_paused"] = json!(false);
        let result = judge_hot(Some(0), Some(&unpaused), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&result, AddResult::Added { paused: Paused::NotPaused, .. }), "{result:?}");
        let said = result.said().expect("said");
        assert!(said.zh.contains("start_paused: false") && !said.zh.contains(zh_paused), "{said}");
        assert!(said.en.contains("start_paused: false") && !said.en.contains("is paused"), "{said}");
        // Not said, or no `added` at all: said so, never "paused".
        for unsaid in ["start_paused", "added"] {
            let mut line = hot_added();
            let target = if unsaid == "added" { &mut line } else { &mut line["added"] };
            target.as_object_mut().expect("an object").remove(unsaid);
            assert_eq!(paused_of(&line), Paused::Unsaid, "{unsaid}");
            let said = judge_hot(Some(0), Some(&line), &sha(OLD), &sha(CANDIDATE)).said().expect("said");
            assert!(said.zh.contains("没有 added.start_paused") && !said.zh.contains(zh_paused), "{unsaid}: {said}");
        }
        // The stopped path's answer: the same rule, in its own words.
        let stopped = |added: Value| {
            json!({"runtime_running": false, "added": added, "steps": [checked(), step("swap", done(), json!({}))], "outcome": top_done("op-9")})
        };
        let said = judge(Some(0), Some(&stopped(json!({"alias": "alpha-3", "start_paused": true}))), &sha(OLD), &sha(CANDIDATE))
            .said()
            .expect("said");
        assert!(said.zh.contains("只改了配置文件") && said.zh.contains("下次启动后新应用先暂停着"), "{said}");
        let said = judge(Some(0), Some(&stopped(json!({"alias": "alpha-3"}))), &sha(OLD), &sha(CANDIDATE)).said().expect("said");
        assert!(said.zh.contains("只改了配置文件") && !said.zh.contains(zh_paused), "{said}");
        // The restart's way: its pause step that passed says it, with no `start_paused`.
        let restarted = json!({
            "runtime_running": true,
            "added": {"alias": "alpha-3"},
            "steps": [checked(), step("swap", done(), json!({})), step("pause_added", done(), json!({}))],
            "outcome": top_done("op-8")
        });
        assert_eq!(paused_of(&restarted), Paused::AfterStart);
        let result = judge(Some(0), Some(&restarted), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&result, AddResult::Added { route: Route::Restart, paused: Paused::AfterStart, .. }), "{result:?}");
        assert!(result.said().expect("said").zh.contains("挂上了暂停"));
        let mut refused_pause = restarted.clone();
        refused_pause["steps"][2]["outcome"] = refused("runtime_not_running");
        assert_eq!(paused_of(&refused_pause), Paused::Unsaid);
        assert!(Paused::StartPaused.held() && Paused::AfterStart.held());
        assert!(!Paused::NotPaused.held() && !Paused::Unsaid.held());
    }

    #[test]
    fn an_add_without_a_restart_refused_changes_nothing_and_names_no_way_that_restarts() {
        let words = |result: &AddResult| result.said().expect("a sentence");
        let no_restart_way = |said: &Said| {
            !said.zh.contains("config replace") && !said.en.contains("config replace") && !said.en.contains("restart's way")
        };
        // b12_t2 (`gate_513_b1_2.rs:669-716`): the dry run refused with a problem only a restart
        // answers, before anything is written: no `next`, nothing held.
        for problem in RESTART_PROBLEMS {
            let line = json!({"outcome": linked(refused("config_refused_by_target"), "caused_by", change_refused(problem))});
            let result = judge_hot(Some(1), Some(&line), &sha(OLD), &sha(OLD));
            let hot = HotRefusal {
                code: "config_refused_by_target".to_owned(),
                problem: Some(problem.to_owned()),
                unknown_request: false,
                aliases: Vec::new(),
            };
            assert_eq!(
                result,
                AddResult::NotAdded {
                    refusal: Some("config_refused_by_target".to_owned()),
                    runtime_stopped: false,
                    hold: None,
                    hot: Some(hot),
                    lab: lab_words(&line)
                }
            );
            let said = words(&result);
            assert!(said.zh.starts_with("没有加上，什么都没改") && said.zh.contains(problem) && said.zh.contains("不许重启"), "{said}");
            assert!(said.en.contains(problem) && said.en.contains("this request (--hot-only) allows none"), "{said}");
            assert!(no_restart_way(&said) && result.lab().expect("lab").next.is_empty(), "{said}");
        }
        // Not single, grouped, several: each in the contract's terms.
        let by = |problem: &str| {
            let line = json!({"outcome": linked(refused("config_refused_by_target"), "caused_by", change_refused(problem))});
            words(&judge_hot(Some(1), Some(&line), &sha(OLD), &sha(OLD)))
        };
        assert!(by("not_single_instance").zh.contains("不止差这一个应用"));
        assert!(by("unsupported_change").zh.contains("设备组") && by("unsupported_change").en.contains("device group"));
        let reach = with_value(change_refused("other_instances_affected"), "aliases", json!(["beta", "gamma"]));
        let several = json!({"outcome": linked(refused("config_refused_by_target"), "caused_by", reach)});
        let result = judge_hot(Some(1), Some(&several), &sha(OLD), &sha(OLD));
        assert!(matches!(&result, AddResult::NotAdded { hot: Some(hot), .. } if hot.aliases == list(&["beta", "gamma"])), "{result:?}");
        let said = words(&result);
        assert!(said.zh.contains("好几个应用：beta、gamma（other_instances_affected）") && !said.zh.contains("不许重启"), "{said}");
        assert!(said.en.contains("several applications: beta, gamma"), "{said}");
        // A Runtime that does not know the request, below runtime-client 21, or not this owner.
        let unknown = json!({"outcome": linked(refused("config_refused_by_target"), "caused_by", envelope(REQUEST_UNKNOWN, "error", json!({})))});
        let said = words(&judge_hot(Some(1), Some(&unknown), &sha(OLD), &sha(OLD)));
        assert!(said.zh.contains("runtime_operation_unsupported") && said.zh.contains("不许重启"), "{said}");
        let edge = json!({"outcome": with_value(refused("interface_edge"), "count", json!(1))});
        let said = words(&judge_hot(Some(1), Some(&edge), &sha(OLD), &sha(OLD)));
        assert!(said.zh.contains("（interface_edge）") && said.zh.contains("不许重启") && no_restart_way(&said), "{said}");
        for (code, zh) in [("runtime_not_running", "装好的那个身份"), ("config_base_changed", "别的应用"), ("instance_invalid", "不在设备组里")] {
            let line = json!({"outcome": refused(code)});
            let said = words(&judge_hot(Some(1), Some(&line), &sha(OLD), &sha(OTHER)));
            assert!(said.zh.contains(code) && said.zh.contains(zh) && !said.zh.contains("不许重启"), "{code}: {said}");
        }
        // b12_t4 (`gate_513_b1_2.rs:854-870`): the apply refused after the swap, the file put back
        // by the Lab, no `next`.
        let denied = attempt(json!({"denied": {"terminal": {"event_id": "ev-2", "sequence": 5}, "cause": change_refused("unsupported_change")}}));
        let outcome = with_value(
            linked(refused("config_refused_by_target"), "caused_by", change_refused("unsupported_change")),
            "install_operation_id",
            json!("op-8"),
        );
        let line = hot_answer(
            "op-8",
            json!({"apply": denied.clone(), "applied": false, "steps": [checked(), dry_run(), step("apply", outcome.clone(), denied)]}),
            outcome,
        );
        for after in [OLD, OTHER] {
            let result = judge_hot(Some(1), Some(&line), &sha(OLD), &sha(after));
            assert!(matches!(&result, AddResult::NotAdded { hot: Some(hot), .. } if hot.problem.as_deref() == Some("unsupported_change")), "{result:?}");
            assert!(!result.in_configuration());
        }
        // The file left as the candidate all the same: half-way, never "nothing changed".
        assert!(matches!(judge_hot(Some(1), Some(&line), &sha(OLD), &sha(CANDIDATE)), AddResult::Halfway { .. }));
        // The stopped path's reading of the same refusal keeps its words of before.
        assert!(matches!(judge(Some(1), Some(&line), &sha(OLD), &sha(OLD)), AddResult::NotAdded { hot: None, .. }));
    }

    #[test]
    fn an_unanswered_add_without_a_restart_is_interrupted_and_never_sent_again() {
        // b12_t5 (`gate_513_b1_2.rs:1040-1075`): the apply sent, no reply; `next` names `op resume`.
        let stopped = envelope(INTERRUPTED, "fatal", json!({"operation": "install_config_replace", "install_operation_id": "op-9"}));
        let lost = attempt(Value::Null);
        let line = hot_answer(
            "op-9",
            json!({
                "apply": lost.clone(),
                "next": {"resume": ["op", "resume", "op-9"]},
                "steps": [checked(), dry_run(), step("apply", stopped.clone(), lost)]
            }),
            linked(stopped.clone(), "related", envelope("shutdown_wait_timeout", "error", json!({}))),
        );
        let result = judge_hot(Some(2), Some(&line), &sha(OLD), &sha(CANDIDATE));
        assert_eq!(
            result,
            AddResult::Interrupted {
                operation_id: Some("op-9".to_owned()),
                resume: Some("op resume op-9".to_owned()),
                hot: true,
                lab: lab_words(&line)
            }
        );
        let said = result.said().expect("said");
        assert!(
            said.zh.contains("install_operation_interrupted")
                && said.zh.contains("编号 op-9")
                && said.zh.contains("op resume op-9")
                && said.zh.contains("不会再发一次")
                && said.zh.contains("「接着做完」"),
            "{said}"
        );
        assert!(said.en.contains("never sent again") && said.en.contains("op resume op-9") && said.en.contains("sends nothing again"), "{said}");
        assert!(!result.in_configuration() && result.hold().is_none());
        // b12_t7 (`gate_513_b1_2.rs:1321-1370`): the checks after the apply did not pass, kept
        // interrupted for `op resume` too.
        let unchecked = json!({
            "next": {"resume": ["op", "resume", "op-9"]},
            "outcome": linked(stopped.clone(), "caused_by", with_value(refused("post_check_failed"), "alias", json!("alpha-3")))
        });
        assert!(matches!(judge_hot(Some(2), Some(&unchecked), &sha(OLD), &sha(CANDIDATE)), AddResult::Interrupted { hot: true, .. }));
        // Without the form, it says the Lab gave none; the id is the answer's own member then too.
        let bare = hot_answer("op-9", json!({}), envelope(INTERRUPTED, "fatal", json!({})));
        let result = judge_hot(Some(2), Some(&bare), &sha(OLD), &sha(OLD));
        assert!(matches!(&result, AddResult::Interrupted { operation_id: Some(id), resume: None, .. } if id == "op-9"), "{result:?}");
        assert!(result.said().expect("said").zh.contains("没有给出接着做的命令"));
        // The stopped path's interruption names the Lab's words as well, with its sentence of before.
        let plain = judge(Some(2), Some(&line), &sha(OLD), &sha(CANDIDATE));
        assert!(matches!(&plain, AddResult::Interrupted { hot: false, resume: Some(_), .. }), "{plain:?}");
        let said = plain.said().expect("said");
        assert!(said.zh.contains("「接着做完」") && said.zh.contains("Lab 给的下一步是 op resume op-9"), "{said}");
    }

    // Undoing an add (slice E4), `instance remove --hot-only`. The sample answers are of the shapes
    // Runtime 70ec0553 writes, as its gate of the removal `crates/lab-rescue/src/install/
    // gate_513_b1_3b.rs` holds them, named at each.

    const TARGET: &str = "alpha-3";

    fn removal(outcome: Value) -> Value {
        with_value(outcome, "operation", json!("install_instance_remove"))
    }

    fn refused_removal(refusal: &str) -> Value {
        removal(refused(refusal))
    }

    fn removal_dry_run() -> Value {
        step("dry_run", removal(done()), json!({"kind": "remove", "instance_alias": TARGET}))
    }

    /// The removal's own pause (`instance.removing`) and its hand-back, each with its reply.
    fn own_pause() -> Value {
        attempt(json!({"paused": {"revision": 3}}))
    }

    fn handed_back() -> Value {
        attempt(json!({"returned": {"revision": 4}}))
    }

    #[test]
    fn the_undo_is_the_rows_words_with_hot_only_and_is_offered_only_for_an_add_that_ended_in_the_configuration() {
        assert_eq!(remove_words(TARGET).expect("words"), ["instance", "remove", TARGET, "--hot-only"]);
        assert!(remove_words("-x").is_err() && remove_words("").is_err());

        let lab = lab_words(&json!({"outcome": done()}));
        let added =
            AddResult::Added { route: Route::Hot, fell_back: false, paused: Paused::StartPaused, operation_id: None, lab: lab.clone() };
        let unchecked =
            AddResult::Unchecked { operation_id: None, failed_checks: Vec::new(), hold: None, new_unpaused: false, lab: lab.clone() };
        assert!(added.in_configuration() && unchecked.in_configuration());
        for result in [
            AddResult::Halfway { operation_id: None, hold: None, new_unpaused: false, lab: lab.clone() },
            AddResult::NotAdded { refusal: None, runtime_stopped: false, hold: None, hot: None, lab: lab.clone() },
            AddResult::RolledBack {
                operation_id: None,
                config_restored: Some(true),
                runtime_running: Some(true),
                released: Some(true),
                hold: None,
                lab: lab.clone(),
            },
            AddResult::Interrupted { operation_id: None, resume: None, hot: true, lab: lab.clone() },
            AddResult::Unknown { why: Said::new("没读到", "not read"), lab: None },
        ] {
            assert!(!result.in_configuration(), "{result:?}");
        }

        let not_run = RemoveRun::NotRun(Said::new("锁", "lock"));
        assert!(not_run.said().zh.starts_with("没有撤回") && not_run.lab().is_none(), "{}", not_run.said());
        let left = RemoveRun::LeftRunning { command: "instance remove".to_owned(), why: Said::new("超时", "timed out") };
        assert!(left.said().zh.contains("可能还在撤回") && left.lab().is_none(), "{}", left.said());
    }

    /// b13b_t1 (`gate_513_b1_3b.rs:437-518`): the dry run, the pause of the target alone, the apply;
    /// no hold, no next, `runtime_restarted: false`.
    fn hot_removed() -> Value {
        let mut top = with_value(removal(done()), "install_operation_id", json!("op-7"));
        top["values"]["installation_changed"] = json!(true);
        top["values"]["alias"] = json!(TARGET);
        let apply = attempt(applied_reply("remove"));
        hot_answer(
            "op-7",
            json!({
                "pause": own_pause(),
                "apply": apply.clone(),
                "applied": true,
                "runtime_running": true,
                "backup": "actingd.config.json.prev-1",
                "removed": {"alias": TARGET, "hot_only": true},
                "steps": [checked(), removal_dry_run(), step("pause", removal(done()), own_pause()), step("apply", top.clone(), apply)]
            }),
            top,
        )
    }

    #[test]
    fn an_undo_done_is_removed_only_when_its_answer_says_it_took_no_restart() {
        let line = hot_removed();
        let result = judge_remove(Some(0), Some(&line));
        assert_eq!(result, RemoveResult::Removed { operation_id: Some("op-7".to_owned()), lab: lab_words(&line) });
        let said = result.said(TARGET);
        assert!(said.zh.starts_with("撤回了，不重启就生效：「alpha-3」"), "{said}");
        assert!(said.en.contains("in effect without a restart") && said.en.contains("\"alpha-3\" is out of the configuration"), "{said}");
        let run = RemoveRun::Ran { alias: TARGET.to_owned(), command: "instance remove alpha-3 --hot-only".to_owned(), result };
        assert_eq!(run.said(), said);
        assert!(run.lab().is_some());
        // A done that does not say it took no restart is not taken for a removal.
        for (member, value) in [("runtime_restarted", json!(true)), ("hot_only", json!(false)), ("applied", json!(false))] {
            let mut odd = hot_removed();
            odd[member] = value;
            let result = judge_remove(Some(0), Some(&odd));
            assert!(matches!(&result, RemoveResult::Unknown { why, lab: Some(_) } if why.en.contains(member)), "{member}: {result:?}");
        }
        // Nor one that says a hold stays.
        let mut kept = hot_removed();
        kept["hold"] = json!({"reason": REMOVING_PAUSE_REASON, "kept": true});
        assert!(matches!(judge_remove(Some(0), Some(&kept)), RemoveResult::Unknown { lab: Some(_), .. }));
        // An exit code that does not go with the outcome, none, or no line: not known.
        assert!(matches!(judge_remove(Some(1), Some(&line)), RemoveResult::Unknown { lab: Some(_), .. }));
        assert!(matches!(judge_remove(Some(0), None), RemoveResult::Unknown { lab: None, .. }));
        let unknown = judge_remove(None, Some(&line));
        assert!(unknown.said(TARGET).zh.starts_with("不知道撤回了没有"), "{}", unknown.said(TARGET));
        // Failed some other way than a refusal: not known either.
        let failed = json!({"outcome": envelope("install_command_failed", "error", json!({}))});
        assert!(matches!(judge_remove(Some(1), Some(&failed)), RemoveResult::Unknown { lab: Some(_), .. }));
    }

    #[test]
    fn a_removal_only_a_restart_takes_is_refused_and_no_way_that_restarts_is_named() {
        // b13b_t2 to t4 and t5's "denied" (`gate_513_b1_3b.rs:384-425, 630-681`): the dry run refused
        // with a problem only a restart answers, before anything is held; no `next`.
        for problem in RESTART_PROBLEMS {
            let line = json!({"outcome": linked(refused_removal("config_refused_by_target"), "caused_by", change_refused(problem))});
            let result = judge_remove(Some(1), Some(&line));
            assert_eq!(
                result,
                RemoveResult::Refused {
                    refusal: HotRefusal {
                        code: "config_refused_by_target".to_owned(),
                        problem: Some(problem.to_owned()),
                        unknown_request: false,
                        aliases: Vec::new(),
                    },
                    hold: RemoveHold::Unsaid,
                    selfcheck_failed: false,
                    lab: lab_words(&line),
                },
                "{problem}"
            );
            let said = result.said(TARGET);
            assert!(said.zh.starts_with("没有撤回，什么都没改") && said.zh.contains(problem) && said.zh.contains("不许重启"), "{said}");
            assert!(said.en.contains(problem) && said.en.contains("this request (--hot-only) allows none"), "{said}");
            assert!(!said.zh.contains("config replace") && !said.en.contains("config replace") && !said.en.contains("restart's way"), "{said}");
            assert!(result.lab().expect("the Lab's words").next.is_empty());
        }
        // b13b_t5's "group" (`gate_513_b1_3b.rs:645-681`): an emulator in a device group is no
        // emulator the removal takes, refused before the dry run.
        let grouped = json!({"outcome": with_value(refused_removal("instance_invalid"), "alias", json!(TARGET))});
        let said = judge_remove(Some(1), Some(&grouped)).said(TARGET);
        assert!(said.zh.contains("不在设备组里") && said.zh.contains("（instance_invalid）") && !said.zh.contains("不许重启"), "{said}");
        assert!(said.en.contains("no device group"), "{said}");
        // Several applications reached: their aliases as the Runtime names them.
        let reach = with_value(change_refused("other_instances_affected"), "aliases", json!(["beta", "gamma"]));
        let several = json!({"outcome": linked(refused_removal("config_refused_by_target"), "caused_by", reach)});
        let result = judge_remove(Some(1), Some(&several));
        assert!(matches!(&result, RemoveResult::Refused { refusal, .. } if refusal.aliases == list(&["beta", "gamma"])), "{result:?}");
        assert!(result.said(TARGET).en.contains("several applications: beta, gamma (other_instances_affected)"), "{}", result.said(TARGET));
        // b13b_t5 (`gate_513_b1_3b.rs:682-700`): a Runtime that does not know the request.
        let unknown = envelope(REQUEST_UNKNOWN, "error", json!({}));
        let line = json!({"outcome": linked(refused_removal("config_refused_by_target"), "caused_by", unknown)});
        let result = judge_remove(Some(1), Some(&line));
        assert!(matches!(&result, RemoveResult::Refused { refusal, .. } if refusal.unknown_request && refusal.problem.is_none()), "{result:?}");
        let said = result.said(TARGET);
        assert!(said.zh.contains(REQUEST_UNKNOWN) && said.zh.contains("不许重启"), "{said}");
    }

    #[test]
    fn a_removal_refused_before_anything_is_held_says_its_code_in_the_contracts_words() {
        // b13b_t5 (`gate_513_b1_3b.rs:645-681`: offline, old, handset or group, identity), b13b_t15
        // and the guard's own refusals (`instance_hot.rs:153-206, 322-324, 1050-1088`).
        let cases = [
            ("runtime_not_running", "装好的那个身份", "installed owner", false),
            ("interface_edge", "不支持不重启", "without a restart", true),
            ("instance_invalid", "不在设备组里", "no device group", false),
            ("config_base_changed", "别的应用", "another application", false),
            ("hold_not_owned", "不是这次操作自己的", "not this operation's own", false),
            ("processes_unreadable", "认不准", "cannot be told for sure", false),
            ("operation_unfinished", "没收尾", "not finished", false),
            ("writer_lock_failed", "写锁", "writer lock", false),
            ("runtime_stop_failed", "停下来", "go quiet", false),
            ("guard_failed", "这一关", "guard", false),
        ];
        for (code, zh, en, restart) in cases {
            let line = json!({"outcome": with_value(refused_removal(code), "alias", json!(TARGET))});
            let result = judge_remove(Some(1), Some(&line));
            assert!(matches!(&result, RemoveResult::Refused { refusal, hold: RemoveHold::Unsaid, .. } if refusal.code == code), "{result:?}");
            let said = result.said(TARGET);
            assert!(said.zh.starts_with("没有撤回，什么都没改") && said.zh.contains(code) && said.zh.contains(zh), "{said}");
            assert!(said.en.starts_with("Not undone, nothing changed") && said.en.contains(code) && said.en.contains(en), "{said}");
            assert_eq!(said.zh.contains("不许重启"), restart, "{code}: {said}");
        }
        // A refusal the console has no words of its own for: its code all the same.
        let said = judge_remove(Some(1), Some(&json!({"outcome": refused_removal("something_new")}))).said(TARGET);
        assert!(said.zh.contains("（something_new）") && said.en.contains("(something_new)"), "{said}");
        // A line the Lab could not use: refused, by its top code.
        let usage = json!({"outcome": envelope(USAGE_INVALID, "error", json!({"argument": "<alias>"}))});
        let result = judge_remove(Some(1), Some(&usage));
        assert!(matches!(&result, RemoveResult::Refused { refusal, .. } if refusal.code == USAGE_INVALID), "{result:?}");
    }

    #[test]
    fn a_removal_not_taken_hands_its_own_pause_back_and_says_a_self_check_that_failed() {
        // b13b_t6 (`gate_513_b1_3b.rs:760-793`): the apply refused instance_not_quiet, the file put
        // back, the removal's own pause handed back.
        let denied = attempt(json!({"denied": {"terminal": {"event_id": "ev-2", "sequence": 5}, "cause": change_refused("instance_not_quiet")}}));
        let outcome = with_value(
            linked(refused_removal("config_refused_by_target"), "caused_by", change_refused("instance_not_quiet")),
            "install_operation_id",
            json!("op-8"),
        );
        let line = hot_answer(
            "op-8",
            json!({
                "pause": own_pause(),
                "hand_back": handed_back(),
                "apply": denied.clone(),
                "applied": false,
                "steps": [checked(), removal_dry_run(), step("pause", removal(done()), own_pause()), step("apply", outcome.clone(), denied)]
            }),
            outcome,
        );
        let result = judge_remove(Some(1), Some(&line));
        assert!(
            matches!(&result, RemoveResult::Refused { refusal, hold: RemoveHold::HandedBack, selfcheck_failed: false, .. }
                if refusal.problem.as_deref() == Some("instance_not_quiet")),
            "{result:?}"
        );
        let said = result.said(TARGET);
        assert!(said.zh.contains("（instance_not_quiet）") && said.zh.contains("已经交还") && !said.zh.contains("不许重启"), "{said}");
        assert!(said.en.contains("(instance_not_quiet)") && said.en.contains("handed back"), "{said}");
        // The self-check after the hand-back did not pass: said, the pause handed back all the same.
        let mut checked_back = line.clone();
        checked_back["failed_checks"] = json!(["selfcheck"]);
        let result = judge_remove(Some(1), Some(&checked_back));
        assert!(matches!(&result, RemoveResult::Refused { hold: RemoveHold::HandedBack, selfcheck_failed: true, .. }), "{result:?}");
        assert!(result.said(TARGET).zh.contains("自检没有通过（selfcheck）"), "{}", result.said(TARGET));
        // A pause of its own with no hand-back said: it stays.
        let mut kept = line.clone();
        kept.as_object_mut().expect("an answer").remove("hand_back");
        let result = judge_remove(Some(1), Some(&kept));
        assert!(matches!(&result, RemoveResult::Refused { hold: RemoveHold::Kept(reason), .. } if reason == REMOVING_PAUSE_REASON), "{result:?}");
        assert!(result.said(TARGET).zh.contains("暂停还在（instance.removing）"), "{}", result.said(TARGET));
        // Another refusal of the Runtime's: its code and its problem.
        let mut other = line.clone();
        other["outcome"] = linked(refused_removal("config_refused_by_target"), "caused_by", change_refused("candidate_invalid"));
        let said = judge_remove(Some(1), Some(&other)).said(TARGET);
        assert!(said.zh.contains("config_refused_by_target，candidate_invalid"), "{said}");
    }

    #[test]
    fn a_removal_not_checked_or_interrupted_names_op_resume_and_sends_nothing_again() {
        // The checks after the apply did not pass, the new file kept, as the Lab may answer it.
        let mut outcome = with_value(refused_removal("post_check_failed"), "install_operation_id", json!("op-7"));
        outcome["values"]["alias"] = json!(TARGET);
        outcome["values"]["count"] = json!(1);
        let line = json!({
            "failed_checks": ["pauses"],
            "steps": [checked(), removal_dry_run(), step("apply", refused_removal("post_check_failed"), json!({}))],
            "outcome": outcome
        });
        let result = judge_remove(Some(1), Some(&line));
        assert_eq!(
            result,
            RemoveResult::Unchecked { operation_id: Some("op-7".to_owned()), failed_checks: list(&["pauses"]), lab: lab_words(&line) }
        );
        let said = result.said(TARGET);
        assert!(said.zh.contains("（post_check_failed）") && said.zh.contains("pauses（") && said.zh.contains("新配置留着"), "{said}");
        assert!(said.en.contains("Not passed: pauses ("), "{said}");

        // b13b_t7 (`gate_513_b1_3b.rs:917-1005`): the pause and the apply sent, no reply to the
        // apply; `next` names `op resume` and every recovery answers it again, nothing resent.
        let stopped = envelope(INTERRUPTED, "fatal", json!({"operation": "install_config_replace", "install_operation_id": "op-9"}));
        let lost = attempt(Value::Null);
        let interrupted = hot_answer(
            "op-9",
            json!({
                "pause": own_pause(),
                "apply": lost.clone(),
                "next": {"resume": ["op", "resume", "op-9"]},
                "steps": [checked(), removal_dry_run(), step("pause", removal(done()), own_pause()), step("apply", stopped.clone(), lost)]
            }),
            linked(stopped.clone(), "related", envelope("shutdown_wait_timeout", "error", json!({}))),
        );
        let result = judge_remove(Some(2), Some(&interrupted));
        assert!(
            matches!(&result, RemoveResult::Interrupted { operation_id: Some(id), resume: Some(words), .. }
                if id == "op-9" && words == "op resume op-9"),
            "{result:?}"
        );
        let said = result.said(TARGET);
        assert!(
            said.zh.contains("install_operation_interrupted")
                && said.zh.contains("op resume op-9")
                && said.zh.contains("不会再发一次")
                && said.zh.contains("监控台不会自己去做"),
            "{said}"
        );
        assert!(
            said.en.contains("op resume op-9") && said.en.contains("never sent again") && said.en.contains("does not take it by itself"),
            "{said}"
        );
        // Without the form, it says the Lab gave none; the id is the answer's own member then too.
        let mut bare = hot_answer("op-9", json!({}), envelope(INTERRUPTED, "fatal", json!({})));
        let result = judge_remove(Some(2), Some(&bare));
        assert!(matches!(&result, RemoveResult::Interrupted { operation_id: Some(id), resume: None, .. } if id == "op-9"), "{result:?}");
        assert!(result.said(TARGET).zh.contains("没有给出接着做的命令"), "{}", result.said(TARGET));
        bare.as_object_mut().expect("an answer").remove("operation_id");
        assert!(matches!(judge_remove(Some(2), Some(&bare)), RemoveResult::Interrupted { operation_id: None, .. }));
    }
}
