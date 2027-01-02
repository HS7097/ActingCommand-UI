// SPDX-License-Identifier: GPL-3.0-only
//! What the workbench reads from the running Runtime (UI-3b): a [`ReadLane`] per
//! reading thread, and read results that carry no wire type, so `acui-app` needs
//! no Runtime crate.
//!
//! A lane follows the Runtime across restarts: it connects when it has no
//! connection, lets the connection go after a fatal failure and connects anew on
//! its next read, whatever owner epoch it then reaches. This is why it does not
//! reuse `Rebuilding`, which refuses another epoch since a session's pins were
//! stated by the first one. Every read states its epoch; dropping a read of an
//! epoch that is gone is the caller's. Every connection here, a lane's as a person's,
//! is made through `runtime_connection`: in root mode a Runtime that is not the
//! installation folder's is not connected to at all ([`LiveRead::NotThisRoot`]).
//!
//! Lanes ask only what is answered from memory or takes no ledger record:
//! `Status`, `ScheduleExplanation` of every instance without its candidate rows and, for an
//! account's task list (UI-3f1), of that one instance with them ([`ReadLane::read_tasks`]),
//! `RuntimeFactSnapshot` and `StartReport`; and for that list's switches (UI-3f2), that one
//! instance's `PackScheduleView` ([`ReadLane::read_packs`]), answered from memory once the
//! Runtime has brought its fact store up to the ledger under the fact write gate, a read of the
//! ledger's newest records on its writer's thread that is nearly always empty; and for that
//! account's goals (Workflow #455, #463 V3), its `GoalView` ([`ReadLane::read_goals`]), which
//! records nothing and is computed under the policy's locks and the same gate, and right after it
//! the part `records` of its `GoalPageView` (Workflow #455 RR4b, [`goal_records`]), likewise
//! answered from memory and the fact store under those locks. The picture's lane
//! ([`preview::PreviewLane`], UI-3c) is the one exception: it reads ledger pages, which take no
//! record either but are read from the ledger, and frames' material, whose read takes no record
//! when it succeeds or
//! finds the file gone, and one for any other failure. How often is the caller's, too: a lane keeps
//! no clock, and asks again by itself in one case only, a read on a connection that turns
//! out to have ended (`ReadLane::asked_once_more`; the picture lane's pages likewise).
//!
//! The configuration's key table, the console's tiers of its keys and the performance
//! presets are the Runtime's, read through its crate and only here: which preset is in
//! effect and which settings the console shows are its functions, and what comes out of
//! this file names neither a key nor a wire type, but for the key a refusal named, that
//! of a setting this file has no name for and those a start report names, all for the
//! log.
//!
//! Left out on purpose: `player_hold` and `control` (the hold's read face is
//! UI-3d's); a fence's recheck counts. An activity's `request_id` is kept, as the run's
//! identity that a stop of it names and nothing outside this crate reads
//! ([`ActivityFact::run`], [`stop::stop_run`], UI-3e2).
//! `emulator_state` is a condition of the picture's refresh and of the device's buttons, whose
//! reason says when it was seen, and never shown as what holds now
//! ([`InstanceLive::emulator_off`], [`InstanceLive::emulator_on`]; UI-3c-2, UI-3e1-a). The
//! Runtime reads it at discovery, at an emulator's control and, while its emulator watch is on,
//! at the watch's poll of a discovery-bound instance, a minute apart by default (EMU-W R2), and
//! `off` may be the idle action's doing: a reading may be a minute old, or older. What the
//! device's buttons are drawn for is the status's too: whether an instance drives a device of
//! its own, and which of its emulator's controls its capability profile has available
//! ([`InstanceLive::physical`], [`InstanceLive::emulator_controls`]).
//!
//! The writes here are a person's global pause ([`pause_global`]), a person's pause of one
//! account ([`pause_account`]) and a person's change
//! of settings ([`configure`]), in the picture's file a person's refresh of the picture
//! ([`preview::observe_frame`]), and in the device's a person's operation of a device: its
//! reconnect and self-check, its emulator's control, its game's launch and restart
//! ([`device::operate`], UI-3e1-a), in the stop's a person's stop of one run of an account
//! ([`stop::stop_run`], UI-3e2), and in the pack's a person's switch of one task package of an
//! account, on or off ([`pack::edit`], UI-3f2), and a person's "close this task" of a run the
//! scheduler dispatched, which reads the account's view, writes the switch's off of the run's
//! package and then stops the run, all on one connection ([`pack::close_then_stop`], UI-3e2b),
//! and in the goals' a person's set or clear of one value of an account's goal page by its name
//! ([`goals::edit`], Workflow #455 G2).
//! Like the conditional resume beside them (`resume_paused`) each goes out once on a fresh
//! person's connection, and never again by itself, whatever comes back, with two exceptions: a
//! stop that answered that the run still stops, or whose answer is not known, is asked once more,
//! on another fresh connection, once a `Status` shows the run gone, so that its reset's result is
//! read (the console's `stop`, not this crate, decides when); and a switch, a close or a goal's
//! write the Runtime refused `fact_observation_not_newer`, which its contract says to send again,
//! is sent once more at once on the same connection.
//!
//! An instance's touch and capture backends (HS-U, Runtime 0.12.39's #402 HS-2) are settings
//! too, but not rows of the page's tiers: [`backends`] reads them as each device instance's
//! group, out of the same snapshot, and spells the one change of them, which switches that
//! device before the Runtime answers.
//!
//! An account's automatic rules (UI-3e1-b), its quiet times, its idle action and its emulator's
//! start, are rows of the page's tiers that the main page changes: [`rules`] reads them out of the
//! same snapshot, a blackout list's entries through the Runtime's own parser (BX-1, 0.12.39), and
//! spells their changes, a list's in the shape that parser reads. How long it has no task before
//! it rests at home (Workflow #526) is one more, read and checked by [`rest_gap`].
//!
//! What a ledger record of a pause's life says (Runtime 0.12.74, #480 PG-2d) is read here too,
//! as what a pause's receipt says is ([`pause_moment`], beside `pause_answer`); and so is what the
//! Runtime's records of an unavailable instance's probes and of an instance's facts nearing their
//! bound say (Runtime 0.12.76, #489 AVAIL-1 and #498), and of an entry-blocked instance (0.12.77,
//! #490 ENTRY-A; [`runtime_notice`]), which of a live view's two records a row is (`ledger`
//! 20, [`live_view_record`]), and what the ledger records of its own background check (`ledger`
//! 21, [`ledger_check_record`]). All are for the ledger
//! window, which finds such records in its own pages: no lane reads them, and nothing on the
//! workbench shows them.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::Spelling;
use acui_rows::{code, EventActor, EventSource};
use actingcommand_contract::outcome::{Detail, Outcome};
use actingcommand_contract::{
    config_parameters_fact_key, is_instance_backend_key, ConfigParameter, ConfigParameterSource,
    ConfigSettingChange, EmulatorCapability, EmulatorRunningState, EventType,
    ExecutionBackendProvenance, FactScalar, FactValue, InstanceActivity, InstanceActivityKind,
    InstanceId, InstancePauseStage, OwnerEpoch, PauseObstacle, ProjectedEvent, ProjectionPayload,
    PublicEventPayload, RequestId, RuntimeControlPlaneStatus,
    RuntimeErrorCode, RuntimeFactRecord, RuntimeFactScope, RuntimeFactSnapshot,
    RuntimeInstanceStatus, RuntimeReceipt, RuntimeReceiptState, RuntimeResult,
    RuntimeScheduleExplanation, RuntimeStartReport, ScheduleCandidateEligibility,
    ScheduleDispatchState, ScheduleExplanationInstance, SchedulePausedTasks, SchedulingPauseMode,
    SchedulingPauseReason, SchedulingPauseScope, CONFIG_OVERRIDES_FACT_KEY,
    CONFIG_PARAMETERS_FACT_PREFIX,
    LEDGER_WRITER_REPLY_WAIT_MS, MIN_SCHEDULING_PAUSE_DRAIN_TIMEOUT_MS,
};
use actingcommand_runtime_client::{
    RuntimeChannel, RuntimeClient, RuntimeClientConfig, RuntimeClientError,
};
use actingcommand_runtime_config::adb_gate::{
    ALLOW as GATE_ALLOW, CHECK_DEVICE_REGISTRATION as GATE_CHECK_REGISTRATION,
    MODE as GATE_MODE, SERVER_PORT as GATE_SERVER_PORT,
};
use actingcommand_runtime_config::emulator_host::NEXT_START as HOST_NEXT_START;
use actingcommand_runtime_config::frame_retention::EVIDENCE_MAX_AGE_DAYS;
use actingcommand_runtime_config::host::{PROCESS_IO_PRIORITY, PROCESS_MEMORY_PRIORITY};
use actingcommand_runtime_config::lab_module::{AUTHORING, DEBUGGING};
use actingcommand_runtime_config::performance::presets::{self, CurrentMember, PresetTable};
use actingcommand_runtime_config::performance::{self, pacing};
use actingcommand_runtime_config::{
    find_row, idle, instance_key, scalar_json, scheduling, ui_tier, AutoGaps, ConfigCode,
    ConfigValueProblem, IdleAction, KeyName, ProcessPriorityLevel, UiTier, ValueType,
    CAPTURE_BACKEND, START_EMULATOR, TOUCH_BACKEND, UI_TIERS,
};

use super::{
    global_pause_fact, instance_pause_fact, pause_stage, runtime_connection, ClientFailure,
    NoConnection, OnlineSource, PauseFact, PauseStage, RESUME_RECONNECT_DEFERRED,
    RESUME_WITHOUT_BACKEND, RESUME_WITHOUT_RECONNECT, RUNTIME_RESULT_UNEXPECTED,
};

/// The adb gate the Runtime keeps (Runtime 0.12.197): how it stands and whom it refused, out of the
/// settings' fact snapshot, and the changes of its two settings an instruction takes.
pub mod adb_gate;
pub mod backends;
pub mod device;
pub mod goal_records;
pub mod goals;
pub mod groups;
pub mod inventory;
/// #524 509y: the answers of the root's Lab the console asks for task names and the watchdog.
pub mod lab_answers;
/// The records the ledger writes of its own background check (Runtime 0.12.196, `ledger` 21), for
/// the ledger window.
pub mod ledger_check_record;
pub mod lift;
/// The two records of a live view of a device (Runtime live view S5, `ledger` 20), for the ledger
/// window.
pub mod live_view_record;
pub mod matrix;
pub mod pack;
pub mod preview;
pub mod rest_gap;
pub mod rest_member;
pub mod rules;
/// Workflow #526 standby read (Runtime 0.12.205, `runtime-client` 53): how each application's
/// standby stands, as the `Status` of a Runtime that declares the revision answers it, read-only.
pub mod standby_state;
pub mod stop;
pub mod takeover;

/// The reason this console's "pause all" gives, a free name of the pause, no outcome
/// code. A pause of this reason is one a person pressed here, so lifting it asks for
/// no second press.
pub const CONSOLE_PAUSE_ALL: &str = "console_pause_all";

/// The reason the setup wizard (acsetup) gives the global pause it sets right after a new
/// installation's first start, so that a person looks over every account before anything is
/// played. Another tool's pause like any other, lifted with "put all on duty" and its
/// confirmation; only the words for it are its own.
pub const SETUP_FIRST_START: &str = "first-start";

/// The reason this console's "pause this account" gives, a pause of one instance's scope
/// ([`pause_account`]), likewise a free name and no outcome code, and likewise lifted on the
/// account's card with one press. As a name the Runtime takes it is 21 bytes of `[a-z_]`.
pub const CONSOLE_PAUSE_ACCOUNT: &str = "console_pause_account";

/// The reason of the pause that holds a newly added instance until a person has looked it over
/// and resumes it, the contract's own (Runtime 945727d4
/// `crates/actingcommand-contract/src/runtime.rs:2477`): the Runtime's first start that sees an
/// `instances[]` entry declaring `start_paused` holds that instance with it
/// (`crates/runtime-host/src/host/start_pause.rs:3-9, 110-119`), and the Lab's `instance add`
/// pauses the instance it has just added with it (`crates/lab-rescue/src/rescue.rs:1739-1823`).
/// Another tool's pause like any other in who lifts it and where; only the words for it are its
/// own.
pub use actingcommand_contract::INSTANCE_ADDED_PAUSE_REASON;

/// The reason of the pause of an instance whose device was changed (Runtime 0.12.117 on, Workflow
/// #479 INST-H; e40c7a78 `crates/lab-rescue/src/install/instance_device.rs:70-72`,
/// `contracts/install-cli.md:1104-1107`): after the Runtime's start the Lab's `instance device`
/// leaves the instance paused with it until a person resumes it, as an added instance is with
/// [`INSTANCE_ADDED_PAUSE_REASON`]. The Runtime keeps the name to its own crate, so it is spelt
/// here. Another tool's pause in who lifts it and where; only the words for it are its own.
pub const INSTANCE_DEVICE_CHANGED_PAUSE_REASON: &str = "instance.device_changed";

/// A pause after hand-back can also cover companion applications. A reason
/// alone does not establish it: see the opt-in deadline read in [`takeover`]
/// and Runtime 676d868a, `contracts/scheduling-pause.md:1033-1056,1310-1335`.
pub use actingcommand_contract::TAKEOVER_RUNNING_OUT_PAUSE_REASON;

/// Whether `reason` is a name the Runtime takes as a pause's reason, by the contract's own
/// check (`SchedulingPauseReason::new`: 1 to 64 bytes of `[a-z0-9_.-]`). The console's
/// settings name reasons it offers no resume for, and one no pause can carry names none.
pub fn pause_reason_valid(reason: &str) -> bool {
    SchedulingPauseReason::new(reason).is_ok()
}

/// The prefix of the reason the Lab's `record start` gives the pause it sets on the instance it
/// records (Runtime 0.12.64, #463 S1-7; Runtime `crates/lab/src/recording/hold.rs`, `reason_for`),
/// followed by the start of the recording that set it, in Unix milliseconds, in decimal. The
/// recording's end (`record stop`, `record archive`) lifts the pause of exactly that reason.
const LAB_RECORD_PREFIX: &str = "lab-record-";

/// The milliseconds of a reason of exactly that shape, the prefix and then digits only, that fit an
/// `i64`, as the clock an age is told by does (`acui_rows::seconds_since`): when the recording
/// took the pause. Any other reason, another `lab-` one among them, has none.
pub fn lab_record_started(reason: &str) -> Option<u64> {
    let ms = reason.strip_prefix(LAB_RECORD_PREFIX)?;
    // `parse` alone would take a leading `+`.
    if !ms.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    ms.parse::<u64>().ok().filter(|ms| i64::try_from(*ms).is_ok())
}

/// The client's own spelling of the pause's operation
/// (`ContractLocation::PauseScheduling`).
const PAUSE_SCHEDULING: &str = "pause_scheduling";

/// The pacing mode's words, for what they are said in (`SettingValue::Word`).
pub const MODE_OBSERVE: &str = pacing::OBSERVE;
pub const MODE_PACE: &str = pacing::PACE;
pub const MODE_FULL: &str = pacing::FULL;

/// The words of an instance's idle action (`idle.action`), for what they are said in
/// (`ShownValue::Word`).
pub const IDLE_NONE: &str = IdleAction::None.as_str();
pub const IDLE_CLOSE_APP: &str = IdleAction::CloseApp.as_str();
pub const IDLE_STOP_EMULATOR: &str = IdleAction::StopEmulator.as_str();
/// IDLE-2's `auto`: only its word, which the thresholds it is built with here do not change.
pub const IDLE_AUTO: &str =
    IdleAction::Auto(AutoGaps { return_home_min_gap_ms: 0, stop_emulator_min_gap_ms: 0 }).as_str();
/// Workflow #526 A1's `return_home`, likewise only its word.
pub const IDLE_RETURN_HOME: &str = IdleAction::ReturnHome(0).as_str();

/// The words of the Runtime process's two priorities (`host.*`), likewise.
pub const PRIORITY_NORMAL: &str = ProcessPriorityLevel::Normal.token();
pub const PRIORITY_LOW: &str = ProcessPriorityLevel::Low.token();

/// The MuMu root actingd discovers the emulator from: a key of the console's tiers, whose
/// spelling the crate keeps to itself (a key of the start-up assembly).
const MUMU_ROOT: &str = "mumu_root";

/// A row of `config.parameters` names its key here.
const ROW_KEY: &str = "key";

/// The two values of a schedule explanation's reason that choose its words too: why a
/// `benefit_unknown` candidate's benefit is unknown, and why a `pool_line_held` one is held.
const BENEFIT_GAP: &str = "benefit_gap";
const POOL_LINE_HOLD: &str = "pool_line_hold";
/// #524 509y: the reason of a task a failure holds paused, and its value saying why (Workflow #469
/// V0, Runtime 0.12.62; `contracts/policy-suspension.md` 1248-1256 at 5a14adc3, whose `ac_schedule`
/// rows show the outcome with its values).
const POLICY_TASK_PAUSED: &str = "policy_task_paused";
const PAUSE_CAUSE: &str = "pause_cause";

/// MAINT-HOLD (Runtime 0.12.153; `contracts/scheduling-blackout.md`, "The maintenance deferral"):
/// the reason every candidate of an instance waits with while runs on it met a maintenance page
/// lately, its values `count` (how many runs in a row met one) and `next_eligible_unix_ms` (when
/// the wait ends, which a candidate the round held before asking its eligibility has as its
/// reason's only: its decision names no wake; runtime-host `maintenance.rs` 16-25 at faffa4e4).
const MAINTENANCE_PENDING: &str = "maintenance_pending";
const MAINTENANCE_COUNT: &str = "count";
const NEXT_ELIGIBLE: &str = "next_eligible_unix_ms";

/// What a reason of the maintenance deferral says beside its code, each when it says it: how many
/// runs in a row met a maintenance page (the Runtime's backoff, which the console reads and does
/// not show), and when the wait ends, in unix ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MaintenanceWait {
    pub count: Option<u64>,
    pub until: Option<u64>,
}

/// `why`'s maintenance deferral, when it is one (#524 509n); none for any other reason.
pub fn maintenance_wait(why: &Outcome) -> Option<MaintenanceWait> {
    if why.code().as_str() != MAINTENANCE_PENDING {
        return None;
    }
    let number = |key| why.value(key).and_then(|value| value.as_u64());
    Some(MaintenanceWait { count: number(MAINTENANCE_COUNT), until: number(NEXT_ELIGIBLE) })
}

/// One reading thread's connection: actor `ui`, source `ui`, channel `ui`, at its
/// own io timeout. The client holds its lock for a whole exchange and latches the
/// connection on a timeout, so a read that must not wait for a slow one needs a
/// lane of its own. Made through `runtime_connection`, as every connection is: in
/// root mode a Runtime not taken for the installation folder's is not connected to,
/// and nothing is read.
pub struct ReadLane {
    root: PathBuf,
    io: Duration,
    client: Option<RuntimeClient>,
    /// Workflow #455 RR4b: the owner epoch whose Runtime said it has no `GoalPageView`, and the
    /// code it said so by; in it the records are not asked for again
    /// (`contracts/runtime-interface.md` 890-893 at aa6765dd).
    records_unsupported: Option<(String, &'static str)>,
    /// #524 509k: the server each instance is bound to, as read so far ([`ServerCache`]).
    servers: ServerCache,
    /// #524 509l: the part `items` last read, by what it was read for ([`ItemsCache`]).
    items: Option<ItemsCache>,
    /// #524 509r2: what the resource readings' lane read last of each account's `GoalView`
    /// ([`inventory::NamesHeld`]).
    names: BTreeMap<String, inventory::NamesHeld>,
    /// #524 509v: the owner epoch whose Runtime said it has no `PoolView`: not asked again in it;
    /// when each application's was last asked, and when the last was, of any
    /// (`inventory::pool_turn`).
    pools_unsupported: Option<String>,
    pools_asked: BTreeMap<String, std::time::Instant>,
    pools_last: Option<std::time::Instant>,
    /// Workflow #522 BOOK-B5-1: whether the `PoolView`s ask for the book (`with_book`), judged
    /// once per owner epoch: the manifest beside the Runtime's programs declares `runtime-client`
    /// 39 or later, and the Runtime of that epoch did not end the connection on it
    /// (`inventory::BOOK_REVISION`).
    pools_book: Option<(String, bool)>,
    /// Workflow #522 BOOK-B5-3: whether the goal page's part `needs` asks which holdings came from
    /// the book (`with_book`), judged once per owner epoch (`goal_records::NeedsBook`).
    needs_book: goal_records::NeedsBook,
    /// #524 510b: whether the configuration's facts are read by their keys (FACT-PREFIX), judged
    /// once per owner epoch by the manifest beside the Runtime's programs (`runtime-client` 27 or
    /// later); else the whole store, kept here.
    fact_prefixes: Option<(String, bool)>,
    /// #524 509z: whether `Status` asks `emulator_host.pending_move` (FGBG-1), judged once per
    /// owner epoch: the manifest beside the Runtime's programs declares `runtime-client` 25 or
    /// later, and the Runtime of that epoch did not say it has no such member.
    pending_move: Option<(String, bool)>,
    /// Whether `Status` asks the pause deadlines (49) and the standbys (53), by the verified build
    /// of the connected Runtime ([`takeover::ExpiryRead::asks`]).
    expiry: takeover::ExpiryRead,
    /// Workflow #526: the highest `actingd-config` revision the manifest beside the Runtime's
    /// programs declares, once read in an owner epoch ([`ConfigRead::config_revision`]).
    config_revision: Option<(String, u64)>,
    /// The idle-member control verifies the running image separately. Never use
    /// a configured directory alone to authorize that edit.
    rest_build: Option<crate::connected_build::ConnectedBuild>,
    /// Runtime 0.12.198: whether the task list asks for the paused tasks too
    /// (`ScheduleExplanation.with_paused_tasks`), judged once per owner epoch: the manifest beside
    /// the Runtime's programs declares `runtime-client` 45 or later, and the Runtime of that epoch
    /// did not end the connection on it ([`crate::reads_45::Reads45`]).
    paused_tasks: crate::reads_45::Reads45,
    /// The steps of the last goal read on this lane, each with how long it took in ms and how
    /// many pages it asked for, for the log ([`Self::goal_steps_line`]).
    goal_steps: Vec<(&'static str, u64, u64)>,
}

/// The part `items` as read for the evaluation of one account's needs in one owner epoch:
/// what it holds changes only with the set it is read for, so it is read again only for
/// another (another account, owner epoch, or evaluation: an edit of the records or a new tables
/// file is evaluated again).
#[derive(Debug)]
struct ItemsCache {
    alias: String,
    epoch: String,
    evaluated_at_ms: u64,
    read: goal_records::ItemsLoaded,
}

/// The server the configuration binds each instance to, by its alias, as its
/// `InstanceFactSnapshot` names it (`InstanceFactView::server_id`, none for one bound to none),
/// with the owner epoch and the settings' version it was read under. Read whole again when either
/// changes (an instance added or its binding changed online changes the version), and for an
/// instance not read yet. It changes with neither a task nor an emulator's start or stop, as the
/// `task.server` fact the cards named it by before did.
#[derive(Debug, Default)]
struct ServerCache {
    under: Option<(String, Option<u64>)>,
    by_alias: BTreeMap<String, Option<String>>,
}

/// The key prefix the servers' reads ask for: the view names the server whatever its records,
/// and this keeps them to one record at most.
const SERVER_READ_PREFIX: &str = "task.server";

impl ReadLane {
    /// No connection yet: the first read makes it.
    pub fn new(root: impl Into<PathBuf>, io: Duration) -> Self {
        Self {
            root: root.into(),
            io,
            client: None,
            records_unsupported: None,
            servers: ServerCache::default(),
            items: None,
            names: BTreeMap::new(),
            pools_unsupported: None,
            pools_asked: BTreeMap::new(),
            pools_last: None,
            pools_book: None,
            needs_book: goal_records::NeedsBook::default(),
            fact_prefixes: None,
            pending_move: None,
            expiry: takeover::ExpiryRead::default(),
            config_revision: None,
            rest_build: None,
            paused_tasks: crate::reads_45::Reads45::default(),
            goal_steps: Vec::new(),
        }
    }

    /// One `Status`. See [`LiveRead`] for how a failure is told apart. `checked_root` is the
    /// installation folder this run checks its Runtime against, in root mode or from a standard
    /// pair of acui.toml (`place::checked_root`): only its own manifest may have the status ask
    /// more than the pending move (`takeover::ExpiryRead::asks`).
    pub fn read_live(&mut self, checked_root: Option<&Path>, warn: &mut dyn FnMut(&str)) -> LiveRead {
        let client = match self.connection() {
            Ok(client) => client,
            Err(not) => return live_failure(not),
        };
        let info = client.runtime_info();
        let owner = info.owner_epoch();
        let (pid, epoch) = (info.pid(), code(&owner));
        let asks = self.asks_pending_move(&epoch);
        // The pause deadlines (49) and the standbys (53), each only when the connected Runtime's
        // own manifest declares its revision: an earlier one ends the connection on the member.
        let more = self.expiry.asks(&client, checked_root, warn);
        let started = Instant::now();
        let read = if more.standby {
            client.status_with_standby(asks, more.expiry)
        } else if more.expiry {
            client.status_with_pause_expiry(asks)
        } else if asks {
            client.status_with_pending_move()
        } else {
            client.status()
        };
        match read {
            Ok(status) if more.any() && status.owner_epoch() != owner => {
                self.client = None;
                self.expiry.lost();
                LiveRead::Trouble(crate::RebuildFailed::OwnerEpochChanged.into_failure())
            }
            Ok(status) => LiveRead::Read(Box::new(live_snapshot(
                pid, epoch, &status, started, more.expiry.then_some(owner), more.standby,
            ))),
            // Do not replay the combined request or treat its failure as a read
            // without a deadline. Only a later scheduled read may use the old path.
            Err(error) if more.any() => {
                if pack::view_unsupported(&error).is_some() {
                    self.expiry.unsupported(&client);
                }
                let codes = takeover::failure_codes(error.code().spelling(), &error.outcome());
                warn(&format!("Status with {} failed: {codes}", more.named()));
                live_failure(NoConnection::Failed(self.settled(error)))
            }
            // A Runtime that has no such member after all (runtime-client `client.rs` 1193-1206
            // at 04b2c8ce): not asked again in its epoch, and read now without, on a new
            // connection when it ended this one.
            Err(error) if asks && pack::view_unsupported(&error).is_some() => {
                self.settled(error);
                self.pending_move = Some((epoch, false));
                self.read_live(None, warn)
            }
            Err(error) => live_failure(NoConnection::Failed(self.settled(error))),
        }
    }

    /// #524 510b: whether the facts are read by key prefixes of the Runtime of `epoch`: judged at
    /// its first read, by the manifest beside its programs (a manifest that does not read is no),
    /// and kept for the epoch.
    fn asks_fact_prefixes(&mut self, epoch: &str) -> bool {
        if let Some((judged, asks)) = &self.fact_prefixes {
            if judged == epoch {
                return *asks;
            }
        }
        let asks = crate::asks_fact_prefixes().unwrap_or(false);
        self.fact_prefixes = Some((epoch.to_owned(), asks));
        asks
    }

    /// #524 509z: whether `Status` asks `pending_move` of the Runtime of `epoch`: judged at its
    /// first read, by the manifest beside its programs (`runtime_client_revision`; a manifest
    /// that does not read is no), and kept for the epoch, so a Runtime started again, perhaps
    /// another build, is judged anew.
    fn asks_pending_move(&mut self, epoch: &str) -> bool {
        if let Some((judged, asks)) = &self.pending_move {
            if judged == epoch {
                return *asks;
            }
        }
        let asks = crate::runtime_client_revision()
            .is_ok_and(|revision| revision >= crate::host_desk::PENDING_MOVE_REVISION);
        self.pending_move = Some((epoch.to_owned(), asks));
        asks
    }

    /// Workflow #526: the highest `actingd-config` revision the Runtime of `epoch` declares, by the
    /// manifest beside its programs, kept for the epoch once read. One that does not read is asked
    /// again at the next read of the settings.
    fn config_revision(&mut self, epoch: &str) -> Result<u64, String> {
        if let Some((read_in, revision)) = &self.config_revision {
            if read_in == epoch {
                return Ok(*revision);
            }
        }
        let revision = crate::actingd_config_revision()?;
        self.config_revision = Some((epoch.to_owned(), revision));
        Ok(revision)
    }

    /// One `ScheduleExplanation` of every instance, without candidate rows.
    pub fn read_explain(&mut self) -> Result<ExplainRead, ClientFailure> {
        self.asked_once_more(Self::ask_explain)
    }

    /// One `ScheduleExplanation` of the one instance `alias`, with its candidate rows: that
    /// account's task list (UI-3f1). The cards' read stays the one above, of every instance
    /// without them, so neither answer grows with the other, and one too large for a frame costs
    /// only the list.
    pub fn read_tasks(&mut self, alias: &str) -> Result<TasksRead, ClientFailure> {
        self.asked_once_more(|lane| lane.ask_tasks(alias))
    }

    /// One `PackScheduleView` of the one instance `alias`: that account's task switches (UI-3f2).
    /// A Runtime that has none says so as its answer ([`pack::PacksAnswer::Unsupported`]), not
    /// as a failure: one before 0.12.30, which drops the connection on it, costs this lane its
    /// connection, as any fatal failure does.
    pub fn read_packs(&mut self, alias: &str) -> Result<pack::PacksRead, ClientFailure> {
        self.asked_once_more(|lane| lane.ask_packs(alias))
    }

    /// One `GoalView` of the one instance `alias`: that account's goal page (Workflow #455, Workflow
    /// #463 V3), kept whole until it is shown as its lines ([`goals::page`]). A Runtime
    /// that has no such read says so as its answer ([`goals::GoalsAnswer::Unsupported`]), as for the
    /// switches, and one that does not know the request costs this lane its connection, as any
    /// fatal failure does. Workflow #455 RR4b: right after a view that answered, on the same
    /// connection, the part `records` of its `GoalPageView`, page after page
    /// ([`goal_records::read_records`]), but in an owner epoch whose Runtime said it has none.
    pub fn read_goals(&mut self, alias: &str) -> Result<goals::GoalsRead, ClientFailure> {
        self.asked_once_more(|lane| lane.ask_goals(alias))
    }

    /// One `RuntimeFactSnapshot`, and the settings' version read under the same gate,
    /// so what it says of the configuration is of that version.
    pub fn read_config(&mut self) -> Result<ConfigRead, ClientFailure> {
        self.asked_once_more(Self::ask_config)
    }

    /// One `StartReport`: which settings changed online this start did not restore, and
    /// which it restored over a default that changed.
    pub fn read_start(&mut self) -> Result<StartRead, ClientFailure> {
        self.asked_once_more(Self::ask_start)
    }

    /// `ask`, on the connection this lane kept or a new one.
    ///
    /// This lane reads seldom, and not at all while the workbench is minimized, so
    /// the connection it kept may have ended with the Runtime it was made to, and
    /// the read a restart pokes is the first to find out. Such a request reached
    /// nothing, so it goes once more on a new connection, and only that answer
    /// counts: the restart costs no failure and no wait for the next read. A
    /// connection made for this read is not asked again, and neither is anything
    /// that may be a Runtime busy with the first request (`connection_ended`). Only
    /// reads go through here.
    fn asked_once_more<T>(
        &mut self,
        mut ask: impl FnMut(&mut Self) -> Result<T, NoConnection>,
    ) -> Result<T, ClientFailure> {
        let kept = self.client.is_some();
        let asked = match ask(self) {
            Err(NoConnection::Failed(error)) if kept && connection_ended(&error) => ask(self),
            asked => asked,
        };
        asked.map_err(ClientFailure::from)
    }

    fn ask_explain(&mut self) -> Result<ExplainRead, NoConnection> {
        let client = self.connection()?;
        let epoch = code(&client.runtime_info().owner_epoch());
        match client.schedule_explanation(None, false) {
            Ok(explanation) => Ok(explain_read(epoch, &explanation)),
            Err(error) => Err(NoConnection::Failed(self.settled(error))),
        }
    }

    /// Runtime 0.12.198: of a Runtime whose manifest declares `runtime-client` 45, the list asks for
    /// the paused tasks of `alias` too, so a held task is listed whatever gate stands in front of
    /// it. One that still ends the connection on the member is not asked for them again in its
    /// owner epoch, and the list is read now without them, on a new connection.
    fn ask_tasks(&mut self, alias: &str) -> Result<TasksRead, NoConnection> {
        let client = self.connection()?;
        let epoch = code(&client.runtime_info().owner_epoch());
        let paused = self.paused_tasks.asks(&epoch, crate::runtime_client_revision);
        let read = if paused {
            client.schedule_explanation_with_paused_tasks(Some(alias), true)
        } else {
            client.schedule_explanation(Some(alias), true)
        };
        match read {
            Ok(explanation) => Ok(tasks_read(epoch, alias, &explanation)),
            Err(error) if paused && pack::view_unsupported(&error).is_some() => {
                self.settled(error);
                self.paused_tasks.refused(&epoch);
                self.ask_tasks(alias)
            }
            Err(error) => Err(NoConnection::Failed(self.settled(error))),
        }
    }

    fn ask_packs(&mut self, alias: &str) -> Result<pack::PacksRead, NoConnection> {
        let client = self.connection()?;
        let epoch = code(&client.runtime_info().owner_epoch());
        match client.pack_schedule_view(alias) {
            Ok(view) => Ok(pack::packs_read(epoch, alias, &view)),
            Err(error) => match pack::view_unsupported(&error) {
                Some(code) => {
                    self.settled(error);
                    Ok(pack::packs_unsupported(epoch, alias, code))
                }
                None => Err(NoConnection::Failed(self.settled(error))),
            },
        }
    }

    fn ask_goals(&mut self, alias: &str) -> Result<goals::GoalsRead, NoConnection> {
        self.goal_steps.clear();
        let (mut at, mut pages) = (std::time::Instant::now(), goal_records::pages_asked());
        let mut client = self.connection()?;
        self.goal_step("connection", &mut at, &mut pages);
        let epoch = code(&client.runtime_info().owner_epoch());
        match client.goal_view(alias) {
            Ok(view) => {
                self.goal_step("view", &mut at, &mut pages);
                let records = self.ask_records(&client, &epoch, alias);
                self.goal_step("records", &mut at, &mut pages);
                // #524 509j: the two layers of each pool's need, and how each line stands.
                // Workflow #522 BOOK-B5-3: and which holdings came from the book, of a Runtime
                // that takes it; the parts after it on the connection it leaves.
                let needs = self.ask_needs(&mut client, &epoch, alias);
                self.goal_step("needs", &mut at, &mut pages);
                let lines = self.ask_part(&client, &epoch, alias, goal_records::read_lines);
                self.goal_step("lines", &mut at, &mut pages);
                // #524 509k: and what names the pools no entry of the page shows; #524 509l:
                // read again only for another evaluation.
                let items = self.ask_items(&client, &epoch, alias, &needs);
                self.goal_step("items", &mut at, &mut pages);
                Ok(goals::goals_read(epoch, alias, view, records, needs, lines, items))
            }
            Err(error) => match pack::view_unsupported(&error) {
                Some(code) => {
                    self.settled(error);
                    Ok(goals::goals_unsupported(epoch, alias, code))
                }
                None => Err(NoConnection::Failed(self.settled(error))),
            },
        }
    }

    /// One step of a goal read ended now: how long it took since `at` and how many pages of
    /// `GoalPageView` were asked for since `pages`, both then moved on to now.
    fn goal_step(&mut self, step: &'static str, at: &mut std::time::Instant, pages: &mut u64) {
        let now = std::time::Instant::now();
        let asked = goal_records::pages_asked();
        let ms = u64::try_from(now.duration_since(*at).as_millis()).unwrap_or(u64::MAX);
        self.goal_steps.push((step, ms, asked.saturating_sub(*pages)));
        (*at, *pages) = (now, asked);
    }

    /// Where the last goal read on this lane spent its time, for the log after its line of how
    /// long it took: each step done, in ms, and the pages each part asked for (an account: another
    /// thread's pages asked meanwhile count too). Empty when no step was.
    pub fn goal_steps_line(&self) -> String {
        if self.goal_steps.is_empty() {
            return String::new();
        }
        let steps: Vec<String> = self
            .goal_steps
            .iter()
            .map(|(step, ms, pages)| match pages {
                0 => format!("{step} {ms} ms"),
                _ => format!("{step} {ms} ms / {pages} pages"),
            })
            .collect();
        format!(" ({})", steps.join(", "))
    }

    /// The part `records` of `alias` on `client`, of owner epoch `epoch`: not asked in an epoch
    /// whose Runtime said it has no such read, which is answered as it said; a failure of it is its
    /// answer, the goal view having answered, and costs the lane its connection as any fatal one.
    fn ask_records(
        &mut self,
        client: &RuntimeClient,
        epoch: &str,
        alias: &str,
    ) -> goal_records::PartAnswer<goal_records::RecordsLoaded> {
        if let Some((said, code)) = &self.records_unsupported {
            if said == epoch {
                let came = goal_records::Came::Unsupported(*code);
                return goal_records::PartAnswer { dropped: None, came };
            }
        }
        match goal_records::read_records(client, alias) {
            Ok(answer) => answer,
            Err(goal_records::PartFailure::Stuck) => {
                let came = goal_records::Came::Failed(goal_records::stuck());
                goal_records::PartAnswer { dropped: None, came }
            }
            Err(goal_records::PartFailure::Client(error)) => {
                let came = goal_records::came_of(self.settled(error));
                if let goal_records::Came::Unsupported(code) = &came {
                    self.records_unsupported = Some((epoch.to_owned(), *code));
                }
                goal_records::PartAnswer { dropped: None, came }
            }
        }
    }

    /// #524 509j: the part `needs` of `alias` on `client`, of owner epoch `epoch`, as any other
    /// part ([`Self::ask_part`]). Workflow #522 BOOK-B5-3: asked for the book too when the Runtime
    /// of `epoch` takes it (`goal_records::NeedsBook`, `runtime-client` 41 or later by its
    /// manifest), so each pool says whether its holding was a booked one. A Runtime whose manifest
    /// declares the revision and that still says it has no such read (it ended the connection on
    /// the member) is not asked for the book again in its owner epoch, and the part is asked again
    /// at once without it, on a new connection, which `client` then is for the parts after it; a
    /// connection that cannot be made again is this part's failure.
    fn ask_needs(
        &mut self,
        client: &mut RuntimeClient,
        epoch: &str,
        alias: &str,
    ) -> goal_records::PartAnswer<goal_records::NeedsLoaded> {
        // In an epoch whose Runtime has no `GoalPageView` the part is not asked at all.
        let skipped = self.records_unsupported.as_ref().is_some_and(|(said, _)| said == epoch);
        let book = !skipped && self.needs_book.asks(epoch, crate::runtime_client_revision);
        let read = if book { goal_records::read_needs_with_book } else { goal_records::read_needs };
        let answer = self.ask_part(client, epoch, alias, read);
        if !goal_records::needs_book_refused(book, &answer.came) {
            return answer;
        }
        self.needs_book.refused(epoch);
        match self.connection() {
            Ok(again) => {
                *client = again;
                self.ask_part(client, epoch, alias, goal_records::read_needs)
            }
            Err(not) => goal_records::PartAnswer {
                dropped: None,
                came: goal_records::Came::Failed(ClientFailure::from(not)),
            },
        }
    }

    /// #524 509l: the part `items` of `alias` for `needs`: what was read for the same evaluation
    /// of the same account in the same owner epoch, else read now ([`Self::ask_part`]) and kept
    /// for it when it reads. With no evaluation in `needs`, it is read and kept for none.
    fn ask_items(
        &mut self,
        client: &RuntimeClient,
        epoch: &str,
        alias: &str,
        needs: &goal_records::PartAnswer<goal_records::NeedsLoaded>,
    ) -> goal_records::PartAnswer<goal_records::ItemsLoaded> {
        let evaluated = match &needs.came {
            goal_records::Came::Read(needs) => needs.set.map(|set| set.evaluated_at_ms),
            _ => None,
        };
        if let (Some(at), Some(kept)) = (evaluated, &self.items) {
            if kept.alias == alias && kept.epoch == epoch && kept.evaluated_at_ms == at {
                let came = goal_records::Came::Read(kept.read.clone());
                return goal_records::PartAnswer { dropped: None, came };
            }
        }
        let answer = self.ask_part(client, epoch, alias, goal_records::read_items);
        self.items = match (&answer.came, evaluated) {
            (goal_records::Came::Read(read), Some(evaluated_at_ms)) => Some(ItemsCache {
                alias: alias.to_owned(),
                epoch: epoch.to_owned(),
                evaluated_at_ms,
                read: read.clone(),
            }),
            _ => None,
        };
        answer
    }

    /// Another part of `alias`'s `GoalPageView` on `client` (#524 509j: `needs`, `lines`), as the
    /// part `records` is asked ([`Self::ask_records`]): not in an epoch whose Runtime said it has
    /// no such read; a failure of it is its answer.
    fn ask_part<T>(
        &mut self,
        client: &RuntimeClient,
        epoch: &str,
        alias: &str,
        read: fn(
            &RuntimeClient,
            &str,
        ) -> Result<goal_records::PartAnswer<T>, goal_records::PartFailure>,
    ) -> goal_records::PartAnswer<T> {
        if let Some((said, code)) = &self.records_unsupported {
            if said == epoch {
                let came = goal_records::Came::Unsupported(*code);
                return goal_records::PartAnswer { dropped: None, came };
            }
        }
        match read(client, alias) {
            Ok(answer) => answer,
            Err(goal_records::PartFailure::Stuck) => {
                let came = goal_records::Came::Failed(goal_records::stuck());
                goal_records::PartAnswer { dropped: None, came }
            }
            Err(goal_records::PartFailure::Client(error)) => {
                let came = goal_records::came_of(self.settled(error));
                goal_records::PartAnswer { dropped: None, came }
            }
        }
    }

    fn ask_config(&mut self) -> Result<ConfigRead, NoConnection> {
        let client = self.connection()?;
        let epoch = code(&client.runtime_info().owner_epoch());
        // #524 510b: only the facts the configuration's read looks at, so a store over a frame
        // still answers them, from a Runtime that declares it; else the whole store, kept here.
        let by_prefixes = self.asks_fact_prefixes(&epoch);
        match client.runtime_fact_snapshot_kept(&CONFIG_FACT_PREFIXES, by_prefixes) {
            Ok(read) => {
                let version = read.config_version;
                // #524 509k: beside it, on the same connection, the servers not read yet.
                let servers = self.ask_servers(&client, &epoch, version);
                let revision = self.config_revision(&epoch);
                let mut config = config_read(epoch, &read.snapshot, version, servers, revision);
                if let Ok(rows) = &mut config.rest_members {
                    rows.check_owner(&client, &config.config_revision, &mut self.rest_build);
                }
                Ok(config)
            }
            Err(error) => Err(NoConnection::Failed(self.settled(error))),
        }
    }

    /// The server each instance of `Status` is bound to, by alias ([`ServerCache`]): those not
    /// read yet under `epoch` and `version` are read now, one `InstanceFactSnapshot` each. A
    /// failure is the answer, and what was read before it stays for the next read; an instance
    /// bound to none is not in the answer.
    fn ask_servers(
        &mut self,
        client: &RuntimeClient,
        epoch: &str,
        version: Option<u64>,
    ) -> Result<BTreeMap<String, String>, ClientFailure> {
        let under = (epoch.to_owned(), version);
        if self.servers.under.as_ref() != Some(&under) {
            self.servers = ServerCache { under: Some(under), by_alias: BTreeMap::new() };
        }
        let status = match client.status() {
            Ok(status) => status,
            Err(error) => return Err(ClientFailure::from(self.settled(error))),
        };
        for instance in status.instances() {
            let alias = instance.instance_alias().to_string();
            if self.servers.by_alias.contains_key(&alias) {
                continue;
            }
            match client.instance_fact_snapshot_by_prefix(&alias, Some(SERVER_READ_PREFIX)) {
                Ok(read) => {
                    self.servers.by_alias.insert(alias, read.snapshot.server_id);
                }
                Err(error) => return Err(ClientFailure::from(self.settled(error))),
            }
        }
        Ok(servers_by_alias(&self.servers.by_alias))
    }

    fn ask_start(&mut self) -> Result<StartRead, NoConnection> {
        let client = self.connection()?;
        let epoch = code(&client.runtime_info().owner_epoch());
        match client.start_report() {
            Ok(report) => Ok(start_read(epoch, &report)),
            Err(error) => Err(NoConnection::Failed(self.settled(error))),
        }
    }

    /// The connection to ask on, made first when there is none (`runtime_connection`).
    fn connection(&mut self) -> Result<RuntimeClient, NoConnection> {
        if let Some(client) = &self.client {
            return Ok(client.clone());
        }
        let client = runtime_connection(
            RuntimeClientConfig::new(
                self.root.as_path(),
                RuntimeChannel::Ui,
                EventActor::Ui,
                EventSource::Ui,
            )
            .with_io_timeout(self.io),
        )?;
        self.client = Some(client.clone());
        Ok(client)
    }

    /// `error` as a read gives it back. After a fatal one the client has latched
    /// the connection, so the lane lets it go; a passing refusal leaves it in place.
    fn settled(&mut self, error: RuntimeClientError) -> RuntimeClientError {
        if error.is_fatal() {
            self.client = None;
            self.expiry.lost();
        }
        error
    }
}

/// What one `Status` came to.
#[derive(Debug, Clone)]
pub enum LiveRead {
    /// No Runtime to reach: no `runtime-info.json`, or nothing listens at the
    /// address it names.
    NotConnected(ClientFailure),
    /// A Runtime is there and did not answer this read: it refused it as
    /// unavailable and goes on (it does so while it stops, or when the ledger's
    /// head was not answered in time), the read timed out, or the connection
    /// ended. The next read settles which.
    NoAnswer(ClientFailure),
    /// Something is wrong rather than merely down: `runtime-info.json` does not
    /// read, what came back does not decode or match the request, or the Runtime
    /// refused for any other reason. A halted host is one: it answers every read
    /// by what halted it until a restart. This does not pass by itself, so it is
    /// shown as an error.
    Trouble(ClientFailure),
    /// Root mode only: the Runtime the state root names is not the installation
    /// folder's, or cannot be told to be, so nothing was connected to it and nothing
    /// read (`CONSOLE_RUNTIME_NOT_THIS_ROOT`). One whose process is gone is
    /// `NotConnected`, with the console's own `CONSOLE_RUNTIME_GONE`.
    NotThisRoot(ClientFailure),
    Read(Box<LiveSnapshot>),
}

/// The client's own spellings (`ClientCode`) of what [`LiveRead::NotConnected`]
/// and [`LiveRead::NoAnswer`] stand for, beside the one refusal [`live_failure`]
/// lets pass. Everything else the client can say, and every other refusal, a code
/// of a later Runtime included, is [`LiveRead::Trouble`]: it stays loud.
const RUNTIME_ABSENT_CODES: &[&str] = &["runtime_info_unavailable", "runtime_connect_failed"];
const RUNTIME_SILENT_CODES: &[&str] = &[
    "runtime_request_write_failed",
    "runtime_request_flush_failed",
    "runtime_receipt_header_failed",
    "runtime_receipt_read_failed",
    "runtime_receipt_timeout",
    // The next read connects to the new Runtime.
    "runtime_owner_epoch_changed",
];

fn live_failure(not: NoConnection) -> LiveRead {
    if let NoConnection::NotThisRoot = not {
        return LiveRead::NotThisRoot(ClientFailure::from(not));
    }
    match Unreached::of(not) {
        Unreached::NotConnected(failure) => LiveRead::NotConnected(failure),
        Unreached::NoAnswer(failure) => LiveRead::NoAnswer(failure),
        Unreached::Trouble(failure) => LiveRead::Trouble(failure),
    }
}

/// A read that did not come back, told apart as a failed `Status` is: see
/// [`LiveRead`] for each. The picture's reads ([`preview::PreviewLane`]) fail so.
#[derive(Debug, Clone)]
pub enum Unreached {
    NotConnected(ClientFailure),
    NoAnswer(ClientFailure),
    Trouble(ClientFailure),
}

impl Unreached {
    /// Of the Runtime's own refusals only `runtime_unavailable` passes, and only when
    /// the host has not halted: a halted host keeps the code of what halted it, which
    /// may be this one, and says so by the refusal being fatal. `ClientFailure` does
    /// not carry that, so this looks at the client's error. In root mode a Runtime the
    /// console did not connect to (`runtime_connection`) is `NotConnected`, with the
    /// console's own code: nothing of it is read.
    fn of(not: NoConnection) -> Self {
        let error = match not {
            NoConnection::Failed(error) => error,
            not => return Self::NotConnected(ClientFailure::from(not)),
        };
        let unavailable = error.projection().is_some_and(|refusal| {
            refusal.code == RuntimeErrorCode::RuntimeUnavailable && !refusal.fatal
        });
        let failure = ClientFailure::from(error);
        if unavailable || RUNTIME_SILENT_CODES.contains(&failure.code) {
            Self::NoAnswer(failure)
        } else if RUNTIME_ABSENT_CODES.contains(&failure.code) {
            Self::NotConnected(failure)
        } else {
            Self::Trouble(failure)
        }
    }

    /// The client's failure, whichever it is: for the log.
    pub fn failure(&self) -> &ClientFailure {
        match self {
            Self::NotConnected(failure) | Self::NoAnswer(failure) | Self::Trouble(failure) => {
                failure
            }
        }
    }
}

/// Whether a request found its connection over: the write failed, or the connection
/// ended before the receipt's header. A read that timed out is not this, though the
/// client gives it the same code when the request has no deadline of its own: the
/// Runtime may be busy, and a second request would wait behind the first.
fn connection_ended(error: &RuntimeClientError) -> bool {
    matches!(
        error.code().spelling(),
        "runtime_request_write_failed" | "runtime_request_flush_failed"
    ) || error.receipt_header_io().is_some_and(|io| {
        matches!(
            io.kind(),
            ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
        )
    })
}

/// What became of one person's global pause ([`pause_global`]), or of one person's pause of
/// one account ([`pause_account`]). Both are a person's pause, `stand` (#480 PG-2c, Runtime
/// 0.12.73; `contracts/scheduling-pause.md` 197-281 at 1067dfaf): once its row is recorded the
/// Runtime never lifts it by itself, not for something in the way, a shutdown or a failure of its
/// own; only a person's resume does. What came of an instance pause's stages is the cause its
/// completed receipt carries under its success code ([`pause_answer`]); a global pause has no
/// stages, and its receipt carries none (runtime-host `host/policy_dispatch.rs` 3774-3808).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseOutcome {
    /// The pause holds, at this revision of its scope: an instance's with its device handed back
    /// within its caller's time, or the global one. `cause`: the code of a cause under the success
    /// code that this console does not read, for the log only; 0.12.74 gives none such.
    Applied { revision: u64, cause: Option<String> },
    /// An instance pause holds at this revision, its gate closed, and was still on its way at the
    /// end of its caller's time (`scheduling_pause_standing`): the Runtime carries its stages on by
    /// itself, until its device is handed back or a person resumes it (`scheduling-pause.md`
    /// 213-238). No failure. `stage`: where it stood then, draining or handing its device back;
    /// `in_the_way`: what was in the way at that read, empty when nothing was and the hand-back had
    /// not finished (222-225). Either is `None` when the cause carried none this build reads.
    Standing { revision: u64, stage: Option<PauseStage>, in_the_way: Option<Vec<Obstacle>> },
    /// A person's resume lifted the pause while its own stages still ran
    /// (`scheduling_pause_lifted_by_resume`, 270-274): it set the pause at this revision, and no
    /// pause of it holds now. No failure. `stage`: where it stood then.
    LiftedByResume { revision: u64, stage: Option<PauseStage> },
    /// The Runtime shut down before the device was handed back
    /// (`scheduling_pause_kept_at_shutdown`, 264-269): the pause holds at this revision until the
    /// Runtime stops, and the next start restores it. No failure. `stage`: where it stood then.
    KeptAtShutdown { revision: u64, stage: Option<PauseStage> },
    /// The Runtime denied it (`Denied`), or answered that the record of its pauses failed
    /// (`scheduling_pause_persist_failed`), and set nothing: what can refuse a pause for its own
    /// input is checked before its row is recorded (`scheduling-pause.md` 260-263, 702-709), and a
    /// refused record leaves the gate as it was (runtime-host `host/scheduling_pause.rs` 102-119,
    /// 164-173). Its code is the host's, in `host`: `runtime_code` is only the receipt's class. One
    /// pause already holding is `scheduling_already_paused`, and keeps its own reason.
    Refused(ClientFailure),
    /// The Runtime answered that it failed (`Failed`): a fatal failure, or one that fenced the
    /// instance, in its stages, which lifts nothing of a person's pause: its gate stays closed and
    /// its row names it, so the next start restores it (`scheduling-pause.md` 275-281;
    /// `policy_dispatch.rs` 3911-3946). A fatal failure before the row was recorded leaves none,
    /// and the Runtime latched (3767-3852): what holds is the status's to say. Its code, as
    /// `Refused`'s.
    Failed(ClientFailure),
    /// No connection, so nothing was sent.
    NotSent(ClientFailure),
    /// Sent, or perhaps sent, and nothing says what became of it. It is not sent again.
    Unconfirmed(ClientFailure),
}

/// What was in the way of an instance pause's stages when its caller's time ended, as its
/// `scheduling_pause_standing` named it, and, since Runtime 0.12.75 (#480 PG-2e), what the latest
/// check of anyone's instance pause read in its way, as the status answers it
/// ([`PauseFact::in_the_way`]): the contract's closed list `pause_obstacle`, ten words
/// (`PauseObstacle`; contract `runtime.rs` 2323-2376 at 945727d4), each in the list once, in that
/// order (runtime-host `host/policy_dispatch.rs` 1429-1452 at 945727d4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// A run of the instance still in flight; past the drain it was asked to stop at its next
    /// checkpoint.
    ContainedRun,
    /// A policy run the instance's worker still holds, until its settlement.
    PolicyRun,
    /// Another party's lease holds the instance: a client's, a direct run, an operator's control, a
    /// Lab operation, a self-check.
    Lease,
    /// The Runtime's own automatic emulator start.
    AutomaticStart,
    /// The Runtime's own stuck-recovery ladder.
    RecoveryLadder,
    /// An entry queued for the instance that the pause does not hold back.
    QueuedEntry,
    /// A client owes the instance its reset after a run of its ended cancelled.
    ClientReset,
    /// The lease of the device session's close was refused; the close is tried again.
    CloseRefused,
    /// The session's close could not be confirmed and fenced the instance; it is not tried again,
    /// and only a person's resume connects the instance again. Only a person's pause (`stand`)
    /// stands on it; a tool's hold fails there (`policy_dispatch.rs` 1335-1339, 4899-4921).
    CloseUnconfirmed,
    /// The last check of the stages failed, not fatally; it is tried again.
    CheckFailed,
}

impl Obstacle {
    /// The contract's word as this crate's: a receipt's, a record's and the status's alike.
    pub(crate) const fn of(word: PauseObstacle) -> Self {
        match word {
            PauseObstacle::ContainedRun => Self::ContainedRun,
            PauseObstacle::PolicyRun => Self::PolicyRun,
            PauseObstacle::Lease => Self::Lease,
            PauseObstacle::AutomaticStart => Self::AutomaticStart,
            PauseObstacle::RecoveryLadder => Self::RecoveryLadder,
            PauseObstacle::QueuedEntry => Self::QueuedEntry,
            PauseObstacle::ClientReset => Self::ClientReset,
            PauseObstacle::CloseRefused => Self::CloseRefused,
            PauseObstacle::CloseUnconfirmed => Self::CloseUnconfirmed,
            PauseObstacle::CheckFailed => Self::CheckFailed,
        }
    }

    const fn word(self) -> PauseObstacle {
        match self {
            Self::ContainedRun => PauseObstacle::ContainedRun,
            Self::PolicyRun => PauseObstacle::PolicyRun,
            Self::Lease => PauseObstacle::Lease,
            Self::AutomaticStart => PauseObstacle::AutomaticStart,
            Self::RecoveryLadder => PauseObstacle::RecoveryLadder,
            Self::QueuedEntry => PauseObstacle::QueuedEntry,
            Self::ClientReset => PauseObstacle::ClientReset,
            Self::CloseRefused => PauseObstacle::CloseRefused,
            Self::CloseUnconfirmed => PauseObstacle::CloseUnconfirmed,
            Self::CheckFailed => PauseObstacle::CheckFailed,
        }
    }

    /// Its word, as the wire spells it: for the log.
    pub const fn as_str(self) -> &'static str {
        self.word().as_str()
    }
}

/// The causes a person's pause's completed receipt carries under its success code
/// (`caused_by`), each informing, the host's own spellings, of a crate this one does not use
/// (runtime-host `codes.rs` 1705-1715 at 1067dfaf), and the keys of their values (contract
/// `outcome/keys.rs` 420-421). The record of a pause's life carries two of them on top as well
/// ([`PauseMoment`]).
const PAUSE_STANDING: &str = "scheduling_pause_standing";
const PAUSE_LIFTED_BY_RESUME: &str = "scheduling_pause_lifted_by_resume";
const PAUSE_KEPT_AT_SHUTDOWN: &str = "scheduling_pause_kept_at_shutdown";
const PAUSE_STAGE: &str = "pause_stage";
const IN_THE_WAY: &str = "in_the_way";
/// The failed record of a pause's rows, the host's own spelling (runtime-host `codes.rs` 1393):
/// the gate is left as it was.
const PAUSE_PERSIST_FAILED: &str = "scheduling_pause_persist_failed";

/// What a person's pause answered `Completed` with says of it: `revision`, its result's, and
/// `outcome`, its receipt's, whose first cause under the success code tells, read as the Lab reads
/// it (Runtime `crates/lab-ops/src/scheduling.rs` 186-205, `hold_not_quiet`, at 1067dfaf): its code
/// by its spelling, `pause_stage` as an `InstancePauseStage` and `in_the_way` as a list of
/// `PauseObstacle`, both as the receipt carries them (`RuntimeReceipt::scheduling_paused`, contract
/// `runtime.rs` 6141-6165; runtime-host `host/policy_dispatch.rs` 1429-1456, `stages_cause`). No
/// cause: it holds. A cause of another code: it holds as well, the code kept for the log. An
/// absent `in_the_way` is an empty one (`contracts/scheduling-pause.md` 222-225).
fn pause_answer(revision: u64, outcome: &Outcome) -> PauseOutcome {
    let Some(cause) = outcome.causes().first().map(|link| link.outcome()) else {
        return PauseOutcome::Applied { revision, cause: None };
    };
    match cause.code().as_str() {
        PAUSE_STANDING => PauseOutcome::Standing {
            revision,
            stage: stage_value(cause),
            in_the_way: in_the_way_value(cause),
        },
        PAUSE_LIFTED_BY_RESUME => {
            PauseOutcome::LiftedByResume { revision, stage: stage_value(cause) }
        }
        PAUSE_KEPT_AT_SHUTDOWN => {
            PauseOutcome::KeptAtShutdown { revision, stage: stage_value(cause) }
        }
        other => PauseOutcome::Applied { revision, cause: Some(other.to_owned()) },
    }
}

/// The `pause_stage` an outcome of a pause carries, as an `InstancePauseStage`; `None` without
/// one, or with a word this build does not read.
fn stage_value(outcome: &Outcome) -> Option<PauseStage> {
    outcome
        .value(PAUSE_STAGE)
        .and_then(|stage| serde_json::from_value::<InstancePauseStage>(stage.clone()).ok())
        .map(pause_stage)
}

/// The `in_the_way` an outcome of a pause carries, as a list of `PauseObstacle`: an absent one is
/// an empty one (`contracts/scheduling-pause.md` 222-225); `None` with a word this build does not
/// read.
fn in_the_way_value(outcome: &Outcome) -> Option<Vec<Obstacle>> {
    match outcome.value(IN_THE_WAY) {
        None => Some(Vec::new()),
        Some(words) => serde_json::from_value::<Vec<PauseObstacle>>(words.clone())
            .ok()
            .map(|words| words.into_iter().map(Obstacle::of).collect()),
    }
}

/// One moment of an instance pause's life that the Runtime records in its ledger, so that a second
/// console, the Lab or this one after a restart can tell what happened to a pause (#480 PG-2d,
/// Runtime 0.12.74; `contracts/scheduling-pause.md` 711-760 at 1067dfaf): a
/// `runtime.lifecycle_observed` record of the phase `device_state_observed`, under the instance and
/// the links of the pause's own request, whose outcome's code says which and whose severity is that
/// code's category (runtime-host `host/policy_dispatch.rs` 4002-4031, `record_pause_moment`). The
/// ledger window reads it, online and offline, in the public projection (`ProjectionProfile::Ui`),
/// which keeps of that outcome every node's code, category and relation, and of its values only
/// the registered names, `pause_stage` and `in_the_way` but not `pause_reason` (contract
/// `outcome.rs` 1278-1308, `outcome/keys.rs` 218 and 420-421, `event/payload.rs` 14127-14130).
/// Nothing on the workbench reads it: what a pause is doing now is the status's `stage`
/// (`contracts/scheduling-pause.md` 797-804).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseMoment {
    /// `scheduling_pause_standing` (info): a person's pause answered at the end of its caller's
    /// time with something still in the way, the record of its receipt's own cause
    /// (`policy_dispatch.rs` 1429-1456, 3954-3972): where it stood, what was in the way, and, for
    /// `check_failed`, the code of the failed check, its cause. The Runtime carries its stages on,
    /// unless only an unconfirmed close stood in the way: that fences the instance and is not
    /// tried again, and only a person's resume reconnects it (1309-1311, 3973-3989, 4833-4848).
    /// `stage` or `in_the_way` is `None` when the record carries a word this build does not read.
    Standing { stage: Option<PauseStage>, in_the_way: Option<Vec<Obstacle>>, cause: Option<String> },
    /// `scheduling_pause_settled` (info, no member): that pause later became quiet by itself, its
    /// tasks stopped and its device handed back; the pause still holds (4326-4340).
    Settled,
    /// `scheduling_resume_without_reconnect` (info, no member): a person's resume lifted the pause
    /// while it still drained or handed its device back, and nothing reconnected. Recorded under
    /// the pause request's links, not the resume's (5281-5282, 5316-5326;
    /// `contracts/scheduling-pause.md` 718-720, 727, 762-764).
    ResumedWithoutReconnect,
    /// `scheduling_pause_kept_at_shutdown` (info): the Runtime stopped before the pause became
    /// quiet, and keeps it until its next start, which restores it: where it stood (1434-1435,
    /// 3963-3971, 4335).
    KeptAtShutdown { stage: Option<PauseStage> },
    /// `scheduling_pause_lifted_not_quiet` (warning): a tool's hold (`quiet_or_lift`) was lifted
    /// without its instance having become quiet, so it held nothing: what was in the way (perhaps
    /// nothing read, when another party held the instance's admission guard), and the code of the
    /// failure that ended it, its cause (3889-3910). Which tool's hold it was, its `pause_reason`,
    /// the projection leaves out.
    LiftedNotQuiet { in_the_way: Option<Vec<Obstacle>>, cause: Option<String> },
    /// `scheduling_resume_without_backend` (info, no member, Workflow #479 F-2): the pause of an
    /// iOS handset was lifted, by a person's resume or a tool's, and nothing connected, this
    /// Runtime having no backend for its device system (5407-5420;
    /// `contracts/device-binding.md` 535-543).
    ResumedWithoutBackend,
    /// `scheduling_resume_reconnect_deferred` (info, RESUME-DEFER, Runtime 0.12.164): the pause was
    /// lifted while another application of the same device held it, and the reconnect follows
    /// once the device is free (runtime-host `host/policy_dispatch.rs` 6235-6243 at 04b2c8ce).
    ResumedReconnectDeferred,
    /// `realtime_battle_left` (info, Runtime 0.12.196): the battle a realtime takeover was handed
    /// over in is over, two looks in a row having shown a page outside it, so the Runtime lifted
    /// its own pause [`TAKEOVER_RUNNING_OUT_PAUSE_REASON`] before its deadline, one record for each
    /// application of the device, by the step a deadline takes (runtime-host `codes.rs:5004-5008`,
    /// `host/pause_expiry.rs:310-313, 347-348` at 51426808; `contracts/scheduling-pause.md:896,
    /// 1295-1303`). The application is back with the scheduler after its reconnect.
    BattleLeft,
    /// `realtime_battle_let_go` (info, Runtime 0.12.197): this application's pause
    /// [`TAKEOVER_RUNNING_OUT_PAUSE_REASON`] only stood beside the battle of another application of
    /// its device, which a person resumed or paused since, so it was lifted before its deadline by
    /// the same step (runtime-host `codes.rs:5023-5027`, `host/pause_expiry.rs:319-322, 352-357` at
    /// 85472454). Whether the battle was over was not looked at.
    BattleLetGo,
    /// `realtime_hand_over_at_deadline` (info, Runtime 0.12.197): a realtime takeover reached its
    /// deadline before anybody handed it over, its battle not seen over, so the Runtime did what a
    /// hand-over does and put its own pause [`TAKEOVER_RUNNING_OUT_PAUSE_REASON`] in the hold's
    /// place, one record for each application of the device (runtime-host `codes.rs:5028-5033`,
    /// `host/realtime/at_deadline.rs:295-314` at 85472454). `cause`: the battle's own carries the
    /// hand-over's warning, `realtime_hand_over_unresumed` or `_unwatched`, as its cause.
    HandOverAtDeadline { cause: Option<String> },
}

impl PauseMoment {
    /// The record's code, as the wire spells it.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Standing { .. } => PAUSE_STANDING,
            Self::Settled => PAUSE_SETTLED,
            Self::ResumedWithoutReconnect => RESUME_WITHOUT_RECONNECT,
            Self::KeptAtShutdown { .. } => PAUSE_KEPT_AT_SHUTDOWN,
            Self::LiftedNotQuiet { .. } => PAUSE_LIFTED_NOT_QUIET,
            Self::ResumedWithoutBackend => RESUME_WITHOUT_BACKEND,
            Self::ResumedReconnectDeferred => RESUME_RECONNECT_DEFERRED,
            Self::BattleLeft => BATTLE_LEFT,
            Self::BattleLetGo => BATTLE_LET_GO,
            Self::HandOverAtDeadline { .. } => HAND_OVER_AT_DEADLINE,
        }
    }
}

/// The two codes of a pause's life only its records carry, never a receipt, the host's own
/// spellings (runtime-host `codes.rs` 1728 and 1735 at 1067dfaf).
const PAUSE_SETTLED: &str = "scheduling_pause_settled";
const PAUSE_LIFTED_NOT_QUIET: &str = "scheduling_pause_lifted_not_quiet";
/// The record of a battle handed over and seen over, the host's own spelling (runtime-host
/// `codes.rs:5008` at 51426808).
const BATTLE_LEFT: &str = "realtime_battle_left";
/// Runtime 0.12.197's two more of a realtime takeover's pause (runtime-host `codes.rs:5027, 5033` at
/// 85472454).
const BATTLE_LET_GO: &str = "realtime_battle_let_go";
const HAND_OVER_AT_DEADLINE: &str = "realtime_hand_over_at_deadline";

/// The moment of a pause's life `event` records ([`PauseMoment`]), read as `stop_marked` reads a
/// record's outcome: a `runtime.lifecycle_observed` record of the Runtime's family whose public
/// projection's outcome has one of the ten codes on top. Any other record is none, another code of
/// `device_state_observed` among them (the emulator watch's `emulator_autostart_skipped`, the idle
/// check's `instance_idle_action`), and shows as before.
/// #524 510a: the control a `client.action` record names (`client_control_id`, which its
/// public projection keeps: contract `event/payload.rs` 14475, 14766-14768 at fac44cca), as the
/// client recorded it; `None` for any other record and for one that names none. The console's
/// own are its launcher's presses (`record_press`): `request_shutdown`, `launcher.start` and
/// `launcher.start.skipped_running`.
pub fn client_control(event: &ProjectedEvent) -> Option<&str> {
    if event.event_type != EventType::ClientAction {
        return None;
    }
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Client(payload) = payload.as_ref() else {
        return None;
    };
    payload.client_control_id()
}

/// #524 510b (LIFECYCLE-PHASE, Runtime runtime-client 26): a runtime lifecycle record's phase as
/// a page asked `with_lifecycle_phase` carries it (`PublicPayload::lifecycle_phase`, contract
/// `event/payload.rs` 14499-14532, 14695-14714 at 890141d9): its word, a shutdown request's
/// decision, and whether it is a drill's. The words are open: one this console has no name for
/// shows as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifecyclePhase<'a> {
    pub kind: &'a str,
    pub decision: Option<&'a str>,
    pub drill: bool,
}

/// The phase `event` carries, when it is a runtime lifecycle record of a page that asked for it.
pub fn lifecycle_phase(event: &ProjectedEvent) -> Option<LifecyclePhase<'_>> {
    if event.event_type != EventType::RuntimeLifecycleObserved {
        return None;
    }
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Runtime(payload) = payload.as_ref() else {
        return None;
    };
    let phase = payload.lifecycle_phase()?;
    Some(LifecyclePhase {
        kind: phase.kind().as_str(),
        decision: phase.decision().map(|word| word.as_str()),
        drill: phase.drill(),
    })
}

pub fn pause_moment(event: &ProjectedEvent) -> Option<PauseMoment> {
    if event.event_type != EventType::RuntimeLifecycleObserved {
        return None;
    }
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Runtime(payload) = payload.as_ref() else {
        return None;
    };
    moment_of(payload.outcome()?)
}

/// What a record's `outcome` says of a pause's life, by its top code's spelling, its values read as
/// a pause's receipt's cause is (`pause_answer`): `None` for any other code.
fn moment_of(outcome: &Outcome) -> Option<PauseMoment> {
    let cause = || outcome.causes().first().map(|link| link.outcome().code().as_str().to_owned());
    Some(match outcome.code().as_str() {
        PAUSE_STANDING => PauseMoment::Standing {
            stage: stage_value(outcome),
            in_the_way: in_the_way_value(outcome),
            cause: cause(),
        },
        PAUSE_SETTLED => PauseMoment::Settled,
        RESUME_WITHOUT_RECONNECT => PauseMoment::ResumedWithoutReconnect,
        PAUSE_KEPT_AT_SHUTDOWN => PauseMoment::KeptAtShutdown { stage: stage_value(outcome) },
        PAUSE_LIFTED_NOT_QUIET => {
            PauseMoment::LiftedNotQuiet { in_the_way: in_the_way_value(outcome), cause: cause() }
        }
        RESUME_WITHOUT_BACKEND => PauseMoment::ResumedWithoutBackend,
        RESUME_RECONNECT_DEFERRED => PauseMoment::ResumedReconnectDeferred,
        BATTLE_LEFT => PauseMoment::BattleLeft,
        BATTLE_LET_GO => PauseMoment::BattleLetGo,
        HAND_OVER_AT_DEADLINE => PauseMoment::HandOverAtDeadline { cause: cause() },
        _ => return None,
    })
}

/// The codes of the records the Runtime writes of an instance its device self-check made
/// unavailable, when it probes it again (Workflow #489 AVAIL-1, Runtime 0.12.76), the host's own
/// spellings (runtime-host `codes.rs` 277, 282 and 288 at f6e2cd26).
const PROBE_FAILED: &str = "instance_unavailable_probe_failed";
const PROBE_PASSED: &str = "instance_unavailable_probe_passed";
const AWAITING_PERSON: &str = "instance_unavailable_awaiting_person";
/// The code of the record of an instance whose own facts near their bound (Workflow #498, Runtime
/// 0.12.76), the host's own spelling (runtime-host `codes.rs` 3751 at f6e2cd26).
const FACT_SHARE_REACHED: &str = "fact_store_capacity_share_reached";
/// The `failure_code` a person is told with when a probe panicked (contract `codes.rs` 25,
/// `ContractCode::PanicCaught`; runtime-host `host/unavailable_probe.rs` 400-407 at f6e2cd26).
const PANIC_CAUGHT: &str = "panic_caught";
/// The value these records name a cause by (contract `outcome/keys.rs` 104 at f6e2cd26: a code,
/// which the public projection keeps).
const FAILURE_CODE: &str = "failure_code";
/// The codes of the records the Runtime writes of an entry-blocked instance, one whose runs fail
/// at their entry (Workflow #490 ENTRY-A, Runtime 0.12.77), the host's own spellings (runtime-host
/// `codes.rs` 305, 313 and 341 at 3285143f).
const ENTRY_AWAITING_PERSON: &str = "instance_entry_blocked_awaiting_person";
const ENTRY_RECOVERY_FAILED: &str = "instance_entry_blocked_recovery_failed";
const ENTRY_TASK_SET_ASIDE: &str = "instance_entry_task_set_aside_reported";
/// A task failing at its entry while nothing else runs on the instance (Runtime 0.12.144, E5 of
/// Workflow #490 ENTRY-A; runtime-host `codes.rs` 502 at 9a35798f).
const ENTRY_TASK_FAILING: &str = "instance_entry_task_failing_awaiting_person";
/// The value that says how such a recovery ended (contract `outcome/keys.rs` 942 at 3285143f: a
/// vocabulary token, `exhausted`, `update_dialog` or `worker_panicked`, runtime-host `codes.rs`
/// 3828-3840, which the public projection keeps).
const ENTRY_RECOVERY_END: &str = "entry_recovery_end";
/// The switch before a run of an instance failing in a row (Runtime 0.12.147, SWITCH-ALERT;
/// `contracts/outcome-codes/runtime-host.json` at 99b2a8d3), and the value that names the latest
/// failure's step (contract `outcome/keys.rs` 900: a vocabulary token, `foreground_read`, `stop`,
/// `startup_package` or `lease_renewal`, which the public projection keeps).
const SWITCH_FAILING: &str = "instance_switch_failing_awaiting_person";
const SWITCH_STEP: &str = "application_switch_step";
/// A breach of one run's own account (Runtime 0.12.149; `contracts/outcome-codes/runtime-host.json`
/// at 4e6780fd): only that run failed.
const BREACH_CONTAINED: &str = "contained_task_breach_contained";
/// The codes of the records the Runtime writes, from 0.12.100 on (#503 PACE), of a task that kept
/// failing on an instance through its longest waits and is set aside for its activity window; from
/// 0.12.103 on (#503 FACT-R) of a scope of the instance fact store at its bound that reclaimed facts
/// expired for more than seven days; and from 0.12.102 on (#503 MEM) of the automatic emulator
/// starts held while the host's available commit is below their reserve, of a commit read that
/// failed, and of the starts going on again. Each a `runtime.failed` record (runtime-host
/// `contracts/outcome-codes/runtime-host.json` at aa6765dd).
const TASK_FAILURE_SET_ASIDE: &str = "instance_task_failure_set_aside_reported";
const FACTS_RECLAIMED: &str = "fact_store_expired_facts_reclaimed";
const COMMIT_SHORT: &str = "emulator_autostart_commit_short";
const COMMIT_UNKNOWN: &str = "emulator_autostart_commit_unknown";
const COMMIT_READY: &str = "emulator_autostart_commit_ready";
/// The codes of the records the Runtime writes from 0.12.105 on (#503 MEM-R) when the host's
/// available commit stays below the relief line: it stopped one emulator that ran nothing, it
/// could stop none, and the episode ended (runtime-host `codes.rs` 198, 203 and 208 at a05d13d5).
/// Each a `runtime.failed` record, the first under the instance's links, the other two under the
/// system's (`contracts/outcome-codes/runtime-host.json` at a05d13d5).
const RELIEF_STOPPED: &str = "emulator_stopped_commit_short";
const RELIEF_UNAVAILABLE: &str = "emulator_relief_unavailable";
const RELIEF_ENDED: &str = "emulator_relief_ended";
/// The value that says why relief chose the instance it stopped (contract `outcome/keys.rs` 962 at
/// a05d13d5: a vocabulary token, `entry_blocked` or `idle`, `contracts/outcome-codes/catalog.json`
/// 11238-11253, which the public projection keeps).
const RELIEF_CAUSE: &str = "relief_cause";
/// The code of the record the Runtime writes from 0.12.108 on (#503 MEM-3) when the recovery
/// ladder's emulator restart, held at the start gate after its Stop, could not hand the stopped
/// instance to its idle wake and started the emulator anyway (runtime-host `codes.rs` 234 at
/// 5afab469): a `runtime.failed` record at warning under the instance's links, caused by what held
/// the start (runtime-host `codes.rs` 218 and 224: `recovery_emulator_start_commit_short` or
/// `recovery_emulator_start_behind_another`).
const RECOVERY_START_FORCED: &str = "recovery_emulator_start_hand_off_refused";
/// The codes of the records the Runtime writes when it composes a game's standard pack and finds a
/// rule its package does not fit, once per rule (contract `codes.rs` 547 and 556 at 5afab469;
/// runtime-host `host/standard_pack_schedule.rs` 2252 and 2309, recorded by
/// `host/standard_pack.rs` 697-711): a `runtime.lifecycle_observed` record at info under the
/// system's links, not a `runtime.failed` one. From 0.12.106 on, a rule names an outcome its
/// package does not declare; from 0.12.108 on, a rule that does not opt in to its dispatch's values
/// runs a package that presses a dialog's maximum, so it can never run under the scheduler. The
/// projection drops the game, the rule, the package and the paths.
const RULE_OUTCOME_UNDECLARED: &str = "standard_pack_rule_outcome_undeclared";
const RULE_MAXIMUM_NOT_OPTED_IN: &str = "standard_pack_rule_maximum_not_opted_in";
/// The code of the record the Runtime writes from 0.12.155 on (Workflow #511 HOSTDESK-HELD;
/// `contracts/outcome-codes/runtime-host.json` at 1f15b562) when a placement of the emulator host
/// program on the desktop `emulator_host.next_start` names was due before a start and the process
/// table held it: a `runtime.failed` record at warning under the instance, told once per word
/// within `emulator_host.placement_spacing_ms`, host-wide. The value that says what held it
/// (contract `outcome/keys.rs` 111 at 1f15b562: a vocabulary token, `host_placement_hold`, which
/// the public projection keeps); the projection drops the alias, both desktops and the images.
const PLACEMENT_HELD: &str = "emulator_host_placement_held";
const PLACEMENT_HOLD: &str = "placement_hold";
/// Workflow #526 rest withheld (Runtime 0.12.181; runtime-host `codes.rs:4024` at b621056f): an
/// instance whose idle action rests it, free long enough for its rest, that the idle check did
/// not rest, a `runtime.lifecycle_observed` record (phase `device_state_observed`) at warning
/// under the instance (`host/idle.rs:532-556, 982-990, 3164-3175`), once per idle stretch and again
/// when its word changes. Of its values the public projection keeps the vocabulary token
/// `idle_hold` (contract `outcome/keys.rs:1034`; its words runtime-host `codes.rs:4646-4694`); the
/// aliases, the task and the times it drops.
const REST_WITHHELD: &str = "instance_idle_rest_withheld";
const IDLE_HOLD: &str = "idle_hold";
/// The shadow measurement's judgment of an emulator instance's touch or capture channel
/// (Runtime 0.12.181; runtime-host `codes.rs:3755-3763` at b621056f, judged at
/// `performance/pacing.rs:753, 767, 796`, written at `host/performance.rs:140-176`): a
/// `runtime.failed` record under the instance, slow
/// (warning), still slow after its emulator started again (warning), back to normal (info). Of
/// their values the public projection keeps `signal_kind` (contract `outcome/keys.rs:634`,
/// `touch_response` or `capture_acquire`); the instance and the microseconds it drops.
const SIGNAL_SLOW: &str = "perf_signal_slow";
const SIGNAL_SLOW_UNRESOLVED: &str = "perf_signal_slow_unresolved";
const SIGNAL_RECOVERED: &str = "perf_signal_recovered";
const SIGNAL_KIND: &str = "signal_kind";
/// #503 MEM-5 (Runtime 0.12.191; runtime-host `codes.rs:195-214` at 17677bc6, written at
/// `host/emulator_autostart.rs:2615-2669`): the automatic emulator starts put off while the host's
/// available physical memory is below what a start asks for, once per such episode for the whole
/// host (warning); the memory back and the start going on (info); and the start going on all the
/// same after its longest wait (warning). Each a `runtime.failed` record under the instance; the
/// public projection drops the alias, the bytes and how long it lasted.
const MEMORY_SHORT: &str = "emulator_autostart_memory_short";
const MEMORY_READY: &str = "emulator_autostart_memory_ready";
const MEMORY_WAITED_OUT: &str = "emulator_autostart_memory_waited_out";
/// Workflow #526 standby (Runtime 0.12.192; runtime-host `codes.rs:4059-4069` at 17677bc6, written
/// at `host/idle.rs:648-669, 2688-2706, 3493-3507`): a rest of the instance on its standby package
/// did not leave it on that package's screen, and the package is set aside for a while; a
/// `runtime.lifecycle_observed` record (phase `device_state_observed`, the record at info, its
/// code a warning) under the instance, once per failure. Of its values the public projection keeps the vocabulary token
/// `standby_problem` (contract `outcome/keys.rs:1048-1051`; its words execution-kernel
/// `codes.rs:691-772`); the alias, the package, the count and the time it drops.
const STANDBY_SET_ASIDE: &str = "instance_idle_standby_set_aside";
const STANDBY_PROBLEM: &str = "standby_problem";
/// #524 509y: the records the Runtime writes of a task a settlement holds paused (0.12.163,
/// PAUSE-LOUD), and of a reading a successful run left unresolved or read again (0.12.161,
/// MARK-LOUD), each a `runtime.failed` record (`contracts/outcome-codes/runtime-host.json` at
/// 5a14adc3). Of their values the public projection keeps the vocabulary tokens and the codes:
/// `pause_cause` and `failure_code`, `reading_problem`; the task, the instance, the decision, the
/// reading's id and key, and `reading_misses` it drops (contract `outcome.rs` 933-939).
const PAUSE_HELD: &str = "policy_task_pause_held";
const READING_UNRESOLVED: &str = "contained_task_resource_reading_unresolved";
const READING_RECOVERED: &str = "contained_task_resource_reading_recovered";
const READING_PROBLEM: &str = "reading_problem";
/// Workflow #526 rest here (Runtime 0.12.193; runtime-host `codes.rs:4096-4126` at 36e96c4a): an
/// idle device shared by several applications that the idle check was to move to the member it is
/// told to rest on (`idle.rest_device_here`). The move failed (warning, `host/idle.rs:731-746`);
/// the member a failed move had stopped is not in front again (warning, `host/idle.rs:3368-3382`);
/// another application was in front right before a start (info, `host/idle.rs:3351-3363`). Each a
/// `runtime.lifecycle_observed` record (phase `device_state_observed`) at info under the instance
/// (`record_idle`, `host/idle.rs:4236-4252`). Of their values the public projection keeps
/// `operation` and the vocabulary token `idle_hold` (contract `outcome.rs:933-939`,
/// `outcome/keys.rs:1046`); the aliases, the counts, the time and the application it drops.
const REST_HERE_SET_ASIDE: &str = "instance_idle_rest_here_set_aside";
const REST_HERE_NOT_BACK: &str = "instance_idle_rest_here_not_back";
const REST_HERE_TAKEN: &str = "instance_idle_rest_here_taken_meanwhile";
/// The adb guard of an external step (Runtime 0.12.194; runtime-host `codes.rs:2286-2305` at
/// 36e96c4a, written at `host/external_adb.rs:336-380`): commands of the step's program the guard
/// refused, one record per subcommand and class (warning), and the machine's adb server another
/// process, or none, after the step (error; the step fails, `host/external_adb.rs:270-290`). Each
/// a `runtime.failed` record under the run (`host/external_step.rs:2497-2525`). Of their values the
/// public projection keeps `operation` and the vocabulary token `adb_refusal` (contract
/// `outcome/keys.rs:1119`, its words `external_adb.rs:74-93`); the runner, the subcommand, the
/// count and the processes it drops.
const ADB_COMMAND_REFUSED: &str = "external_adb_command_refused";
const ADB_SERVER_CHANGED: &str = "external_adb_server_changed";
const ADB_REFUSAL: &str = "adb_refusal";
/// What the Runtime records of the adb gate it keeps (Runtime 0.12.197; 85472454
/// `contracts/runtime-config.md:2768-2802`; adb-gate-link `codes.rs:7-38`, catalog
/// `contracts/outcome-codes/adb-gate-link.json`), and only while it keeps one, its adb server on a
/// port of its own: every ten seconds what there is, each a `runtime.lifecycle_observed` record of
/// the phase `device_state_observed` under the system's links, whose severity is its code's
/// (runtime-host `host/adb_gate.rs:489-516`). None of it is a failure of the Runtime's. Of their
/// values the public projection keeps the vocabulary words `adb_gate_refusal`, `adb_request` and
/// `adb_gate_trouble` (contract `outcome/keys.rs:1176-1181`, `outcome.rs:933-939`); who, which
/// process, the paths, the counts and the times it drops: who a refused program was is read from
/// the fact `provider.adb_gate` ([`adb_gate::whom`]).
const GATE_PROGRAM_REFUSED: &str = "adb_gate_program_refused";
const GATE_REFUSALS_COUNTED: &str = "adb_gate_refusals_counted";
const GATE_REFUSALS_OBSERVED: &str = "adb_gate_refusals_observed";
const GATE_SERVER_CLOSED: &str = "adb_gate_server_closed";
const GATE_SERVER_STARTED: &str = "adb_gate_server_started";
const GATE_SERVER_TAKEN_ON: &str = "adb_gate_server_taken_on";
const GATE_RELIEVED: &str = "adb_gate_relieved";
const GATE_NEWS_LOST: &str = "adb_gate_news_lost";
const GATE_NOT_STANDING: &str = "adb_gate_not_standing";
const GATE_SERVER_UNREADY: &str = "adb_gate_server_unready";
const GATE_REFUSAL: &str = "adb_gate_refusal";
const GATE_REQUEST: &str = "adb_request";
const GATE_TROUBLE: &str = "adb_gate_trouble";
/// Runtime 0.12.198 (75bcaa34; adb-gate-link `codes.rs:21-28, 47-49`, catalog
/// `contracts/outcome-codes/adb-gate-link.json`): the gate ended adb servers of a program on other
/// ports than adb's own again, counted, at most once an hour per program (info); it left what is, or
/// may be, another program's adb server on another port (warning, `adb_gate_trouble` why); each a
/// record of the gate's as the others (runtime-host `host/adb_gate.rs:590-618`). And it may not hold
/// the program of an external step to the one device the step lends (warning, `adb_gate_trouble`
/// why), a `runtime.failed` record under the run (`host/adb_gate.rs:541-546`,
/// `host/external_step.rs:2487-2520`), once at the step's start. Of their values the projection
/// keeps `adb_gate_trouble`; the process, the program, the port, the step and the runner it drops.
/// Since the same release a refusal of a program an external step started names what of the lent
/// device it asked beyond (`adb_refusal`, the adb guard's words, on `adb_gate_program_refused`,
/// `adb_gate_refusals_counted` and `adb_gate_refusals_observed`), which the projection keeps too.
const GATE_CLOSES_COUNTED: &str = "adb_gate_closes_counted";
const GATE_SERVER_LEFT: &str = "adb_gate_server_left";
const GATE_STEP_UNTOLD: &str = "adb_gate_step_untold";
/// Runtime 0.12.198 (75bcaa34; runtime-host `codes.rs:693-696`, written at
/// `host/performance.rs:263-295`): the disk capacity gate closed (error) and opened again (info),
/// each a `runtime.failed` record under the system's links. While it is closed no new work is let
/// in on any application: due tasks wait, each with `capacity_admission_refused` as its reason
/// (`fact_refresh.rs:440-484`). Of the closing's values the projection keeps `capacity_purposes`,
/// what the volume that closed it is used for (contract `outcome/keys.rs:1218`, a list of
/// `capacity_purpose` words, `performance/capacity.rs:11-37`); the bytes, the count and how long it
/// was closed it drops.
const CAPACITY_GATE_CLOSED: &str = "capacity_gate_closed";
const CAPACITY_GATE_OPENED: &str = "capacity_gate_opened";
const CAPACITY_PURPOSES: &str = "capacity_purposes";
/// Runtime 0.12.198 (75bcaa34; runtime-host `codes.rs:1933-1941`, written at
/// `host/device_link.rs:1327-1352`): the first device list of a phone's link watch told overdue came
/// after all (info), and a list has more lines than the one before it that name no device (warning).
/// Each a `runtime.lifecycle_observed` record (phase `device_link_observed`) under the system's links;
/// the projection drops the count.
const DEVICE_WATCH_RECOVERED: &str = "device_watch_recovered";
const DEVICE_WATCH_LINES_SKIPPED: &str = "device_watch_lines_skipped";
/// Runtime 0.12.198 (75bcaa34; display-adapter `codes.rs:26-32`, written at runtime-host
/// `host/display_calibration.rs:743-785`): a run's display calibration took the factor the places of
/// its marks gave (info), or that factor did not hold and the sweep's stands (info), each a
/// `runtime.lifecycle_observed` record (phase `device_state_observed`) under the run. Of the second's
/// values the projection keeps `display_problem` (why it did not hold) and `unmet_target_problem`
/// (why the target that kept the page from being recognised did, contract `outcome/keys.rs:800-802`,
/// its fifteen words `contracts/outcome-codes/catalog.json`, vocabulary `unmet_target_problem`); the
/// page, the target, the factors, the pixels and the score it drops.
const CALIBRATION_REFINED: &str = "display_calibration_refined";
const CALIBRATION_REFINEMENT_REFUSED: &str = "display_calibration_refinement_refused";
const DISPLAY_PROBLEM: &str = "display_problem";
const UNMET_TARGET_PROBLEM: &str = "unmet_target_problem";

/// One record the Runtime writes, from 0.12.76 on, of an instance unavailable to the scheduler by
/// its device self-check and probed again, or of an instance's own facts nearing their bound, and
/// from 0.12.77 on of an instance whose runs fail at their entry (the last three variants, whose
/// records are written as these are, `host/entry_blocks.rs` 1618-1651 at 3285143f): a
/// `runtime.failed` record linked to the instance (a probe's under the probe's own request links,
/// `host/unavailable_probe.rs` 785-787; one of the facts of an alias no registered instance has, to
/// none, `host/facts.rs` 711-721), whose outcome's code says which and whose severity is that
/// code's category (runtime-host `host/unavailable_probe.rs` 562-590, `record_unavailable`, and
/// `host/facts.rs` 698-749 at f6e2cd26; contract `event/envelope.rs` 583-594, `record_severity`),
/// so that the passed probe is an info and every other one a warning (an entry block's are written
/// at Warning, `host/entry_blocks.rs` 1631 at 3285143f), and so in the Errors tab (contract
/// `event/views.rs` 111). The ledger window reads it, as it reads a [`PauseMoment`], in the public
/// projection, which keeps of that outcome the code and of its values only the registered names,
/// `operation`, `failure_code` and an entry recovery's `entry_recovery_end` (contract
/// `outcome.rs` 931-939 and 1278-1308 at 3285143f), and drops `instance_id`, `attempts`,
/// `elapsed_ms`, `limit_ms`, `count`, `limit_count` and `next_occurrence_unix_ms` (contract
/// `outcome.rs` 931-939 and 1278-1308, `event/payload.rs` 13575 and 13702 at f6e2cd26): which
/// probe, for how long and when the next one is due, no row can say. `cause` is the record's
/// `failure_code`, a value of its own, not a cause of its outcome (`caused_by`), and absent when
/// the Runtime named none (`host/unavailable_probe.rs` 545-548, 897-900 and 909).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeNotice {
    /// `instance_unavailable_probe_failed` (warning): a probe of the instance, its device
    /// self-check only, did not pass, and the instance stays unavailable; one record per probe
    /// (runtime-host `codes.rs` 272-277; `host/unavailable_probe.rs` 903-914). `cause`: the
    /// self-check's failure, or the refusal of its claim.
    ProbeFailed { cause: Option<String> },
    /// `instance_unavailable_probe_passed` (info): a probe passed, and the instance is available
    /// to the scheduler again (`codes.rs` 278-282; `unavailable_probe.rs` 891-901). `cause`: why
    /// it had been unavailable.
    ProbePassed { cause: Option<String> },
    /// `instance_unavailable_awaiting_person` (warning): the instance stayed unavailable for
    /// `scheduling.unavailable_probe.attention_after_ms`, and a person is told, once per
    /// unavailability; the probes go on (`codes.rs` 283-288; `unavailable_probe.rs` 528-560).
    /// `cause`: why it is unavailable.
    AwaitingPerson { cause: Option<String> },
    /// The same code with the `failure_code` `panic_caught`: a probe of this unavailability
    /// panicked, and nothing probes the instance again until it leaves the unavailable ones (a
    /// passing self-check of a person's resume or self-check, a fence, the configuration) or the
    /// Runtime restarts; a person is told at once, unless this unavailability told one already
    /// (`unavailable_probe.rs` 114-118, 358-407).
    ProbesStopped,
    /// `fact_store_capacity_share_reached` (warning): the instance's own active facts reached 80%
    /// of its bound, once until they fall back under it; nothing is refused yet (`codes.rs`
    /// 3746-3751; `fact_store.rs` 151-153). A key the full bound has no room for is refused
    /// `fact_store_capacity_exceeded` (`codes.rs` 731).
    FactShareReached,
    /// `instance_entry_blocked_awaiting_person` (warning, Runtime 0.12.77, Workflow #490
    /// ENTRY-A): runs on the instance kept failing at their entry, with no run let in between, for
    /// `scheduling.unavailable_probe.attention_after_ms`, and a person is told, once per such
    /// stretch; the instance's candidates stay deferred (runtime-host `codes.rs` 300-305;
    /// `host/entry_blocks.rs` 1570-1587 and 1843-1854 at 3285143f). `cause`: the latest failure at
    /// the entry. The projection drops `elapsed_ms`, `limit_ms`, `task_id` and `decision_id`.
    EntryAwaitingPerson { cause: Option<String> },
    /// `instance_entry_blocked_recovery_failed` (warning): one of the block's own recoveries ended
    /// without recovering, once per block, and the instance stays blocked (`codes.rs` 306-313;
    /// `entry_blocks.rs` 1589-1616). `end`: how, the record's `entry_recovery_end`; after
    /// `exhausted` the block climbs again by itself, after `update_dialog` not in the stretch,
    /// after `worker_panicked` not in the block. `cause` as above. The projection drops
    /// `trigger_rule` and `next_occurrence_unix_ms`.
    EntryRecoveryFailed { end: Option<String>, cause: Option<String> },
    /// `instance_entry_task_set_aside_reported` (warning): a task kept failing at its entry on the
    /// instance although other runs got in, and is set aside there until its activity window
    /// ends; a person is told once per task, instance and window (`codes.rs` 333-341;
    /// `entry_blocks.rs` 1545-1568). Which task and until when, the projection drops (`task_id`,
    /// `window_end_unix_ms`, `count`, `limit_count`). `cause`: the failure that reached the
    /// threshold.
    EntryTaskSetAside { cause: Option<String> },
    /// `instance_entry_task_failing_awaiting_person` (warning, Runtime 0.12.144, E5 of Workflow
    /// #490 ENTRY-A): one task kept failing at its entry on the instance, with no run let in there
    /// since the first failure, for at least `scheduling.unavailable_probe.attention_after_ms`;
    /// a person is told once per such series, at a failure's settlement. The instance is not
    /// blocked by it, other tasks are tried as before, and the Runtime goes on trying the task at
    /// its intervals (runtime-host `host/entry_blocks.rs` 2230-2258 at 9a35798f; the catalogue
    /// entry, `contracts/outcome-codes/runtime-host.json` 1192-1219). Which task, how many times
    /// and for how long, the projection drops (`task_id`, `count`, `elapsed_ms`, `limit_ms`,
    /// `decision_id`, `observed_at_unix_ms`). `cause`: the latest failure.
    EntryTaskFailing { cause: Option<String> },
    /// `instance_switch_failing_awaiting_person` (warning, Runtime 0.12.147, SWITCH-ALERT): the
    /// switch that brings the instance's application to the front before a run failed at least
    /// twice in a row, for at least `scheduling.unavailable_probe.attention_after_ms`, and a person
    /// is told once per such series; nothing else follows, and no record says when the series ends
    /// (a switch or a run that succeeds, a resume, a restart), so it is a reminder of a moment, not
    /// a state (`contracts/outcome-codes/runtime-host.json` at 99b2a8d3). How many times and for
    /// how long, the projection drops (`count`, `elapsed_ms`, `limit_ms`). `step`: the latest
    /// failure's step (`application_switch_step`); `cause`: its own code.
    SwitchFailing { step: Option<String>, cause: Option<String> },
    /// `contained_task_breach_contained` (warning, Runtime 0.12.149): a check of what one run's
    /// kernel sent the host (the order, pairing, identity, count or size of its records), or of the
    /// host's own state of that run, failed; only that run ended, nothing is latched, and every
    /// later request of the run is answered with that failure; told once per run
    /// (`contracts/outcome-codes/runtime-host.json` at 4e6780fd). The projection drops `alias`.
    /// `cause`: the failed check's own code.
    BreachContained { cause: Option<String> },
    /// `instance_task_failure_set_aside_reported` (warning, Runtime 0.12.100, #503 PACE): a task
    /// kept failing on the instance through its longest waits while other runs succeeded, and is
    /// set aside until its activity window ends; a person is told once per task, instance and
    /// window. Which task and until when, the projection drops. `cause`: the failure that reached
    /// the threshold.
    TaskFailureSetAside { cause: Option<String> },
    /// `fact_store_expired_facts_reclaimed` (warning, Runtime 0.12.103, #503 FACT-R): a scope of
    /// the instance fact store was at its bound when a publication brought new keys, and facts
    /// expired for more than seven days were reclaimed to make room.
    FactsReclaimed,
    /// `emulator_autostart_commit_short` (warning, Runtime 0.12.102, #503 MEM): automatic emulator
    /// starts are held, the host's available commit being below the reserve a start requires; once
    /// per such episode for the whole host.
    CommitShort,
    /// `emulator_autostart_commit_unknown` (warning): the host's commit could not be read, so an
    /// automatic start goes on without the check; once per failing streak. `cause`: the read's
    /// failure.
    CommitUnknown { cause: Option<String> },
    /// `emulator_autostart_commit_ready` (info): the commit is back above the reserve and the held
    /// automatic start goes on.
    CommitReady,
    /// `emulator_stopped_commit_short` (warning, Runtime 0.12.105, #503 MEM-R): the host's
    /// available commit stayed below the relief line for the confirm time, and the Runtime stopped
    /// this instance's emulator, which ran nothing, by its idle action's stop; one emulator at a
    /// time. The instance sleeps and wakes by its idle wake, which the start gate holds until the
    /// commit is back at the reserve. `why`: the record's `relief_cause`, `entry_blocked` (blocked
    /// at its entry) or `idle` (idle between wakes). The projection drops the alias and the bytes.
    ReliefStopped { why: Option<String> },
    /// `emulator_relief_unavailable` (warning): the commit stayed below the line while emulators
    /// were on, and the Runtime could stop none of them, each running or held; once per episode.
    ReliefUnavailable,
    /// `emulator_relief_ended` (info): a sample read the commit back at or above the line, and the
    /// episode that told a person ends; what relief stopped stays stopped until its idle wake.
    ReliefEnded,
    /// `recovery_emulator_start_hand_off_refused` (warning, Runtime 0.12.108, #503 MEM-3): the
    /// recovery ladder stopped the instance's emulator to restart it, the start gate held the
    /// Start, and the instance could no longer be left asleep for its wake (a person's change of
    /// its emulator or idle settings, or a fence, since the Stop), so the emulator was started all
    /// the same, possibly beside another start or below the memory reserve. `held_by`: what held
    /// the Start, the record's cause, `recovery_emulator_start_commit_short` (memory below the
    /// reserve) or `recovery_emulator_start_behind_another` (another start under way).
    RecoveryStartForced { held_by: Option<String> },
    /// `standard_pack_rule_outcome_undeclared` (Runtime 0.12.106, #503 SPC-1): a rule of a game's
    /// standard pack names an outcome its package does not declare, so every dispatch of it is
    /// refused before it reaches the device; recorded once per rule when the game is composed.
    RuleOutcomeUndeclared,
    /// `standard_pack_rule_maximum_not_opted_in` (warning, Runtime 0.12.108, #506 S4): a rule does
    /// not opt in to its dispatch's values (`dispatch_parameters`) while its package presses a
    /// dialog's maximum, so every scheduled run of it is refused before it touches the device
    /// (`contained_task_spend_unbounded_refused`), nothing bought; recorded once per rule.
    RuleMaximumNotOptedIn,
    /// `emulator_host_placement_held` (warning, Runtime 0.12.155, Workflow #511 HOSTDESK-HELD):
    /// before a start of the instance's emulator, the emulator host program was to be put on the
    /// desktop the setting names, and something held it, so nothing was started or ended for it;
    /// the start went on, the host program where the vendor's command line brings it up. `hold`:
    /// what held it, the record's `placement_hold` (`emulator_running`, `busy_process`,
    /// `service_twice`, `host_ambiguous` or `changed_meanwhile`). Which desktops, and which
    /// programs ran, the projection drops.
    PlacementHeld { hold: Option<String> },
    /// `instance_idle_rest_withheld` (warning, Runtime 0.12.181, Workflow #526): the instance's
    /// idle action rests it, it was free long enough, and the idle check did not rest it. `hold`:
    /// what held it, the record's `idle_hold`. The record only says why; it changes nothing.
    RestWithheld { hold: Option<String> },
    /// `perf_signal_slow` (warning, Runtime 0.12.181): one channel of an emulator instance
    /// (`signal`, the record's `signal_kind`) stayed at or above its slow limit for its
    /// sustain time.
    ChannelSlow { signal: Option<String> },
    /// `perf_signal_slow_unresolved` (warning): the same channel still slow after the
    /// instance's emulator started again.
    ChannelSlowAfterRestart { signal: Option<String> },
    /// `perf_signal_recovered` (info): the channel judged slow stayed below its limit for its
    /// recover time; that episode ends.
    ChannelRecovered { signal: Option<String> },
    /// `emulator_autostart_memory_short` (warning, Runtime 0.12.191, #503 MEM-5): automatic
    /// emulator starts are put off, the host's available physical memory being below what a start
    /// asks for (`emulator_control.start_memory_reserve_bytes`); the one first in line waits, read
    /// again every 5 seconds, at most `emulator_control.start_memory_wait_ms`. Once per such
    /// episode for the whole host. A start by hand, any stop and the ladder's restart never wait.
    MemoryShort,
    /// `emulator_autostart_memory_ready` (info): the physical memory is back at or above that, and
    /// the start put off goes on.
    MemoryReady,
    /// `emulator_autostart_memory_waited_out` (warning): the start put off waited its longest time
    /// and goes on all the same, the memory still below what it asks for.
    MemoryWaitedOut,
    /// `instance_idle_standby_set_aside` (warning, Runtime 0.12.192, Workflow #526 standby): a rest
    /// on the instance's standby package (`idle.standby_package`) did not leave it on that
    /// package's screen; the package is set aside (10 minutes, doubled for each failure in a row,
    /// at most two hours) and the instance rests at home meanwhile. `problem`: why, the record's
    /// `standby_problem`: `run_failed` (its run did not complete), or a rule it breaks, so it was
    /// not run and nothing was sent.
    StandbySetAside { problem: Option<String> },
    /// `policy_task_pause_held` (warning, Runtime 0.12.163, PAUSE-LOUD): a settlement held a task
    /// of the instance paused, so it waits for a person; once per paused dispatch, also across
    /// restarts. `cause`: why, its `pause_cause`; `failure`: the failure, its `failure_code`.
    /// Which task, the projection drops: the card's line says it, from the schedule.
    PauseHeld { cause: Option<String>, failure: Option<String> },
    /// `contained_task_resource_reading_unresolved` (warning, Runtime 0.12.161, MARK-LOUD): a
    /// successful run left a reading it declares unresolved; the rest of the run stands.
    /// `problem`: the first such reading's `reading_problem`.
    ReadingUnresolved { problem: Option<String> },
    /// `contained_task_resource_reading_recovered` (info): a later successful run read it again.
    ReadingRecovered { problem: Option<String> },
    /// `instance_idle_rest_here_set_aside` (warning, Runtime 0.12.193, Workflow #526 rest here):
    /// the idle check's move of a device shared by several applications to this member, the one it
    /// is told to rest on, failed; the switch's own failure is recorded before it. The move is set
    /// aside for a while, and after the third failure since the device last worked, until it works
    /// again; how long, and how many tries are left, the projection drops.
    RestHereSetAside,
    /// `instance_idle_rest_here_not_back` (warning): a failed move had stopped this member, the
    /// one in front, and its one start after it did not put it back in front. `hold`: why the start
    /// was not tried, the record's `idle_hold`; none when it was tried and failed.
    RestHereNotBack { hold: Option<String> },
    /// `instance_idle_rest_here_taken_meanwhile` (info): right before the idle check started this
    /// member, another application was in front; it was started over it, which was neither stopped
    /// nor pressed. No failure. Which application, the projection drops.
    RestHereTakenMeanwhile,
    /// `external_adb_command_refused` (warning, Runtime 0.12.194): the adb guard refused commands
    /// of an external step's program; none of them reached adb, and the refusal fails nothing.
    /// `refusal`: why, the record's `adb_refusal`. Which command and how often, the projection
    /// drops.
    AdbCommandRefused { refusal: Option<String> },
    /// `external_adb_server_changed` (error, Runtime 0.12.194): after an external step the
    /// machine's adb server was another process, or none, so every device's adb connection was
    /// dropped; the step failed, and a scheduled task is held at this first failure.
    AdbServerChanged,
    /// `adb_gate_program_refused` (warning, Runtime 0.12.197): the adb gate refused a program for a
    /// reason it had not refused it for before; once per program and reason. `refusal`: why, the
    /// record's `adb_gate_refusal`; `request`: what it asked, its `adb_request`. Who it was, the
    /// projection drops: the fact `provider.adb_gate` names it. For everyone, whatever the
    /// developer declaration: this is where a person sees why another program's adb does not work.
    /// `beyond_lent` (Runtime 0.12.198): of a program an external step started, refused for asking
    /// something else than the one device the step lends it (`external_step`), what it asked, the
    /// record's `adb_refusal` in the adb guard's words.
    GateProgramRefused {
        refusal: Option<String>,
        request: Option<String>,
        beyond_lent: Option<String>,
    },
    /// `adb_gate_refusals_counted` (info): a program refused again, counted; at most once an hour
    /// per program and reason. `refusal` and `beyond_lent` as above, none for the programs counted
    /// together.
    GateRefusalsCounted { refusal: Option<String>, beyond_lent: Option<String> },
    /// `adb_gate_refusals_observed` (info): the same of a program the gate let through though it
    /// would have refused it, its mode being `observe`.
    GateRefusalsObserved { refusal: Option<String>, beyond_lent: Option<String> },
    /// `adb_gate_server_closed` (warning): the gate ended an adb server that was not the real one:
    /// on adb's own port, to have it, or (Runtime 0.12.198) another program's on any other port, the
    /// first of that program.
    GateServerClosed,
    /// `adb_gate_closes_counted` (info, Runtime 0.12.198): the gate ended a program's adb servers on
    /// other ports again, counted; at most once an hour per program.
    GateClosesCounted,
    /// `adb_gate_server_left` (warning, Runtime 0.12.198): on another port than adb's own the gate
    /// left what is, or may be, another program's adb server; two servers may take a phone on USB
    /// from each other. `trouble`: why it left it, its `adb_gate_trouble`
    /// (`elsewhere_close_refused`, `elsewhere_untold`). Once a day at most per program and reason.
    GateServerLeft { trouble: Option<String> },
    /// `adb_gate_step_untold` (warning, Runtime 0.12.198): at an external step's start the gate may
    /// not hold the step's program to the one device it is lent; the step runs on. `trouble`: why,
    /// its `adb_gate_trouble` (the gate's own troubles, `job_unnamed` or `job_unseen`).
    GateStepUntold { trouble: Option<String> },
    /// `adb_gate_server_started` (info): it had the installation's adb start the real server.
    GateServerStarted,
    /// `adb_gate_server_taken_on` (info): it found the real server running and went on with it.
    GateServerTakenOn,
    /// `adb_gate_relieved` (info): a new gate took an earlier one's place; the adb server ran on,
    /// and other programs' connections through the earlier one were ended.
    GateRelieved,
    /// `adb_gate_news_lost` (warning): the gate had no room to keep some of what it did or
    /// refused until the Runtime recorded it.
    GateNewsLost,
    /// `adb_gate_not_standing` (warning): for half a minute the gate has not answered, or not
    /// had adb's own port. `trouble`: what is in the way, its `adb_gate_trouble`. While it does not
    /// answer, nothing it refuses is recorded.
    GateNotStanding { trouble: Option<String> },
    /// `adb_gate_server_unready` (warning): for half a minute the real adb server has not listened
    /// on its port. `trouble` as above.
    GateServerUnready { trouble: Option<String> },
    /// `capacity_gate_closed` (error, Runtime 0.12.198): a volume the Runtime writes to has less
    /// free space than the hard line, or its free space cannot be read, and no new work is let in on
    /// any application until it opens; due tasks wait. `purposes`: what that volume is used for,
    /// the record's `capacity_purposes`, in its order (empty when it names none).
    CapacityGateClosed { purposes: Vec<String> },
    /// `capacity_gate_opened` (info): every such volume has enough free space again; the waiting
    /// tasks go on at the next evaluation.
    CapacityGateOpened,
    /// `device_watch_recovered` (info, Runtime 0.12.198): the first device list of the phones'
    /// link watch, told overdue, came after all; each phone's link is read again.
    DeviceWatchRecovered,
    /// `device_watch_lines_skipped` (warning): a device list of the watch has more lines naming no
    /// device than the one before it; they are left out, and no phone's link changes for them.
    DeviceWatchLinesSkipped,
    /// `display_calibration_refined` (info, Runtime 0.12.198): a run's display calibration took
    /// the factor the places of its marks gave in place of the one its sweep placed; the second
    /// frame is still to verify it.
    CalibrationRefined,
    /// `display_calibration_refinement_refused` (info): that factor did not hold on the same frame,
    /// so the sweep's stands, as if there had been none. `problem`: why, its `display_problem`;
    /// `unmet`: where the page was not recognised under it, why the target that kept it from being
    /// recognised did, its `unmet_target_problem`.
    CalibrationRefinementRefused { problem: Option<String>, unmet: Option<String> },
}

impl RuntimeNotice {
    /// The record's code, as the wire spells it.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ProbeFailed { .. } => PROBE_FAILED,
            Self::ProbePassed { .. } => PROBE_PASSED,
            Self::AwaitingPerson { .. } | Self::ProbesStopped => AWAITING_PERSON,
            Self::FactShareReached => FACT_SHARE_REACHED,
            Self::EntryAwaitingPerson { .. } => ENTRY_AWAITING_PERSON,
            Self::EntryRecoveryFailed { .. } => ENTRY_RECOVERY_FAILED,
            Self::EntryTaskSetAside { .. } => ENTRY_TASK_SET_ASIDE,
            Self::EntryTaskFailing { .. } => ENTRY_TASK_FAILING,
            Self::SwitchFailing { .. } => SWITCH_FAILING,
            Self::BreachContained { .. } => BREACH_CONTAINED,
            Self::TaskFailureSetAside { .. } => TASK_FAILURE_SET_ASIDE,
            Self::FactsReclaimed => FACTS_RECLAIMED,
            Self::CommitShort => COMMIT_SHORT,
            Self::CommitUnknown { .. } => COMMIT_UNKNOWN,
            Self::CommitReady => COMMIT_READY,
            Self::ReliefStopped { .. } => RELIEF_STOPPED,
            Self::ReliefUnavailable => RELIEF_UNAVAILABLE,
            Self::ReliefEnded => RELIEF_ENDED,
            Self::RecoveryStartForced { .. } => RECOVERY_START_FORCED,
            Self::RuleOutcomeUndeclared => RULE_OUTCOME_UNDECLARED,
            Self::RuleMaximumNotOptedIn => RULE_MAXIMUM_NOT_OPTED_IN,
            Self::PlacementHeld { .. } => PLACEMENT_HELD,
            Self::RestWithheld { .. } => REST_WITHHELD,
            Self::ChannelSlow { .. } => SIGNAL_SLOW,
            Self::ChannelSlowAfterRestart { .. } => SIGNAL_SLOW_UNRESOLVED,
            Self::ChannelRecovered { .. } => SIGNAL_RECOVERED,
            Self::MemoryShort => MEMORY_SHORT,
            Self::MemoryReady => MEMORY_READY,
            Self::MemoryWaitedOut => MEMORY_WAITED_OUT,
            Self::StandbySetAside { .. } => STANDBY_SET_ASIDE,
            Self::PauseHeld { .. } => PAUSE_HELD,
            Self::ReadingUnresolved { .. } => READING_UNRESOLVED,
            Self::ReadingRecovered { .. } => READING_RECOVERED,
            Self::RestHereSetAside => REST_HERE_SET_ASIDE,
            Self::RestHereNotBack { .. } => REST_HERE_NOT_BACK,
            Self::RestHereTakenMeanwhile => REST_HERE_TAKEN,
            Self::AdbCommandRefused { .. } => ADB_COMMAND_REFUSED,
            Self::AdbServerChanged => ADB_SERVER_CHANGED,
            Self::GateProgramRefused { .. } => GATE_PROGRAM_REFUSED,
            Self::GateRefusalsCounted { .. } => GATE_REFUSALS_COUNTED,
            Self::GateRefusalsObserved { .. } => GATE_REFUSALS_OBSERVED,
            Self::GateServerClosed => GATE_SERVER_CLOSED,
            Self::GateServerStarted => GATE_SERVER_STARTED,
            Self::GateServerTakenOn => GATE_SERVER_TAKEN_ON,
            Self::GateRelieved => GATE_RELIEVED,
            Self::GateNewsLost => GATE_NEWS_LOST,
            Self::GateNotStanding { .. } => GATE_NOT_STANDING,
            Self::GateServerUnready { .. } => GATE_SERVER_UNREADY,
            Self::GateClosesCounted => GATE_CLOSES_COUNTED,
            Self::GateServerLeft { .. } => GATE_SERVER_LEFT,
            Self::GateStepUntold { .. } => GATE_STEP_UNTOLD,
            Self::CapacityGateClosed { .. } => CAPACITY_GATE_CLOSED,
            Self::CapacityGateOpened => CAPACITY_GATE_OPENED,
            Self::DeviceWatchRecovered => DEVICE_WATCH_RECOVERED,
            Self::DeviceWatchLinesSkipped => DEVICE_WATCH_LINES_SKIPPED,
            Self::CalibrationRefined => CALIBRATION_REFINED,
            Self::CalibrationRefinementRefused { .. } => CALIBRATION_REFINEMENT_REFUSED,
        }
    }
}

/// Whether a record of `event_type` may carry a notice: a `runtime.failed` record, or a
/// `runtime.lifecycle_observed` one, which is how the two findings of a standard pack's rules are
/// recorded.
fn carries_notice(event_type: &EventType) -> bool {
    *event_type == EventType::RuntimeFailed || *event_type == EventType::RuntimeLifecycleObserved
}

/// The notice `event` records ([`RuntimeNotice`]), read as [`pause_moment`] reads a record: a
/// `runtime.failed` or `runtime.lifecycle_observed` record ([`carries_notice`]) of the Runtime's
/// family whose public projection's outcome has one of the fifty-seven codes on top (the ten of the
/// adb gate's since Runtime 0.12.197, under the system's links; since 0.12.198 three more of the
/// gate's, the disk capacity gate's two, the phones' link watch's two and the display calibration's
/// two). Any other
/// record is none, every other `runtime.failed` among them (the scheduler driver's
/// `contained_task_cancelled` after a stopped run), and shows as before; a pause's life, which is
/// a lifecycle record too, is read first ([`pause_moment`]).
pub fn runtime_notice(event: &ProjectedEvent) -> Option<RuntimeNotice> {
    if !carries_notice(&event.event_type) {
        return None;
    }
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Runtime(payload) = payload.as_ref() else {
        return None;
    };
    notice_of(payload.outcome()?)
}

/// What a record's `outcome` notices, by its top code's spelling, its cause its `failure_code`:
/// `None` for any other code.
fn notice_of(outcome: &Outcome) -> Option<RuntimeNotice> {
    let cause = outcome.value(FAILURE_CODE).and_then(|value| value.as_str()).map(str::to_owned);
    let word =
        |key: &str| outcome.value(key).and_then(|value| value.as_str()).map(str::to_owned);
    Some(match outcome.code().as_str() {
        PROBE_FAILED => RuntimeNotice::ProbeFailed { cause },
        PROBE_PASSED => RuntimeNotice::ProbePassed { cause },
        AWAITING_PERSON if cause.as_deref() == Some(PANIC_CAUGHT) => RuntimeNotice::ProbesStopped,
        AWAITING_PERSON => RuntimeNotice::AwaitingPerson { cause },
        FACT_SHARE_REACHED => RuntimeNotice::FactShareReached,
        ENTRY_AWAITING_PERSON => RuntimeNotice::EntryAwaitingPerson { cause },
        ENTRY_RECOVERY_FAILED => {
            let end = outcome.value(ENTRY_RECOVERY_END).and_then(|value| value.as_str());
            RuntimeNotice::EntryRecoveryFailed { end: end.map(str::to_owned), cause }
        }
        ENTRY_TASK_SET_ASIDE => RuntimeNotice::EntryTaskSetAside { cause },
        ENTRY_TASK_FAILING => RuntimeNotice::EntryTaskFailing { cause },
        SWITCH_FAILING => {
            let step = outcome.value(SWITCH_STEP).and_then(|value| value.as_str());
            RuntimeNotice::SwitchFailing { step: step.map(str::to_owned), cause }
        }
        BREACH_CONTAINED => RuntimeNotice::BreachContained { cause },
        TASK_FAILURE_SET_ASIDE => RuntimeNotice::TaskFailureSetAside { cause },
        FACTS_RECLAIMED => RuntimeNotice::FactsReclaimed,
        COMMIT_SHORT => RuntimeNotice::CommitShort,
        COMMIT_UNKNOWN => RuntimeNotice::CommitUnknown { cause },
        COMMIT_READY => RuntimeNotice::CommitReady,
        RELIEF_STOPPED => {
            let why = outcome.value(RELIEF_CAUSE).and_then(|value| value.as_str());
            RuntimeNotice::ReliefStopped { why: why.map(str::to_owned) }
        }
        RELIEF_UNAVAILABLE => RuntimeNotice::ReliefUnavailable,
        RELIEF_ENDED => RuntimeNotice::ReliefEnded,
        RECOVERY_START_FORCED => {
            let held_by = outcome.causes().first().map(|link| link.outcome().code().as_str());
            RuntimeNotice::RecoveryStartForced { held_by: held_by.map(str::to_owned) }
        }
        RULE_OUTCOME_UNDECLARED => RuntimeNotice::RuleOutcomeUndeclared,
        RULE_MAXIMUM_NOT_OPTED_IN => RuntimeNotice::RuleMaximumNotOptedIn,
        PLACEMENT_HELD => {
            let hold = outcome.value(PLACEMENT_HOLD).and_then(|value| value.as_str());
            RuntimeNotice::PlacementHeld { hold: hold.map(str::to_owned) }
        }
        REST_WITHHELD => {
            let hold = outcome.value(IDLE_HOLD).and_then(|value| value.as_str());
            RuntimeNotice::RestWithheld { hold: hold.map(str::to_owned) }
        }
        SIGNAL_SLOW | SIGNAL_SLOW_UNRESOLVED | SIGNAL_RECOVERED => {
            let signal =
                outcome.value(SIGNAL_KIND).and_then(|value| value.as_str()).map(str::to_owned);
            match outcome.code().as_str() {
                SIGNAL_SLOW => RuntimeNotice::ChannelSlow { signal },
                SIGNAL_SLOW_UNRESOLVED => RuntimeNotice::ChannelSlowAfterRestart { signal },
                _ => RuntimeNotice::ChannelRecovered { signal },
            }
        }
        MEMORY_SHORT => RuntimeNotice::MemoryShort,
        MEMORY_READY => RuntimeNotice::MemoryReady,
        MEMORY_WAITED_OUT => RuntimeNotice::MemoryWaitedOut,
        STANDBY_SET_ASIDE => {
            let problem = outcome.value(STANDBY_PROBLEM).and_then(|value| value.as_str());
            RuntimeNotice::StandbySetAside { problem: problem.map(str::to_owned) }
        }
        PAUSE_HELD => {
            let why = outcome.value(PAUSE_CAUSE).and_then(|value| value.as_str());
            RuntimeNotice::PauseHeld { cause: why.map(str::to_owned), failure: cause }
        }
        READING_UNRESOLVED | READING_RECOVERED => {
            let problem =
                outcome.value(READING_PROBLEM).and_then(|value| value.as_str()).map(str::to_owned);
            if outcome.code().as_str() == READING_UNRESOLVED {
                RuntimeNotice::ReadingUnresolved { problem }
            } else {
                RuntimeNotice::ReadingRecovered { problem }
            }
        }
        REST_HERE_SET_ASIDE => RuntimeNotice::RestHereSetAside,
        REST_HERE_NOT_BACK => {
            let hold = outcome.value(IDLE_HOLD).and_then(|value| value.as_str());
            RuntimeNotice::RestHereNotBack { hold: hold.map(str::to_owned) }
        }
        REST_HERE_TAKEN => RuntimeNotice::RestHereTakenMeanwhile,
        ADB_COMMAND_REFUSED => {
            let refusal = outcome.value(ADB_REFUSAL).and_then(|value| value.as_str());
            RuntimeNotice::AdbCommandRefused { refusal: refusal.map(str::to_owned) }
        }
        ADB_SERVER_CHANGED => RuntimeNotice::AdbServerChanged,
        GATE_PROGRAM_REFUSED => RuntimeNotice::GateProgramRefused {
            refusal: word(GATE_REFUSAL),
            request: word(GATE_REQUEST),
            beyond_lent: word(ADB_REFUSAL),
        },
        GATE_REFUSALS_COUNTED => RuntimeNotice::GateRefusalsCounted {
            refusal: word(GATE_REFUSAL),
            beyond_lent: word(ADB_REFUSAL),
        },
        GATE_REFUSALS_OBSERVED => RuntimeNotice::GateRefusalsObserved {
            refusal: word(GATE_REFUSAL),
            beyond_lent: word(ADB_REFUSAL),
        },
        GATE_SERVER_CLOSED => RuntimeNotice::GateServerClosed,
        GATE_SERVER_STARTED => RuntimeNotice::GateServerStarted,
        GATE_SERVER_TAKEN_ON => RuntimeNotice::GateServerTakenOn,
        GATE_RELIEVED => RuntimeNotice::GateRelieved,
        GATE_NEWS_LOST => RuntimeNotice::GateNewsLost,
        GATE_NOT_STANDING => RuntimeNotice::GateNotStanding { trouble: word(GATE_TROUBLE) },
        GATE_SERVER_UNREADY => RuntimeNotice::GateServerUnready { trouble: word(GATE_TROUBLE) },
        GATE_CLOSES_COUNTED => RuntimeNotice::GateClosesCounted,
        GATE_SERVER_LEFT => RuntimeNotice::GateServerLeft { trouble: word(GATE_TROUBLE) },
        GATE_STEP_UNTOLD => RuntimeNotice::GateStepUntold { trouble: word(GATE_TROUBLE) },
        CAPACITY_GATE_CLOSED => RuntimeNotice::CapacityGateClosed {
            purposes: outcome
                .value(CAPACITY_PURPOSES)
                .and_then(|value| value.as_array())
                .map(|words| {
                    words.iter().filter_map(|word| word.as_str()).map(str::to_owned).collect()
                })
                .unwrap_or_default(),
        },
        CAPACITY_GATE_OPENED => RuntimeNotice::CapacityGateOpened,
        DEVICE_WATCH_RECOVERED => RuntimeNotice::DeviceWatchRecovered,
        DEVICE_WATCH_LINES_SKIPPED => RuntimeNotice::DeviceWatchLinesSkipped,
        CALIBRATION_REFINED => RuntimeNotice::CalibrationRefined,
        CALIBRATION_REFINEMENT_REFUSED => RuntimeNotice::CalibrationRefinementRefused {
            problem: word(DISPLAY_PROBLEM),
            unmet: word(UNMET_TARGET_PROBLEM),
        },
        _ => return None,
    })
}

/// A pause lifted by hand (Runtime 0.12.183, `runtime-client` 36; contract
/// `policy-suspension.md`, "A lift by hand", at b621056f): the record the Runtime writes once per
/// paused dispatch a person lifted, a `policy.planning_signal_observed` of kind `goal_missed` whose
/// outcome is `policy_task_pause_released` (info), with `pause_cause`, `failure_code` and
/// `lift_reason`. Of its values the public projection keeps the vocabulary tokens and the codes;
/// the task, the instance and the decision it drops.
const PAUSE_RELEASED: &str = "policy_task_pause_released";
const LIFT_REASON: &str = "lift_reason";

/// A record of a held task a person lifted ([`pause_released`]): why it had been held, its
/// `pause_cause`; the word of why it was lifted, its `lift_reason`; the failure, its
/// `failure_code`. Which task, the projection drops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseReleased {
    pub cause: Option<String>,
    pub reason: Option<String>,
    pub failure: Option<String>,
}

/// The lift `event` records, if it is one: a `policy.planning_signal_observed` record whose public
/// projection's outcome is `policy_task_pause_released`. Any other record is none.
pub fn pause_released(event: &ProjectedEvent) -> Option<PauseReleased> {
    if event.event_type != EventType::PolicyPlanningSignalObserved {
        return None;
    }
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Policy(payload) = payload.as_ref() else {
        return None;
    };
    let outcome = payload.outcome()?;
    if outcome.code().as_str() != PAUSE_RELEASED {
        return None;
    }
    let word = |key: &str| outcome.value(key).and_then(|value| value.as_str()).map(str::to_owned);
    Some(PauseReleased {
        cause: word(PAUSE_CAUSE),
        reason: word(LIFT_REASON),
        failure: word(FAILURE_CODE),
    })
}

/// Workflow #515 ACIPB-WIRE fix round 1 (Runtime ed6d713b `contracts/device-binding.md:251-263`):
/// the two codes an Android handset whose touch is ACIPB refuses an input with, nothing sent, of
/// no ladder class (runtime-host `codes.rs:2074-2092`), and the value that says why
/// (`acipb_problem`, contract `outcome/keys.rs:607`, a vocabulary token, which the public
/// projection keeps, contract `outcome.rs:931-940, 1278-1309`).
const ACIPB_FRAME_REQUIRED: &str = "input_acipb_frame_required";
const ACIPB_UNSUPPORTED: &str = "input_acipb_unsupported";
const ACIPB_PROBLEM: &str = "acipb_problem";

/// An input an Android handset's ACIPB touch refused before anything was pressed (Workflow #515
/// ACIPB-WIRE fix round 1, Runtime ed6d713b): denied at the input's admission, before its intent,
/// on the request's `command.rejected` (runtime-host `host/input.rs:187-201`), or refused the same
/// way by the touch's session after the admission, on its `input.failed` whose effect is not
/// performed (`host/input.rs:512-551`), both through `acipb_input_refusal` (`host/input.rs:
/// 61-82`). A run that holds such a press ends there each time, and no recovery ladder starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcipbRefusal {
    /// `input_acipb_frame_required`: a coordinate input that rests on no frame the Runtime
    /// committed (`acipb_problem` `frame_missing`); else `input_acipb_unsupported`, an input this
    /// touch does not perform.
    pub frame_required: bool,
    /// The record's `acipb_problem` (device `codes.rs:530-540`): `frame_missing`, or
    /// `point_outside` (a point outside the frame the input rests on), `plan_unusable` (a press
    /// held as long as the session's idle time less a second, or longer), `key_unsupported` (a
    /// key other than back) or `text_unsupported` (a text); a word this console has no name for
    /// as it is. `None` when the record names none.
    pub problem: Option<String>,
}

impl AcipbRefusal {
    /// The refusal's code, as the wire spells it.
    pub fn code(&self) -> &'static str {
        if self.frame_required {
            ACIPB_FRAME_REQUIRED
        } else {
            ACIPB_UNSUPPORTED
        }
    }

    /// The refusal `code` is, without its problem: for a record that names one as the failure it
    /// tells of (a notice's `failure_code`). `None` for any other code.
    pub fn of_code(code: &str) -> Option<Self> {
        let frame_required = match code {
            ACIPB_FRAME_REQUIRED => true,
            ACIPB_UNSUPPORTED => false,
            _ => return None,
        };
        Some(Self { frame_required, problem: None })
    }
}

/// The ACIPB refusal `event` records ([`AcipbRefusal`]): a `command.rejected` or `input.failed`
/// record whose public projection's outcome has one of the two codes, on top or under it. Any
/// other record is none.
pub fn acipb_refusal(event: &ProjectedEvent) -> Option<AcipbRefusal> {
    if event.event_type != EventType::CommandRejected && event.event_type != EventType::InputFailed
    {
        return None;
    }
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let (PublicEventPayload::Command(payload) | PublicEventPayload::Input(payload)) =
        payload.as_ref()
    else {
        return None;
    };
    acipb_of(payload.outcome()?)
}

/// The first node of `outcome`, it or one it links, depth first, with one of the two codes.
fn acipb_of(outcome: &Outcome) -> Option<AcipbRefusal> {
    let frame_required = match outcome.code().as_str() {
        ACIPB_FRAME_REQUIRED => true,
        ACIPB_UNSUPPORTED => false,
        _ => return outcome.causes().iter().find_map(|link| acipb_of(link.outcome())),
    };
    let problem = outcome.value(ACIPB_PROBLEM).and_then(|value| value.as_str()).map(str::to_owned);
    Some(AcipbRefusal { frame_required, problem })
}

/// What a pause's failure says of it, by the Runtime's own receipt of it the client kept
/// ([`RuntimeClientError::received_receipt`]), as the Lab tells its own apart (Runtime
/// `crates/lab-ops/src/scheduling.rs` 207-234, `failed_pause`, at 1067dfaf).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailedPause {
    /// Nothing was set ([`PauseOutcome::Refused`]).
    Refused,
    /// A person's pause failed in its stages, which lifts nothing ([`PauseOutcome::Failed`]).
    Failed,
    /// No receipt of the Runtime's: whether it was made is not known.
    Unanswered,
}

/// The receipt's `state` and the code `code` its outcome has on top: `Denied` set nothing, and so
/// did a `Failed` whose code is the refused record of the pauses; any other `Failed` lifted
/// nothing; no receipt says nothing.
fn failed_pause(state: Option<RuntimeReceiptState>, code: Option<&str>) -> FailedPause {
    match state {
        Some(RuntimeReceiptState::Denied) => FailedPause::Refused,
        Some(_) if code == Some(PAUSE_PERSIST_FAILED) => FailedPause::Refused,
        Some(_) => FailedPause::Failed,
        None => FailedPause::Unanswered,
    }
}

/// One person's global pause: a fresh person's connection, one `PauseScheduling`,
/// and the connection let go. The global pause drains nothing and answers at once,
/// and the Runtime does not use its drain timeout, which it still validates: the
/// lowest it takes keeps the wait for a receipt that does not come the shortest
/// (that timeout, the checkpoint grace and the io timeout). Sent once, whatever comes
/// back; what to show after it is a read on another connection.
///
/// Every failure after the connection that is no refusal counts as unconfirmed, not
/// only those the client calls uncertain: a failed write may have got the frame out.
pub fn pause_global(root: &Path) -> PauseOutcome {
    pause(root, SchedulingPauseScope::Global, CONSOLE_PAUSE_ALL)
}

/// One person's pause of the one account `instance_alias`: as [`pause_global`], a fresh
/// person's connection, one `PauseScheduling` of that instance's scope with this console's
/// own reason ([`CONSOLE_PAUSE_ACCOUNT`]) and the same drain timeout, and the connection let
/// go; sent once, whatever comes back. An instance pause does use that timeout: a run of the
/// account still in flight once it has passed is asked to stop at its next checkpoint, and the
/// Runtime answers once the device is handed back or, at the latest, at the end of its caller's
/// time, that timeout and the checkpoint grace (1 s and 30 s; runtime-host
/// `host/contained_task.rs` 1383-1393 at 1067dfaf), with what was still in the way
/// ([`PauseOutcome::Standing`]); the client waits for the receipt that long and its io timeout
/// besides (runtime-client `client.rs` 7041-7057). A fixture instance's is a refusal
/// (`fixture_execution_scope_forbidden`), and so is an alias the Runtime does not know.
pub fn pause_account(root: &Path, instance_alias: &str) -> PauseOutcome {
    let scope = SchedulingPauseScope::Instance { instance_alias: instance_alias.to_owned() };
    pause(root, scope, CONSOLE_PAUSE_ACCOUNT)
}

/// One `PauseScheduling` of `scope` with `reason`, for both of the above: a person's pause,
/// `stand`, sent with the receipt's outcome kept (`pause_scheduling_as`, runtime-client
/// `client.rs` 1844-1884 at 1067dfaf; `pause_scheduling` sends the same mode and lets the outcome
/// go). A Runtime before 0.12.73 (`runtime-client` 11 or lower) cannot decode the request and
/// ends the connection without a receipt (1850-1851): unconfirmed.
fn pause(root: &Path, scope: SchedulingPauseScope, reason: &str) -> PauseOutcome {
    let reason = match SchedulingPauseReason::new(reason) {
        Ok(reason) => reason,
        Err(error) => {
            return PauseOutcome::NotSent(ClientFailure {
                code: error.code().spelling(),
                operation: PAUSE_SCHEDULING,
                runtime_code: None,
                host: None,
            })
        }
    };
    let client = match OnlineSource::connect_as_person(root) {
        Ok(client) => client,
        Err(error) => return PauseOutcome::NotSent(ClientFailure::from(error)),
    };
    let answer = client.pause_scheduling_as(
        scope,
        reason,
        MIN_SCHEDULING_PAUSE_DRAIN_TIMEOUT_MS,
        SchedulingPauseMode::Stand,
    );
    match answer {
        Ok(answer) => match answer.result {
            RuntimeResult::SchedulingPaused { revision, .. } => {
                pause_answer(revision, &answer.outcome)
            }
            // The client checks the result itself and gives back no other.
            _ => PauseOutcome::Unconfirmed(ClientFailure {
                code: RUNTIME_RESULT_UNEXPECTED,
                operation: PAUSE_SCHEDULING,
                runtime_code: None,
                host: None,
            }),
        },
        Err(error) => {
            let failed = failed_pause(
                error.received_receipt().map(RuntimeReceipt::state),
                error.receipt_outcome().map(|outcome| outcome.code().as_str()),
            );
            let failure = ClientFailure::from(error);
            match failed {
                FailedPause::Refused => PauseOutcome::Refused(failure),
                FailedPause::Failed => PauseOutcome::Failed(failure),
                FailedPause::Unanswered => PauseOutcome::Unconfirmed(failure),
            }
        }
    }
}

/// The longest the Runtime takes, once it has one person's pause of one account
/// ([`pause_account`]), to show it in `Status` (runtime-host `host/policy_dispatch.rs` 3809-3862,
/// at 1067dfaf, the Runtime this console pins). Its deadlines are taken first (3813); then it
/// records the pauses, which the ledger's writer answers within `LEDGER_WRITER_REPLY_WAIT_MS`
/// (10 s; contract `runtime.rs` 154-159; the record at 3844), and sets the pause, stage
/// `draining`, in the table `Status` reads right after (3848-3854), before any of its stages runs.
/// From then on a person's pause is never lifted by the Runtime, a failed stage's included
/// (3911-3946; `contracts/scheduling-pause.md` 197-209): only a person's resume lifts it. So this
/// is all there is to wait for: a pause a read showed and that is gone again was lifted by a
/// resume ([`PauseVerdict::LiftedLater`]), and one no read showed did not hold, its request lost
/// (a Runtime before 0.12.73 drops it undecoded, runtime-client `client.rs` 1850-1851). The
/// locks it waits for on the way have no bound in the source, so this bounds no pause: only one
/// no read showed is taken as not held, and not before this long after its press
/// ([`pause_verdict`]).
pub const ACCOUNT_PAUSE_SETTLES: Duration = Duration::from_millis(LEDGER_WRITER_REPLY_WAIT_MS);

/// The same of one person's global pause ([`pause_global`]): it drains nothing, and holds once
/// the pauses are recorded (`policy_dispatch.rs` 3774-3808), within `LEDGER_WRITER_REPLY_WAIT_MS`
/// (10 s). Nothing lifts it again but a resume.
pub const GLOBAL_PAUSE_SETTLES: Duration = Duration::from_millis(LEDGER_WRITER_REPLY_WAIT_MS);

/// How many `Status` reads landed after the answer that said nothing are watched, at least, before
/// a pause none of them showed is taken as not held ([`pause_verdict`]). Counted from that answer,
/// not from the press: the client waits for a pause's receipt up to the drain timeout, the
/// checkpoint grace and its io timeout (1 s, 30 s and the default 5 s; runtime-client `client.rs`
/// 1859-1872, 7041-7057, 90 and 185, at 1067dfaf), longer than a pause takes to show, so an answer
/// that said nothing may land past [`GLOBAL_PAUSE_SETTLES`] and [`ACCOUNT_PAUSE_SETTLES`], with the
/// pause not yet recorded. Each read counted was begun after that answer (the workbench lets go of
/// a read begun before a write's answer), so three of them are three looks at the Runtime after
/// it, past either time.
pub const PAUSE_WATCH_READS: u32 = 3;

/// The longest a pause whose answer said nothing is watched while the reads show it on its way,
/// draining or handing its device back ([`PauseSeen::Staging`]): ten minutes from the press. A
/// person's pause that a read shows on its way is moved on by the Runtime only to held, its device
/// handed back, or not at all until a person resumes it: past its caller's time the host carries
/// its stages on with no bound (`policy_dispatch.rs` 1266-1296; `contracts/scheduling-pause.md`
/// 225-238), and a close it could not confirm leaves it handing its device back, not tried again
/// (1309-1320). One has been seen lifted 107 s after its press (UI-PF1), on a Runtime before
/// 0.12.73, which still lifted a pause whose stage failed. A pause still on its way at ten minutes
/// is past anything the console has seen, and it is no longer said to be watched, nor confirmed,
/// but left to what the card shows.
/// This is the default; the settings file's `pause_watch_minutes` may set another
/// (`acui_model::tuning`), which `pause_verdict` and the console's watch go by.
pub const PAUSE_WATCH_LIMIT: Duration = acui_model::tuning::DEFAULT.pause_watch();

/// What one `Status` shows of the scope of a pause whose answer said nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseSeen {
    /// No pause holds there.
    Absent,
    /// An instance pause still draining its runs or handing its device back
    /// ([`PauseStage::Draining`], [`PauseStage::Paused`]): the Runtime carries it on to held by
    /// itself, and nothing but a person's resume lifts it.
    Staging,
    /// A pause that holds: an instance pause with its device handed back
    /// ([`PauseStage::Released`]), or the global pause, which has no stage.
    Holds,
    /// A pause another party set there, with a reason other than the one pressed: never this
    /// press's, whatever its stage.
    Other,
}

impl PauseSeen {
    /// What `pause`, the pause of the scope as a `Status` reported it, shows of the pause pressed
    /// with `reason` ([`CONSOLE_PAUSE_ALL`], [`CONSOLE_PAUSE_ACCOUNT`]).
    pub fn of(pause: Option<&PauseFact>, reason: &str) -> Self {
        match pause {
            None => Self::Absent,
            Some(pause) if pause.reason != reason => Self::Other,
            Some(pause) => match pause.stage {
                Some(PauseStage::Draining | PauseStage::Paused) => Self::Staging,
                Some(PauseStage::Released) | None => Self::Holds,
            },
        }
    }
}

/// What the `Status` reads after a pause whose answer said nothing come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseVerdict {
    /// Nothing yet: the next read is to be watched.
    Watching,
    /// The pause holds: confirmed late.
    Held,
    /// It does not hold: no read showed it, so it was never recorded.
    NotHeld,
    /// It held, a read having shown it, and is gone: a person's resume lifted it since, as nothing
    /// else lifts a person's pause (Runtime 0.12.73). No failure.
    LiftedLater,
    /// Still on its way at [`PAUSE_WATCH_LIMIT`]: neither held nor not, and left to the card.
    StillStaging,
    /// Another party's pause holds there: the press is not its, and the card says whose it is.
    Overtaken,
}

/// The verdict of the reads after a pause whose answer said nothing, the newest showing `seen` of
/// its scope: `shown` is whether an earlier one showed a pause there, `reads` how many reads have
/// landed since that answer, the newest included, `watched` how long it is since the press, and
/// `settles` how long the Runtime takes to show such a pause ([`ACCOUNT_PAUSE_SETTLES`],
/// [`GLOBAL_PAUSE_SETTLES`]). The stage says it, not a time:
///
/// - a pause that holds (handed back, or the global one) holds, confirmed late;
/// - one on its way (draining or handing its device back) gets no verdict, the Runtime moving it
///   on by itself, until [`PAUSE_WATCH_LIMIT`] from the press, when it is still on its way;
/// - none, after a read showed one, held and was lifted later by a person's resume;
/// - none, and none shown yet, did not hold only once both [`PAUSE_WATCH_READS`] reads have
///   landed since the answer and `settles` has passed since the press, the later of the two, or
///   at [`PAUSE_WATCH_LIMIT`] from the press however few have;
/// - another party's pause there overtakes the press: it is left to the card, which names it.
///
/// It is the verdict of every read, not of the first only: a later read that shows otherwise
/// gives another, which the caller says instead.
pub fn pause_verdict(
    seen: PauseSeen,
    shown: bool,
    reads: u32,
    watched: Duration,
    settles: Duration,
) -> PauseVerdict {
    let limit = acui_model::tuning::get().pause_watch();
    match seen {
        PauseSeen::Other => PauseVerdict::Overtaken,
        PauseSeen::Holds => PauseVerdict::Held,
        PauseSeen::Staging if watched >= limit => PauseVerdict::StillStaging,
        PauseSeen::Staging => PauseVerdict::Watching,
        PauseSeen::Absent if shown => PauseVerdict::LiftedLater,
        // At the end of the watch, however few reads have landed: the watch ends on a verdict.
        PauseSeen::Absent if watched >= limit => PauseVerdict::NotHeld,
        PauseSeen::Absent if reads >= PAUSE_WATCH_READS && watched >= settles => {
            PauseVerdict::NotHeld
        }
        PauseSeen::Absent => PauseVerdict::Watching,
    }
}

/// The settings to change in one `ConfigureSettings`, all of them or none. Only this file
/// can spell one, so nothing outside it holds a key or the wire's shape.
#[derive(Debug, Clone)]
pub struct ConfigEdit(Vec<ConfigSettingChange>);

impl ConfigEdit {
    /// Every setting of the preset `name` of the table `read` holds; `None` when it holds
    /// none by that name. A setting the preset leaves unwritten is a change without a
    /// value, which the crate's `changes` decides.
    pub fn apply_preset(read: &ConfigRead, name: &str) -> Option<Self> {
        let preset = read.preset.as_ref().ok()?;
        Some(Self(preset.table.get(name)?.changes()))
    }

    /// Every setting a preset sets, back to its value in the configuration file: a change
    /// without a value drops the online one.
    pub fn preset_back_to_file() -> Self {
        Self(
            presets::MEMBERS
                .iter()
                .map(|member| ConfigSettingChange { key: member.key.to_owned(), value: None })
                .collect(),
        )
    }

    /// How many tasks run at once, as an online value. The Runtime alone knows the range,
    /// and says it when it refuses one.
    pub fn concurrent_runs(runs: i64) -> Self {
        Self(vec![ConfigSettingChange {
            key: pacing::MAX_CONCURRENT_RUNS.to_owned(),
            value: Some(runs.into()),
        }])
    }

    /// How many tasks run at once, back to the configuration file's value, or to no limit
    /// when the file names none: the key has no default.
    pub fn concurrent_runs_back_to_file() -> Self {
        Self(vec![ConfigSettingChange {
            key: pacing::MAX_CONCURRENT_RUNS.to_owned(),
            value: None,
        }])
    }

    /// #524 509z: where the emulator host program's next start belongs, the foreground or the
    /// background (`emulator_host.next_start`, settable while the Runtime runs, taken at the host
    /// program's next start), as an online value.
    pub fn host_next_start(background: bool) -> Self {
        Self(vec![ConfigSettingChange {
            key: HOST_NEXT_START.to_owned(),
            value: Some(crate::host_desk::next_start_word(background).into()),
        }])
    }

    /// How many days an evidence frame nobody confirmed reading is kept, as an online value.
    /// The Runtime alone knows the range, and says it when it refuses one.
    pub fn evidence_days(days: i64) -> Self {
        Self(vec![ConfigSettingChange {
            key: EVIDENCE_MAX_AGE_DAYS.to_owned(),
            value: Some(days.into()),
        }])
    }

    /// The same, back to the configuration file's value, or to the default when the file
    /// names none.
    pub fn evidence_days_back_to_file() -> Self {
        Self(vec![ConfigSettingChange { key: EVIDENCE_MAX_AGE_DAYS.to_owned(), value: None }])
    }

    /// Whether it changes an instance's backends ([`ConfigEdit::backends`]): the Runtime switches
    /// that device before it answers, so the answer takes as long as the switch, which the
    /// client waits `BACKEND_SWITCH_WAIT_MS` and its io timeout for ([`backends::switch_wait`]),
    /// and an answer lost is an [`backends::UnconfirmedSwitch`]'s, not another change's.
    pub fn switches_backends(&self) -> bool {
        self.0.iter().any(|change| is_instance_backend_key(&change.key))
    }

    /// What it changes, keys and values as the wire has them: for the log only.
    pub fn line(&self) -> String {
        self.0
            .iter()
            .map(|change| match &change.value {
                // The adb gate's list names programs by their paths, which have the user's folder
                // name in them: how many, not which.
                Some(serde_json::Value::Array(entries)) if adb_gate::names_programs(&change.key) => {
                    format!("{} = {} programs", change.key, entries.len())
                }
                Some(value) => format!("{} = {value}", change.key),
                None => format!("{} back to the file", change.key),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// What became of one [`configure`].
#[derive(Debug, Clone)]
pub enum ConfigOutcome {
    /// The changes hold. `version` is the settings' version after them, absent from a
    /// Runtime before 0.12.36. The values to show are a read's, not this answer's: a
    /// cleared key without a file value comes back as the text "null".
    Applied { version: Option<u64> },
    /// The settings are at another version than the one named, and nothing changed.
    /// `current` is only for the log: it comes without the values, so what is sent next
    /// is based on a snapshot read, which has both.
    Conflict { current: Option<u64> },
    /// The Runtime answered and changed nothing.
    Refused(ConfigRefusal),
    /// No connection, so nothing was sent.
    NotSent(ClientFailure),
    /// Sent, or perhaps sent, and nothing says what became of it. It is not sent again.
    ///
    /// Of a change that [`ConfigEdit::switches_backends`] the Runtime may still be switching
    /// the device, and moves the settings' version only once it commits, at the switch's end:
    /// a snapshot at the version it was based on then says nothing yet. That is a
    /// [`backends::UnconfirmedSwitch`], judged as its own says, never as any other change.
    Unconfirmed(ClientFailure),
}

/// One refusal: why, for its words, and for the log only what the Runtime said and the key
/// it named.
#[derive(Debug, Clone)]
pub struct ConfigRefusal {
    pub why: RefusalWhy,
    pub failure: ClientFailure,
    pub key: Option<String>,
    /// HS-U: of a change of an instance's backends, what the refusal says of them beyond `why`.
    /// `None` for any other change, and for a refusal that says nothing of them.
    pub backend: Option<backends::BackendRefusal>,
}

/// Why the Runtime refused a change of settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusalWhy {
    /// The value does not do: how, and the range of a bounded key.
    Value { problem: ValueProblem, range: Option<(i64, i64)> },
    /// The key cannot change while the Runtime runs.
    NotSettable,
    /// This Runtime has no such key.
    UnknownKey,
    /// The request's shape is wrong: this program's fault.
    BadRequest,
    /// The Runtime could not save the change.
    NotSaved,
    /// This Runtime does not take a change made this way.
    Unsupported,
    /// Runtime 0.12.171 (Workflow #515 CONFIG-PREFLIGHT): a record the change would write is past
    /// its bound, checked before anything is recorded or switched, so nothing changed and the
    /// Runtime runs on (`runtime_fact_record_list_too_large`; Runtime 805c45b7
    /// `contracts/runtime-config.md:2948`). `count` against `limit`: the record's rows against
    /// 256, or its widest row's fields against 64.
    AtLimit { record: LimitRecord, count: Option<i64>, limit: Option<i64> },
    /// Any other refusal: its code is in the failure.
    Other,
}

/// Which record a [`RefusalWhy::AtLimit`] names, by its `fact_key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitRecord {
    /// `host.config_overrides`: the settings changed while the Runtime runs.
    Overrides,
    /// `config.parameters.<section>`: that section of the configuration.
    Section(String),
    /// Another key, or none: as the answer gave it.
    Other(Option<String>),
}

/// How a value does not do; the rest of the Runtime's list concerns sections nothing here
/// writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueProblem {
    WrongType,
    OutOfRange,
    SectionCheck,
    /// The section's check of how long an instance has no task before it rests at home: under
    /// `auto` it is longer than the gap from which the game is closed ([`rest_gap`]). A change of
    /// that gap meets it, and one of the idle action that brings `auto` back.
    RestPastClose,
    RepeatedKey,
    /// `start_emulator` on for an instance whose emulator the Runtime cannot start: one not bound
    /// by discovery (Workflow #429 R-3, 0.12.39).
    DiscoveryBindingRequired,
    Other,
}

const VALUE_INVALID: &str = ConfigCode::ConfigValueInvalid.as_str();
const KEY_NOT_SETTABLE: &str = ConfigCode::ConfigKeyNotSettable.as_str();
const KEY_UNKNOWN: &str = ConfigCode::ConfigKeyUnknown.as_str();
const WRONG_TYPE: &str = ConfigValueProblem::WrongType.as_str();
const OUT_OF_RANGE: &str = ConfigValueProblem::OutOfRange.as_str();
const SECTION_CHECK: &str = ConfigValueProblem::SectionCheck.as_str();
const REPEATED_KEY: &str = ConfigValueProblem::RepeatedKey.as_str();
const DISCOVERY_BINDING_REQUIRED: &str = ConfigValueProblem::DiscoveryBindingRequired.as_str();
/// The contract's and the host's own spellings, of crates this one does not use.
const INVALID_CONFIGURE_SETTINGS: &str = "invalid_configure_settings";
const OVERRIDES_PERSIST_FAILED: &str = "host_config_overrides_persist_failed";
const FACT_LIST_TOO_LARGE: &str = "runtime_fact_record_list_too_large";
const NOT_IMPLEMENTED: &str = "not_implemented";
const VERSION_CONFLICT: &str = "fact_observation_version_conflict";
/// What a refusal's outcome says beyond its code.
const CURRENT_VERSION: &str = "current_version";
const CONFIG_KEY: &str = "config_key";
const VALUE_PROBLEM: &str = "config_value_problem";
const RANGE_MIN: &str = "range_min";
const RANGE_MAX: &str = "range_max";
const FACT_KEY: &str = "fact_key";
const COUNT: &str = "count";
const LIMIT_COUNT: &str = "limit_count";

/// One person's change of settings: a fresh person's connection, one `ConfigureSettings`
/// based on the settings' version `expected` when there is one, and the connection let
/// go. Sent once, whatever comes back.
///
/// Only this connection asks for the full receipt: the console's default keeps no key, no
/// problem and no range, and no cause of a refused switch of backends.
///
/// A change of an instance's backends switches that device before the Runtime answers: the
/// client then waits for the receipt the contract's `BACKEND_SWITCH_WAIT_MS` and the io timeout
/// ([`backends::switch_wait`]), where any other change answers at once. It waits on the caller's
/// thread, so that is never the event loop's. That wait is the Runtime's worst case of the whole
/// switch, but a session close has no source bound and a ledger writer may be configured above
/// its default: the client may give up, or its connection fail, while the switch goes on, and its
/// unconfirmed answer is then a [`backends::UnconfirmedSwitch`]'s.
pub fn configure(root: &Path, edit: &ConfigEdit, expected: Option<u64>) -> ConfigOutcome {
    let connected = runtime_connection(configure_config(root));
    let client = match connected {
        Ok(client) => client,
        Err(error) => return ConfigOutcome::NotSent(ClientFailure::from(error)),
    };
    match client.configure_settings(edit.0.clone(), expected) {
        Ok(configured) => ConfigOutcome::Applied { version: configured.config_version },
        Err(error) => configure_failed(error, edit.switches_backends()),
    }
}

/// The client configuration of [`configure`]'s connection: a person's, asking for the full
/// receipt, at the client's default io timeout. A device's operation takes the same, at its own
/// io timeout ([`device::DEVICE_IO`]).
fn configure_config(root: &Path) -> RuntimeClientConfig {
    RuntimeClientConfig::new(root, RuntimeChannel::Ui, EventActor::User, EventSource::Ui)
        .with_detail(Detail::Full)
}

/// The io timeout of [`configure`]'s connection, which the client adds to the receipt wait of a
/// switch of backends ([`backends::switch_wait`]): read from the same configuration, whose state
/// root plays no part in it, so that it is the client's default and not a copy of it.
fn configure_io_timeout() -> Duration {
    configure_config(Path::new("")).io_timeout()
}

/// A failure after the connection that is no refusal counts as unconfirmed, as for
/// [`pause_global`]: a failed write may have got the frame out. So does a refusal that
/// halted the host: a change the ledger took and the section record it then refused stops
/// the Runtime, and the next start restores it. A refusal of a change that `switches_backends`
/// says what it says of them too. Its unconfirmed answer is the caller's to judge as a switch
/// ([`backends::UnconfirmedSwitch`]): the caller knows what it asked for, and has to judge so
/// as well a switch whose write's thread panicked, which brings no answer here at all.
fn configure_failed(error: RuntimeClientError, switches_backends: bool) -> ConfigOutcome {
    if !error.projection().is_some_and(|refusal| !refusal.fatal) {
        return ConfigOutcome::Unconfirmed(ClientFailure::from(error));
    }
    let answer = error.receipt_outcome();
    let top = answer.map_or("", |outcome| outcome.code().as_str());
    if top == VERSION_CONFLICT {
        let current = answer
            .and_then(|outcome| outcome.value(CURRENT_VERSION))
            .and_then(|value| value.as_u64());
        return ConfigOutcome::Conflict { current };
    }
    let why = why_of(top, answer);
    let key = refused_key(answer).map(str::to_owned);
    let backend = if switches_backends { backends::refusal(top, answer) } else { None };
    ConfigOutcome::Refused(ConfigRefusal { why, failure: ClientFailure::from(error), key, backend })
}

/// Why a change of settings was refused, by the refusal's code and its values.
fn why_of(top: &str, answer: Option<&Outcome>) -> RefusalWhy {
    match top {
        VALUE_INVALID => RefusalWhy::Value {
            problem: value_problem(answer),
            range: receipt_integer(answer, RANGE_MIN).zip(receipt_integer(answer, RANGE_MAX)),
        },
        KEY_NOT_SETTABLE => RefusalWhy::NotSettable,
        KEY_UNKNOWN => RefusalWhy::UnknownKey,
        INVALID_CONFIGURE_SETTINGS => RefusalWhy::BadRequest,
        OVERRIDES_PERSIST_FAILED => RefusalWhy::NotSaved,
        NOT_IMPLEMENTED => RefusalWhy::Unsupported,
        FACT_LIST_TOO_LARGE => RefusalWhy::AtLimit {
            record: limit_record(answer),
            count: receipt_integer(answer, COUNT),
            limit: receipt_integer(answer, LIMIT_COUNT),
        },
        _ => RefusalWhy::Other,
    }
}

/// The record a `runtime_fact_record_list_too_large` names, by its `fact_key`.
fn limit_record(answer: Option<&Outcome>) -> LimitRecord {
    let key = answer.and_then(|outcome| outcome.value(FACT_KEY)).and_then(|value| value.as_str());
    match key {
        Some(key) if key == CONFIG_OVERRIDES_FACT_KEY => LimitRecord::Overrides,
        Some(key) => key.strip_prefix(CONFIG_PARAMETERS_FACT_PREFIX).map_or_else(
            || LimitRecord::Other(Some(key.to_owned())),
            |section| LimitRecord::Section(section.to_owned()),
        ),
        None => LimitRecord::Other(None),
    }
}

/// The key a refusal names.
fn refused_key(answer: Option<&Outcome>) -> Option<&str> {
    answer?.value(CONFIG_KEY)?.as_str()
}

fn value_problem(answer: Option<&Outcome>) -> ValueProblem {
    let problem = answer
        .and_then(|outcome| outcome.value(VALUE_PROBLEM))
        .and_then(|value| value.as_str());
    match problem {
        Some(WRONG_TYPE) => ValueProblem::WrongType,
        Some(OUT_OF_RANGE) => ValueProblem::OutOfRange,
        Some(SECTION_CHECK) if refused_key(answer).is_some_and(rest_gap::is_gap_key) => {
            ValueProblem::RestPastClose
        }
        Some(SECTION_CHECK) => ValueProblem::SectionCheck,
        Some(REPEATED_KEY) => ValueProblem::RepeatedKey,
        Some(DISCOVERY_BINDING_REQUIRED) => ValueProblem::DiscoveryBindingRequired,
        Some(_) | None => ValueProblem::Other,
    }
}

fn receipt_integer(answer: Option<&Outcome>, key: &str) -> Option<i64> {
    answer?.value(key)?.as_i64()
}

/// One answered `Status`. `epoch` and `pid` are of the connection's
/// `runtime-info.json`, `epoch` as the wire spells it.
#[derive(Debug, Clone)]
pub struct LiveSnapshot {
    /// When the request for this ledger head began, not when the UI received it.
    pub started: Instant,
    pub pid: u32,
    pub epoch: String,
    pub global_pause: Option<PauseFact>,
    /// #524 509z: where the emulator host program runs and where its next start belongs; `None`
    /// when the status reports no `emulator_host`.
    pub host: Option<crate::host_desk::HostDesk>,
    pub instances: Vec<InstanceLive>,
    /// The ledger's committed head when the Runtime sampled the status
    /// (`ledger_committed_head`, 0 for an empty ledger): where the picture's lookup
    /// starts down from. Absent when the status states no source; the picture then
    /// asks nothing until a status states one.
    pub ledger_head: Option<u64>,
    /// Workflow #526 standby read: whether this status asked the standbys, and whether it got
    /// them (each on its row, [`InstanceLive::standby`]) or the idle check was busy.
    pub standby: standby_state::StandbyAnswer,
}

/// One registered instance as that `Status` reported it.
#[derive(Debug, Clone)]
pub struct InstanceLive {
    pub alias: String,
    pub instance_id: String,
    /// The same id in the wire's own type, which nothing outside this crate reads:
    /// what the picture's pages ask by ([`preview::PreviewLane`]). The contract gives
    /// the id no reading from text, so it is kept as the status gave it.
    pub key: InstanceKey,
    /// Absent when the host runs without policy inputs.
    pub game_id: Option<String>,
    pub pause: Option<PauseFact>,
    /// Read-only evidence tied to this exact Status row, never a resume target.
    pub takeover: Option<takeover::Takeover>,
    pub fence: Option<FenceFact>,
    /// The instance's recovery ladder holds instead of climbing.
    pub ladder_busy: bool,
    /// Absent while it does nothing the vocabulary names, and always from a
    /// Runtime before 0.12.36: not an error.
    pub activity: Option<ActivityFact>,
    /// When the Runtime last read the instance's emulator as not running, in unix ms;
    /// absent when it last read it running or holds no reading (`unknown`). A reading of
    /// discovery, of an emulator's control or of the emulator watch's poll, so it may be
    /// stale: a condition of the picture's refresh and of the device's buttons, whose reason
    /// says when it was seen, never shown as what holds now.
    pub emulator_off: Option<u64>,
    /// When the Runtime last read the instance's emulator as running, in unix ms, read as
    /// `emulator_off` is: absent when it last read it not running or holds no reading.
    pub emulator_on: Option<u64>,
    /// It drives a device of its own (`backend_provenance` `physical_device`), an emulator or a
    /// handset, where a fixture's simulation does not: what the self-check and the game's
    /// buttons are drawn for. A status that states no provenance counts as none (`unstated`).
    pub physical: bool,
    /// Which of its emulator's controls the Runtime offers: those its capability profile has
    /// available. Every instance that drives a device of its own has a profile, but only a
    /// discovery-bound MuMu instance's has `instance.start`, `instance.stop` and
    /// `instance.restart` available; a handset's and an emulator's named by its address have
    /// them unavailable, and a fixture has no profile: each is offered none. A status that
    /// states no profile counts as offering none (`unstated`).
    pub emulator_controls: EmulatorControls,
    /// What the status left out of what `physical` and `emulator_controls` are read from.
    pub unstated: Unstated,
    /// Workflow #526 standby read: how its standby stands, when the status asked and got it; kept
    /// from the status before while the idle check was busy ([`standby_state::carry`]).
    pub standby: Option<standby_state::Standby>,
}

/// Which of an instance's emulator's controls the Runtime offers (`instance.start`,
/// `instance.stop`, `instance.restart` of its capability profile): each of the emulator's
/// buttons by its own ([`device::DeviceOp`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EmulatorControls {
    pub start: bool,
    pub stop: bool,
    pub restart: bool,
}

/// What a status left out of what [`InstanceLive::physical`] and
/// [`InstanceLive::emulator_controls`] are read from, so that it counts as no device, or no
/// control: for the log only. A Runtime states every instance's provenance, and a capability
/// profile of every instance that drives a device of its own (only a fixture has none), so
/// either left out of such an instance is out of the ordinary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unstated {
    /// No `backend_provenance`.
    pub provenance: bool,
    /// No `capabilities`.
    pub capabilities: bool,
}

/// An instance's id as the wire types it, opaque outside this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstanceKey(InstanceId);

#[cfg(windows)]
impl InstanceKey {
    /// The exact instance the selected row's status named, for a video window.
    pub(crate) const fn instance_id(self) -> InstanceId {
        self.0
    }
}

/// Evidence for the empty window button only. A normal lookup uses a head from
/// Status; even a new lookup can be reading a snapshot from before a refresh.
#[derive(Default)]
pub struct EmptyLookup {
    through: Option<(InstanceKey, u64)>,
    refresh: RefreshBarrier,
}

#[derive(Default, PartialEq, Eq)]
enum RefreshBarrier {
    #[default]
    Clear,
    Refreshing,
    After(Instant),
    Unresolved,
}

impl EmptyLookup {
    pub fn permits(&self, key: InstanceKey) -> bool {
        self.refresh == RefreshBarrier::Clear && self.through.is_some_and(|(id, _)| id == key)
    }

    pub fn refreshing(&mut self) {
        if self.refresh != RefreshBarrier::Unresolved {
            self.refresh = RefreshBarrier::Refreshing;
        }
    }

    pub fn settled(&mut self, at: Instant, not_executed: bool) {
        // Neither a later miss nor a later denial can settle a capture, a failure
        // or a lost answer. Actual pictures still use the regular image path.
        if !not_executed {
            self.refresh = RefreshBarrier::Unresolved;
        } else if self.refresh != RefreshBarrier::Unresolved {
            self.refresh = RefreshBarrier::After(at);
        }
    }

    pub fn missed(&mut self, key: InstanceKey, status_started: Instant, head: u64) {
        match self.refresh {
            RefreshBarrier::Refreshing | RefreshBarrier::Unresolved => return,
            RefreshBarrier::After(at) if status_started <= at => return,
            _ => {}
        }
        self.through = Some((key, head));
        self.refresh = RefreshBarrier::Clear;
    }

    /// Only a complete, empty interval of the ordinary poll is passed here.
    /// It can extend, but never replace, the original lookup of this instance.
    pub fn polled(&mut self, key: InstanceKey, started: Instant, after: u64, head: u64) -> bool {
        let Some((id, through)) = self.through else { return false };
        if key != id || after > through || head < through {
            return false;
        }
        self.through = Some((key, head));
        if matches!(self.refresh, RefreshBarrier::After(at) if started > at) {
            self.refresh = RefreshBarrier::Clear;
            return true;
        }
        false
    }
}

/// An instance's resource fence: the code of the failure behind it, and whether it
/// now waits for a person. The backend open whose failure caused it, which a switch of the
/// instance's backends remedies, is [`FenceFact::failed_open`] (`backends`, which spells the
/// self-check's failures).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FenceFact {
    pub cause: String,
    pub awaiting_person: bool,
}

/// What an instance does now. `policy_run` and `direct_run` always name a package. `run`: the
/// request of what it does (`request_id`), the run's identity a stop of it names (UI-3e2, UI-3e3),
/// which a `direct_run` and a `policy_run` always state; never shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityFact {
    pub kind: ActivityKind,
    pub package_id: Option<String>,
    pub run: Option<RunKey>,
}

/// A run's identity as the wire types it, its request's id, opaque outside this crate as
/// [`InstanceKey`] is: what a stop of the run names ([`stop::stop_run`]), compared and copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunKey(RequestId);

impl RunKey {
    /// The request's id as the wire spells it: for the technical log only, never shown.
    pub fn line(&self) -> String {
        code(&self.0)
    }
}

/// `InstanceActivityKind`, a closed vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    PolicyRun,
    DirectRun,
    HostRun,
    Reconnect,
    Selfcheck,
    EmulatorControl,
    Ladder,
}

/// One answered `ScheduleExplanation`. `evaluated` is false before the first
/// evaluated cycle after a start, when `rows` is empty; an instance the latest
/// evaluation decided nothing for has no row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainRead {
    pub epoch: String,
    pub evaluated: bool,
    /// By instance alias.
    pub rows: BTreeMap<String, InstanceExplain>,
}

/// An instance's one not-running row. `why` is its reason code, which the words
/// shown are chosen by, never shown itself; so are `gap` and `hold`, the reason's
/// `benefit_gap` and `pool_line_hold` when it has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceExplain {
    pub why: String,
    pub gap: Option<String>,
    pub hold: Option<String>,
    /// #524 509y: of a task a failure holds paused (`policy_task_paused`), why it holds it, its
    /// `pause_cause`, when the reason gives one (a pause from before its failure was recorded gives
    /// none).
    pub pause: Option<String>,
    /// The task of the row, its first due candidate's; none with no due row
    /// (`due_task_missing`), which names the instance (contract `runtime/schedule_explanation.rs`
    /// 97-109 at 3285143f).
    pub task_id: Option<String>,
    /// That row's own wake in unix ms; a maintenance deferral's end when the row names none
    /// ([`maintenance_wait`]); with no due row (`due_task_missing`) the instance's earliest
    /// wake, which is the only one there is then.
    pub next_wake: Option<u64>,
    /// A task is selected and its dispatch has not ended.
    pub preparing: bool,
}

/// One answered `ScheduleExplanation` of one instance, with its candidate rows (UI-3f1): that
/// account's task list. `evaluated_at` is absent before the first evaluated cycle after a start;
/// `entry` when the latest evaluation decided nothing for the instance. Its catalog hash stays
/// here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasksRead {
    pub epoch: String,
    /// The alias asked for: the client refuses an answer that names another.
    pub alias: String,
    pub evaluated_at: Option<u64>,
    pub entry: Option<TasksEntry>,
    /// Runtime 0.12.198 (`runtime-client` 45): every task a pause holds on the instance, whatever
    /// gate the evaluation stopped at first, and before any evaluation too; none when not asked
    /// (a Runtime whose manifest does not declare 45, [`crate::reads_45`]).
    pub paused: Option<PausedTasks>,
}

/// Runtime 0.12.198 (`runtime-client` 45; 75bcaa34 contract `runtime/schedule_explanation.rs:
/// 130-180`, `contracts/policy-suspension.md:1798-1830`): the tasks a pause holds on
/// one instance, as `ScheduleExplanation{with_paused_tasks}` answers them, read from the memory the
/// scheduler judges by. At most 256 rows, by task; `total` counts them all, so the list was cut
/// where it is greater than the rows. A row stays while the pause holds: one a changed package will
/// let go stays until its task runs to a success or a failure once more, and one whose task the
/// catalog no longer has stays too (`in_catalog` false).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PausedTasks {
    pub rows: Vec<PausedTask>,
    pub total: u32,
}

impl PausedTasks {
    /// The Runtime held back rows past its bound.
    pub fn cut(&self) -> bool {
        u32::try_from(self.rows.len()).map_or(true, |rows| rows < self.total)
    }
}

/// One task a pause holds. Its dispatch's id stays here: a lift names the task alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PausedTask {
    pub task_id: String,
    /// The catalog in use still gives this application the task, under this id or under one that
    /// continues it (a renamed task) and that this pause holds: a lift of it does something. False:
    /// no task of the application is held by it any more, so no lift is offered.
    pub in_catalog: bool,
    /// Why it paused it, a word of `pause_cause`; absent when the Runtime no longer holds the
    /// record it is read from.
    pub cause: Option<String>,
    /// The failure's code, absent for a spelling the catalog does not register.
    pub failure: Option<String>,
    /// When the settlement that paused it was, by the Runtime's clock.
    pub since_unix_ms: Option<u64>,
}

/// The instance's entry: its earliest wake, the task selected for it, and its candidate rows in
/// the Runtime's own order, due rows first. `cut_short`: it counted more rows than it answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasksEntry {
    pub next_wake: Option<u64>,
    pub selected: Option<SelectedTask>,
    pub rows: Vec<TaskRow>,
    pub cut_short: bool,
}

/// The task selected for the instance, and where its dispatch stands. Its decision id stays
/// here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedTask {
    pub task_id: String,
    pub stage: DispatchStage,
}

/// `ScheduleDispatchState`, a closed vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchStage {
    Pending,
    Intent,
    Admitted,
    Rejected,
    Completed,
}

/// One candidate row, a decision that was not selected. `why` is the code of its last reason,
/// which the words shown are chosen by, never shown itself; so are `gap` and `hold`, as of an
/// instance's row ([`InstanceExplain`]). `wake` is the row's own. `reasons` are its reason codes
/// in order, the last ones (at most 32), ending with `why`'s (contract
/// `runtime/schedule_explanation.rs` 67-78 at 1f86956d): the list says those of the goal records
/// ([`RecordNotes`]) and counts the rest. Its since and its expected runtime stay here: the list
/// shows no number of the scheduler's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRow {
    pub task_id: String,
    /// Its eligibility is true.
    pub due: bool,
    pub why: String,
    pub gap: Option<String>,
    pub hold: Option<String>,
    /// Its own wake; a maintenance deferral's end when it names none ([`maintenance_wait`]).
    pub wake: Option<u64>,
    pub reasons: Vec<String>,
}

/// What the stored goal records of an instance (`goals.json`'s `records` entries, whom to raise
/// and to which grade) did to one candidate, as its reasons say (Runtime 0.12.95, Workflow #455
/// RR3; policy `codes.rs` and `contracts/resource-targets.md`, "Needs computed from the records",
/// at 1f86956d). A candidate covered by a pool the records need carries `goal_records_need` after
/// its own reasons, and every candidate of the instance carries the notes of what was left out;
/// none of them is ever a row's `why`, which the score's and the selection's own reasons follow.
/// The words say the kind only: the reasons answered here are codes, without their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordNote {
    /// `goal_records_need`: weighted up, a recorded character lacks what the task produces.
    Need,
    /// `goal_records_not_applied`: a stored record the game root in force does not take.
    NotApplied,
    /// `goal_records_not_held`: a recorded character the account does not hold.
    NotHeld,
    /// `goal_records_progress_unknown`: a progress list gives no reading.
    ProgressUnknown,
    /// `goal_records_row_missing`: a progress list holds no row of the character yet.
    RowMissing,
    /// `goal_records_reading_missing`: the list's row lacks the reading column the tables name,
    /// which only the resource side mends.
    ReadingMissing,
    /// `goal_records_position_unknown`: the readings match no grade of the tables.
    PositionUnknown,
    /// `goal_records_holding_unknown`: the holding of a material with a recipe is not known, so
    /// what it is made from is not counted.
    HoldingUnknown,
    /// `goal_records_item_unweighed`: a material with no pool, shown and weighing nothing.
    ItemUnweighed,
    /// `goal_records_condition`: a prerequisite that is a condition met in the game.
    Condition,
    /// `goal_records_not_stacked`: the instance's goals are a v1 policy, which the needs do not
    /// stack on.
    NotStacked,
}

impl RecordNote {
    /// The note of a reason code, `None` for one that is no goal records reason.
    pub fn of(code: &str) -> Option<Self> {
        Some(match code {
            "goal_records_need" => Self::Need,
            "goal_records_not_applied" => Self::NotApplied,
            "goal_records_not_held" => Self::NotHeld,
            "goal_records_progress_unknown" => Self::ProgressUnknown,
            "goal_records_row_missing" => Self::RowMissing,
            "goal_records_reading_missing" => Self::ReadingMissing,
            "goal_records_position_unknown" => Self::PositionUnknown,
            "goal_records_holding_unknown" => Self::HoldingUnknown,
            "goal_records_item_unweighed" => Self::ItemUnweighed,
            "goal_records_condition" => Self::Condition,
            "goal_records_not_stacked" => Self::NotStacked,
            _ => return None,
        })
    }
}

/// What the scheduler's weighing said of a candidate that its row's `why` never says (Runtime
/// 0.12.104; policy `contracts/outcome-codes/policy.json` at ca3350c9). Each is an info reason
/// before the decision's own, so a candidate it pressed or helped still ends with the reason that
/// decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeighNote {
    /// `spend_line_pressed` (#455 SL3): its run would leave a pool below the line set on it, so
    /// its benefit was charged for the units taken from below the line.
    LinePressed,
    /// `list_reading_owed` (#455 RR3e): it reads a list another candidate waits on, whose pool
    /// earlier runs left unread, so it is treated as triggered once.
    ReadingOwed,
}

impl WeighNote {
    /// The note of a reason code, `None` for any other.
    pub fn of(code: &str) -> Option<Self> {
        match code {
            "spend_line_pressed" => Some(Self::LinePressed),
            "list_reading_owed" => Some(Self::ReadingOwed),
            _ => None,
        }
    }
}

/// What the goal records did to a package's candidates, and what the weighing said of them beyond
/// their sentence ([`WeighNote`]): each note once, in the order the rows first give it, and how many
/// other reason codes they hold besides each row's `why` (counted once each), which the list counts
/// and does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordNotes {
    pub notes: Vec<RecordNote>,
    pub weighing: Vec<WeighNote>,
    pub others: usize,
}

impl RecordNotes {
    /// The notes of `rows`, the candidate rows of one package.
    pub fn of(rows: &[&TaskRow]) -> Self {
        let mut notes = Vec::new();
        let mut weighing = Vec::new();
        let mut others: Vec<&str> = Vec::new();
        for row in rows {
            for code in &row.reasons {
                if let Some(note) = RecordNote::of(code) {
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                } else if let Some(note) = WeighNote::of(code) {
                    if !weighing.contains(&note) {
                        weighing.push(note);
                    }
                } else {
                    let why = rows.iter().any(|other| other.why == *code);
                    if !why && !others.contains(&code.as_str()) {
                        others.push(code.as_str());
                    }
                }
            }
        }
        Self { notes, weighing, others: others.len() }
    }
}

/// What one answered `StartReport` says of the settings changed while a Runtime ran, as far as
/// the console reads it. Each is said once, by key, in the Runtime's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRead {
    pub epoch: String,
    /// The ones this start did not restore: an update or a rollback dropped them, or the
    /// configuration file now names them itself.
    pub dropped: Vec<ReportedSetting>,
    /// The ones it restored although the default they change has itself changed.
    pub base_changed: Vec<ReportedSetting>,
}

impl StartRead {
    /// Both lists by key: for the log only.
    pub fn line(&self) -> String {
        format!(
            "dropped [{}], base changed [{}]",
            reported_keys(&self.dropped),
            reported_keys(&self.base_changed),
        )
    }
}

fn reported_keys(settings: &[ReportedSetting]) -> String {
    settings.iter().map(|setting| setting.key.as_str()).collect::<Vec<_>>().join(", ")
}

/// One setting a start report names: which it is, for its words, and the instance of an
/// instance's own. Its key stays here, for the log (`StartRead::line`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedSetting {
    pub name: ReportedName,
    /// The instance id of an instance's own setting.
    pub instance: Option<String>,
    key: String,
}

/// Which setting a start report names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportedName {
    /// One the performance preset sets.
    Preset(PresetSetting),
    /// Any other, by the settings page's name: `SettingName::Unnamed` for one without a name
    /// here, a key this Runtime's key table does not have included (its key, then).
    Setting(SettingName),
}

fn start_read(epoch: String, report: &RuntimeStartReport) -> StartRead {
    StartRead {
        epoch,
        dropped: reported_settings(&report.instructions_dropped),
        base_changed: reported_settings(&report.instructions_base_changed),
    }
}

fn reported_settings(keys: &[String]) -> Vec<ReportedSetting> {
    keys.iter().map(|key| reported_setting(key)).collect()
}

fn reported_setting(key: &str) -> ReportedSetting {
    let (name, instance) = match (preset_setting(key), find_row(key)) {
        (Some(setting), _) => (ReportedName::Preset(setting), None),
        (None, Some((row, instance))) => {
            (ReportedName::Setting(setting_name(row.name)), instance.map(str::to_owned))
        }
        (None, None) => (ReportedName::Setting(SettingName::Unnamed(key.to_owned())), None),
    };
    ReportedSetting { name, instance, key: key.to_owned() }
}

/// One answered `RuntimeFactSnapshot`, as far as the workbench reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigRead {
    pub epoch: String,
    /// The settings' version read with it. Absent from a Runtime before 0.12.36: not
    /// an error, and also how to tell that its `Status` names no activity.
    pub version: Option<u64>,
    pub preset: Result<PresetRead, PresetProblem>,
    /// #524 509k: the server the configuration binds each instance to, by its alias
    /// ([`ServerCache`]); an instance bound to none is not in it. `Err` when reading them failed:
    /// the cards then name no server, and the log says so.
    pub servers: Result<BTreeMap<String, String>, ClientFailure>,
    /// The settings the console shows. `None` when the snapshot has no `config.parameters`
    /// record at all: a Runtime that reports no configuration, whose settings are then not
    /// known, rather than unset.
    pub settings: Option<SettingsRead>,
    /// HS-U: each device instance's touch and capture backends, by instance id: every instance a
    /// backend row names. Empty from a Runtime before 0.12.39, which has no such keys, and of a
    /// fixture, whose file names none: neither is an error.
    pub backends: BTreeMap<String, backends::InstanceBackends>,
    /// The section's `idle.action` in effect, as `config.parameters.idle` reports it (Runtime
    /// `contracts/runtime-config.md:1291-1292`): what the panel that adds an instance (Workflow
    /// #492) judges the Runtime's idle action by. Hidden in the console's tiers, so no setting row
    /// shows it. `None` when it does not read: no such section, no row of the key, or a value that
    /// is not text.
    pub idle_action: Option<String>,
    /// #524 509d: the device group each instance's entry names, by instance id ([`groups`]);
    /// empty when no entry names one.
    pub device_groups: BTreeMap<String, String>,
    /// Workflow #526: what each instance that says so drives, an emulator or a phone
    /// ([`backends::drives`]): asked by [`ConfigRead::drives`].
    device_kinds: BTreeMap<String, Result<backends::Drives, String>>,
    /// Workflow #526: each instance's own idle keys in effect, the hidden ones too, by instance id
    /// ([`rest_gap::idle_rows`]): what [`ConfigRead::rest_gap`] checks by.
    idle_rows: BTreeMap<String, Vec<ConfigParameter>>,
    /// The idle member is a whole-device choice. Unlike the rail's grouping it needs every
    /// member, its setting's source and the version that actually came with the rows.
    rest_members: Result<rest_member::Rows, rest_member::Problem>,
    /// Workflow #526: the highest `actingd-config` revision the Runtime declares, which says
    /// whether it takes [`rules::IdleChoice::RestAtHome`] ([`ConfigRead::idle_offer`]). `Err` when
    /// its build manifest does not read: why, for the log.
    pub config_revision: Result<u64, String>,
    /// Runtime 0.12.197: how the adb gate stands and whom it refused, the runtime fact
    /// `provider.adb_gate` ([`adb_gate::read`]). Read whatever the developer declaration: the
    /// warning of a refused program, which names who it was from it, is for everyone.
    pub adb_gate: adb_gate::GateRead,
}

/// What a snapshot says of the settings the console shows, by the Runtime's own tiers of
/// them (`ui_tier`): every `config.parameters` row of a tier other than hidden, but for the
/// four settings of the performance preset, which are shown through the preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsRead {
    /// By key, as `config.parameters` names it.
    parameters: BTreeMap<String, ShownParameter>,
    /// The rows that do not read and may be of such a setting: of a tier other than hidden,
    /// or naming no key; a section that is no list of rows counts as one. Said, not dropped:
    /// a key among them is not shown, rather than as unset.
    unread: Vec<UnreadRow>,
    /// UI-3e1-b: the entries of each blackout list's row `parameters` has, the host's and each
    /// instance's own, by key, as the Runtime's parser reads them ([`rules`]).
    quiet: BTreeMap<String, rules::ListRead>,
    /// The snapshot has a row of an instance's touch or capture backend: its Runtime is 0.12.39
    /// or later, which has those keys (HS-1), and takes a change of `start_emulator` (R-3).
    backend_rows: bool,
    /// Runtime 0.12.197: the entries of `adb_gate.allow` in effect, as the Runtime's parser reads
    /// them ([`adb_gate::allow_read`]); `None` while the snapshot has no row of it that reads.
    gate_allow: Option<adb_gate::AllowRead>,
}

impl SettingsRead {
    /// The entries of `adb_gate.allow` in effect, while its row reads.
    pub fn gate_allow(&self) -> Option<&adb_gate::AllowRead> {
        self.gate_allow.as_ref()
    }
}

/// A `config.parameters` row of a setting the console shows, or naming no key, that does
/// not read; or a whole section that is no list of rows. Only the log says which and why
/// (`line`): the window counts them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadRow {
    /// The section's record key.
    section: String,
    why: Unread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Unread {
    /// The section is no list of rows.
    Section,
    /// A row naming no key.
    Keyless,
    /// A row of this key whose members are not those of a parameter.
    Shape(String),
    /// A row of this key whose value is not of the key's type: a row the Runtime would
    /// not report.
    Value { key: String, value_type: ValueType, value: FactScalar },
}

impl UnreadRow {
    /// The key of the setting it is the row of, if it names one.
    fn key(&self) -> Option<&str> {
        match &self.why {
            Unread::Shape(key) | Unread::Value { key, .. } => Some(key.as_str()),
            Unread::Section | Unread::Keyless => None,
        }
    }

    /// Which row it is and why it does not read, keys and all: for the log only.
    pub fn line(&self) -> String {
        let section = &self.section;
        match &self.why {
            Unread::Section => format!("{section} is no list of rows"),
            Unread::Keyless => format!("a row of {section} names no key"),
            Unread::Shape(key) => {
                format!("the row of {key} in {section} lacks a value, a known source or a settable flag")
            }
            Unread::Value { key, value_type, value } => {
                format!("the value of {key} in {section} is no {value_type:?}: {value:?}")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ShownParameter {
    value: ShownValue,
    source: SettingSource,
    settable: bool,
}

impl SettingsRead {
    /// Every setting to show, in the order of the Runtime's tiers: an exact key once, a
    /// per-instance key for each of `instances` (instance ids, in their order). A key with no
    /// row, which a key without a default has while the file does not name it, is unset at
    /// its default, and settable as its key-table row says (but `unreported_settable`), so it
    /// is not left off; a key whose row does not read is (`unread` has it). Then every row of a
    /// shown tier none of those named, of an instance `instances` does not list. An instance's
    /// two backends are none of them: they are its device backends group's
    /// (`ConfigRead::backends`), and a key without a row there is no unset setting but a
    /// fixture's, or a Runtime's without them.
    pub fn rows(&self, instances: &[&str]) -> Vec<SettingRow> {
        let mut rows = Vec::new();
        let mut named = BTreeSet::new();
        for &(name, _) in UI_TIERS {
            if backends::is_backend_name(name) {
                continue;
            }
            // Unlike an optional setting without a default, an absent registration
            // check is not an unset switch: pre-79 builds do not report it at all.
            if name == KeyName::Exact(GATE_CHECK_REGISTRATION)
                && !self.parameters.contains_key(GATE_CHECK_REGISTRATION)
            {
                continue;
            }
            let keys: Vec<(String, Option<&str>)> = match name {
                KeyName::Exact(key) => vec![(key.to_owned(), None)],
                KeyName::PerInstance(member) => instances
                    .iter()
                    .map(|instance| (instance_key(instance, member), Some(*instance)))
                    .collect(),
            };
            for (key, instance) in keys {
                let Some(tier) = shown_tier(&key) else {
                    continue;
                };
                if self.unread.iter().any(|row| row.key() == Some(key.as_str())) {
                    continue;
                }
                rows.push(self.row(&key, name, tier, instance));
                named.insert(key);
            }
        }
        for key in self.parameters.keys().filter(|key| !named.contains(*key)) {
            let (Some(tier), Some((row, instance))) = (shown_tier(key), find_row(key)) else {
                continue;
            };
            rows.push(self.row(key, row.name, tier, instance));
        }
        rows
    }

    fn row(
        &self,
        key: &str,
        name: KeyName,
        tier: SettingTier,
        instance: Option<&str>,
    ) -> SettingRow {
        let (value, source, settable) = match self.parameters.get(key) {
            Some(shown) => (shown.value.clone(), shown.source, shown.settable),
            None => (
                ShownValue::Unset,
                SettingSource::Default,
                self.unreported_settable(key, name),
            ),
        };
        SettingRow {
            name: setting_name(name),
            tier,
            instance: instance.map(str::to_owned),
            value,
            source,
            settable,
        }
    }

    /// Whether the Runtime takes a change while it runs of `key`, which has no row: as its
    /// key-table row says, but for an instance's `start_emulator`. That one is settable only
    /// since 0.12.39 (Workflow #429 R-3), and the Runtime that answers may be an older one than
    /// the key table here: another instance's row of it says which. With none, a row of any
    /// instance's touch or capture backend does: those keys are 0.12.39's too (HS-1), and a device
    /// instance's file names both. With neither it is not, as before 0.12.39 (a change in the file
    /// with a restart is taken on 0.12.39 too).
    fn unreported_settable(&self, key: &str, name: KeyName) -> bool {
        if name != KeyName::PerInstance(START_EMULATOR) {
            return find_row(key).is_some_and(|(row, _)| row.settable.is_settable());
        }
        self.parameters
            .iter()
            .find_map(|(other, shown)| {
                find_row(other)
                    .is_some_and(|(row, _)| row.name == name)
                    .then_some(shown.settable)
            })
            .unwrap_or(self.backend_rows)
    }

    /// The rows that do not read, in the snapshot's order: none of them is shown.
    pub fn unread(&self) -> &[UnreadRow] {
        &self.unread
    }

    /// Whether the instance of `instance_id` has `start_emulator` on in effect, the file's value
    /// or an instruction's, as the emulator watch reads it at every poll: it starts a stopped
    /// emulator of an instance that has it on, unless that instance's own pause holds it (EMU-W
    /// R3, Runtime 0.12.39). With no row it is off: the Runtime reports the key only of an
    /// instance that names it or that an instruction sets it for, and it has no default. `None`
    /// when that does not read: its row does not, or a row or section naming no key may be it.
    pub fn start_emulator(&self, instance_id: &str) -> Option<bool> {
        let key = instance_key(instance_id, START_EMULATOR);
        if self.unread.iter().any(|row| row.key().map_or(true, |unread| unread == key)) {
            return None;
        }
        match self.parameters.get(&key) {
            Some(ShownParameter { value: ShownValue::Flag(on), .. }) => Some(*on),
            Some(_) => None,
            None => Some(false),
        }
    }

    /// A row of `section`. One whose value is not of its key's type does not read, as one of
    /// another shape does not: shown as some other value, it would say what the Runtime
    /// does not.
    fn take(&mut self, section: &str, parameter: ConfigParameter) {
        // A key the key table does not have is hidden (`ui_tier`), as is one of no shown tier.
        let (Some((row, instance)), Some(_)) =
            (find_row(&parameter.key), shown_tier(&parameter.key))
        else {
            return;
        };
        let Some(value) = shown_value(row.value_type, &parameter.value) else {
            self.unread.push(UnreadRow {
                section: section.to_owned(),
                why: Unread::Value {
                    key: parameter.key,
                    value_type: row.value_type,
                    value: parameter.value,
                },
            });
            return;
        };
        // UI-3e1-b/-c: a blackout list's entries are read as well, by the Runtime's own parser: an
        // instance's own for its account's rules, its row showing only as set or not, and the
        // host's for the editor of every account's quiet times, which the settings page shows in
        // its row's place.
        if let Some(entries) = rules::list_read(row.name, instance, &parameter.value) {
            self.quiet.insert(parameter.key.clone(), entries);
        }
        // HS-U: an instance's backends are read as its group (`backends::read`); one whose row
        // does not read is counted above as any other.
        if backends::is_backend_name(row.name) {
            self.backend_rows = true;
            return;
        }
        // Runtime 0.12.197: the adb gate's list is read whole as well, by the Runtime's own parser,
        // for the settings page's editor of it; its row shows only as set or not.
        if row.name == KeyName::Exact(GATE_ALLOW) {
            self.gate_allow = Some(adb_gate::allow_read(&parameter.value));
        }
        let shown = ShownParameter {
            value,
            source: setting_source(parameter.source),
            settable: parameter.settable,
        };
        self.parameters.insert(parameter.key, shown);
    }
}

/// One setting the console shows, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingRow {
    pub name: SettingName,
    pub tier: SettingTier,
    /// The instance id of an instance's own setting.
    pub instance: Option<String>,
    pub value: ShownValue,
    pub source: SettingSource,
    /// Whether the Runtime takes a change of it while it runs.
    pub settable: bool,
}

/// Which setting it is, for its words. Of the console's tiers' keys, without the keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingName {
    /// The quiet times of every instance.
    QuietTimesHost,
    /// An instance's own quiet times.
    QuietTimes,
    /// Whether the Runtime starts an instance's emulator at its start.
    StartEmulator,
    /// What the Runtime does with an instance that has no task soon.
    IdleAction,
    /// How long an instance has no task before it rests at home (Workflow #526).
    RestGap,
    /// Workflow #526 standby (Runtime 0.12.192, `actingd-config` 68; a daily key, runtime-config
    /// `ui_tier.rs:85-86` at 17677bc6): the package an instance rests by in place of its game's
    /// return-home package, by its `package_id`; none set, it rests at home. Shown as written.
    StandbyPackage,
    /// Workflow #526 rest here (Runtime 0.12.193, `actingd-config` 70; a daily key, runtime-config
    /// `ui_tier.rs:87-88` at 36e96c4a; `idle.rs:89, 309-318`): whether the idle check
    /// rests the instance's device, shared by several applications, on this one; per instance,
    /// settable, no default (absent is `false`), and of no effect on an instance alone on its
    /// device. Shown as the flag it is, unset where none is written.
    RestDeviceHere,
    /// Where the MuMu emulator is.
    MumuRoot,
    /// How many days an evidence frame nobody confirmed reading is kept.
    EvidenceMaxAgeDays,
    /// The Runtime process's memory priority.
    MemoryPriority,
    /// The Runtime process's I/O priority.
    IoPriority,
    /// The Lab's two options, authoring and debugging.
    LabAuthoring,
    LabDebugging,
    /// An instance's touch and capture backends (HS-U). The settings page shows them as the
    /// instance's device backends group, never as rows (`backends`): a start report names them.
    TouchBackend,
    CaptureBackend,
    /// #524 509z: where the emulator host program's next start belongs (`emulator_host.next_start`,
    /// a daily key since Runtime 0.12.165): the performance panel's own row, never a row of the
    /// settings page; named for a start report that names it.
    HostNextStart,
    /// Runtime 0.12.197, the console tier `developer` (runtime-config `ui_tier.rs:123-127` at
    /// 85472454; `contracts/runtime-config.md:4015-4017`): the port the adb server listens on, which
    /// only the configuration file changes, at the next start; what becomes of a program the adb
    /// gate does not pass; and the programs it lets through, both settable.
    AdbServerPort,
    AdbGateMode,
    AdbGateAllow,
    AdbGateCheckRegistration,
    /// A key of the tiers this file has no name for: its key-table name (a per-instance
    /// one's member), for the log only. A start report's key the key table does not have is
    /// one too, by the key itself.
    Unnamed(String),
}

/// The console's tiers that show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingTier {
    Daily,
    Advanced,
    /// Runtime 0.12.197 (`contracts/runtime-config.md:3988-3991`): shown only to a person who
    /// declared to this console that they are a developer; that declaration is the console's own,
    /// and its settings page is the gate (`Ui::developer_switches_shown`).
    Developer,
}

/// A setting's value as the settings page has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShownValue {
    /// None in effect: there is no row, or a list or object has no entry.
    Unset,
    /// A list or object with entries: which they are is not said.
    Set,
    Flag(bool),
    Number(i64),
    /// A length of time, in milliseconds.
    Duration(u64),
    /// A word of the key's range, a path, or a number of another type, as written.
    Word(String),
}

/// The page's tier of `key`: the Runtime's own, but none for the settings of the
/// performance panel, which are all exact keys: the preset's members, and where the emulators
/// run (#524 509z, the panel's own row).
fn shown_tier(key: &str) -> Option<SettingTier> {
    if presets::MEMBERS.iter().any(|member| member.key == key) || key == HOST_NEXT_START {
        return None;
    }
    match ui_tier(key) {
        UiTier::Daily => Some(SettingTier::Daily),
        UiTier::Advanced => Some(SettingTier::Advanced),
        UiTier::Developer => Some(SettingTier::Developer),
        UiTier::Hidden => None,
    }
}

fn setting_name(name: KeyName) -> SettingName {
    match name {
        KeyName::Exact(scheduling::BLACKOUT_HOST) => SettingName::QuietTimesHost,
        KeyName::PerInstance(scheduling::INSTANCE_BLACKOUT) => SettingName::QuietTimes,
        KeyName::PerInstance(START_EMULATOR) => SettingName::StartEmulator,
        KeyName::PerInstance(idle::ACTION) => SettingName::IdleAction,
        KeyName::PerInstance(idle::RETURN_HOME_MIN_GAP_MS) => SettingName::RestGap,
        KeyName::PerInstance(idle::STANDBY_PACKAGE) => SettingName::StandbyPackage,
        KeyName::PerInstance(idle::REST_DEVICE_HERE) => SettingName::RestDeviceHere,
        KeyName::Exact(MUMU_ROOT) => SettingName::MumuRoot,
        KeyName::Exact(EVIDENCE_MAX_AGE_DAYS) => SettingName::EvidenceMaxAgeDays,
        KeyName::Exact(PROCESS_MEMORY_PRIORITY) => SettingName::MemoryPriority,
        KeyName::Exact(PROCESS_IO_PRIORITY) => SettingName::IoPriority,
        KeyName::Exact(AUTHORING) => SettingName::LabAuthoring,
        KeyName::Exact(DEBUGGING) => SettingName::LabDebugging,
        KeyName::PerInstance(TOUCH_BACKEND) => SettingName::TouchBackend,
        KeyName::PerInstance(CAPTURE_BACKEND) => SettingName::CaptureBackend,
        KeyName::Exact(HOST_NEXT_START) => SettingName::HostNextStart,
        KeyName::Exact(GATE_SERVER_PORT) => SettingName::AdbServerPort,
        KeyName::Exact(GATE_MODE) => SettingName::AdbGateMode,
        KeyName::Exact(GATE_ALLOW) => SettingName::AdbGateAllow,
        KeyName::Exact(GATE_CHECK_REGISTRATION) => SettingName::AdbGateCheckRegistration,
        KeyName::Exact(other) | KeyName::PerInstance(other) => {
            SettingName::Unnamed(other.to_owned())
        }
    }
}

/// A value of type `value_type` as the page has it: a list or object, reported as JSON text,
/// set or not by its entries; the rest the scalar it is. `None` when it is not of that type
/// (`scalar_json`), JSON text of a list, object or decimal included.
fn shown_value(value_type: ValueType, value: &FactScalar) -> Option<ShownValue> {
    let json = scalar_json(value_type, value)?;
    let entries = match value_type {
        ValueType::List => Some(json.as_array()?.len()),
        ValueType::Object => Some(json.as_object()?.len()),
        ValueType::Decimal if !json.is_number() => return None,
        ValueType::Decimal
        | ValueType::Boolean
        | ValueType::Integer
        | ValueType::DurationMs
        | ValueType::String => None,
    };
    let shown = match (entries, value) {
        (Some(0), _) => ShownValue::Unset,
        (Some(_), _) => ShownValue::Set,
        (None, FactScalar::Boolean(flag)) => ShownValue::Flag(*flag),
        (None, FactScalar::Integer(number)) => ShownValue::Number(*number),
        (None, FactScalar::String(word)) => ShownValue::Word(word.clone()),
        (None, FactScalar::DurationMs(ms)) => ShownValue::Duration(*ms),
        (None, FactScalar::TimestampMs(ms)) => ShownValue::Word(ms.to_string()),
    };
    Some(shown)
}

fn setting_source(source: ConfigParameterSource) -> SettingSource {
    match source {
        ConfigParameterSource::Explicit => SettingSource::File,
        ConfigParameterSource::Default => SettingSource::Default,
        ConfigParameterSource::Discovered => SettingSource::Discovered,
        ConfigParameterSource::Instruction => SettingSource::Online,
    }
}

/// Every `config.parameters` section of the snapshot.
fn settings_read(records: &[RuntimeFactRecord]) -> Option<SettingsRead> {
    let mut sections = records
        .iter()
        .filter(|record| {
            record.scope == RuntimeFactScope::Runtime
                && record.key.starts_with(CONFIG_PARAMETERS_FACT_PREFIX)
        })
        .peekable();
    sections.peek()?;
    let mut read = SettingsRead {
        parameters: BTreeMap::new(),
        unread: Vec::new(),
        quiet: BTreeMap::new(),
        backend_rows: false,
        gate_allow: None,
    };
    for record in sections {
        let section = record.key.as_str();
        let unread = |why| UnreadRow { section: section.to_owned(), why };
        let FactValue::RecordList(rows) = &record.value else {
            read.unread.push(unread(Unread::Section));
            continue;
        };
        for row in rows {
            match presets::parameter_of_row(row) {
                Some(parameter) => read.take(section, parameter),
                None => match row.get(ROW_KEY) {
                    Some(FactScalar::String(key)) if shown_tier(key).is_none() => {}
                    Some(FactScalar::String(key)) => {
                        read.unread.push(unread(Unread::Shape(key.clone())));
                    }
                    Some(_) | None => read.unread.push(unread(Unread::Keyless)),
                },
            }
        }
    }
    Some(read)
}

/// Which performance preset is in effect, of the table the Runtime holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetRead {
    table: PresetTable,
    /// `None`: no preset's every member equals what is in effect (`custom`).
    pub current: Option<String>,
    /// Every setting a preset sets, as it is in effect.
    pub members: Vec<PresetMember>,
}

impl PresetRead {
    /// The presets' names, in the table's order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.table.presets().iter().map(|preset| preset.name())
    }

    /// The configuration file holds the learning mode, which no preset can be.
    pub fn file_holds_full(&self) -> bool {
        self.members.iter().any(|member| {
            member.setting == PresetSetting::Mode
                && member.source == SettingSource::File
                && matches!(&member.value, Some(SettingValue::Word(word)) if word == MODE_FULL)
        })
    }

    /// The configuration file names how many tasks run at once.
    pub fn file_fixes_concurrency(&self) -> bool {
        self.members.iter().any(|member| {
            member.setting == PresetSetting::MaxConcurrentRuns
                && member.source == SettingSource::File
        })
    }
}

/// One of the settings a performance preset sets: its value in effect (`None`: it
/// has none) and where that comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetMember {
    pub setting: PresetSetting,
    pub value: Option<SettingValue>,
    pub source: SettingSource,
}

/// `performance::presets::MEMBERS`, without their keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetSetting {
    Mode,
    MaxConcurrentRuns,
    HeavyDispatchLimit,
    ParallelEnabled,
}

/// A setting's value, without the wire's types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingValue {
    Flag(bool),
    Number(i64),
    Word(String),
}

/// Where a setting's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingSource {
    /// The configuration file.
    File,
    Default,
    /// Learned at the Runtime's start.
    Discovered,
    /// Changed while the Runtime runs.
    Online,
}

/// Why a snapshot that came back tells no performance preset. It is said once as one
/// sentence on the workbench; these are for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetProblem {
    /// It has no record of that section's settings.
    SectionMissing(&'static str),
    /// That section's record is not a list of settings it can read.
    SectionUnreadable(&'static str),
    /// Those sections have no table of presets.
    TableMissing,
    /// The table does not pass the crate's check: how it says so.
    TableRefused(String),
    /// The crate judged the preset by a setting this file does not know.
    MemberUnknown(&'static str),
}

impl PresetProblem {
    /// For the technical log.
    pub fn line(&self) -> String {
        match self {
            Self::SectionMissing(section) => format!("no record of section {section}"),
            Self::SectionUnreadable(section) => format!("section {section} does not read back"),
            Self::TableMissing => format!("no {} row", presets::PRESETS),
            Self::TableRefused(failure) => format!("{} refused: {failure}", presets::PRESETS),
            Self::MemberUnknown(key) => format!("preset member {key} is not known here"),
        }
    }
}

/// #524 510b: the facts the configuration's read looks at (`config_read`): every
/// `config.parameters.*` row (the preset, the settings, the device groups, the idle action and the
/// backends), the host's online overrides, and each instance's backend self-check facts.
/// The facts the settings' read looks at, by their keys' prefixes: the configuration, its online
/// values, each device's self-check, and how the adb gate stands (Runtime 0.12.197,
/// `provider.adb_gate`).
const CONFIG_FACT_PREFIXES: [&str; 4] = [
    CONFIG_PARAMETERS_FACT_PREFIX,
    CONFIG_OVERRIDES_FACT_KEY,
    backends::SELFCHECK_PREFIX,
    adb_gate::FACT_KEY,
];

fn config_read(
    epoch: String,
    snapshot: &RuntimeFactSnapshot,
    version: Option<u64>,
    servers: Result<BTreeMap<String, String>, ClientFailure>,
    config_revision: Result<u64, String>,
) -> ConfigRead {
    ConfigRead {
        epoch,
        version,
        preset: preset_read(&snapshot.records),
        servers,
        settings: settings_read(&snapshot.records),
        backends: backends::read(&snapshot.records),
        idle_action: idle_action_read(&snapshot.records),
        device_groups: groups::read(&snapshot.records),
        device_kinds: backends::drives(&snapshot.records),
        idle_rows: rest_gap::idle_rows(&snapshot.records),
        rest_members: rest_member::read(&snapshot.records, version),
        config_revision,
        adb_gate: adb_gate::read(&snapshot.records),
    }
}

/// The row of `idle.action` in the snapshot's `config.parameters.idle`, when its value is text
/// ([`ConfigRead::idle_action`]).
fn idle_action_read(records: &[RuntimeFactRecord]) -> Option<String> {
    let key = config_parameters_fact_key(idle::SECTION);
    let record = records
        .iter()
        .find(|record| record.scope == RuntimeFactScope::Runtime && record.key == key)?;
    let FactValue::RecordList(rows) = &record.value else {
        return None;
    };
    rows.iter()
        .filter_map(presets::parameter_of_row)
        .find(|parameter| parameter.key == idle::ACTION)
        .and_then(|parameter| match parameter.value {
            FactScalar::String(action) => Some(action),
            _ => None,
        })
}

/// The rows of the two sections the presets' keys are in, the table's row among them,
/// and the crate's own judgement of them, the same `actingctl perf-preset get` makes.
fn preset_read(records: &[RuntimeFactRecord]) -> Result<PresetRead, PresetProblem> {
    let mut parameters = Vec::new();
    for section in [performance::SECTION, scheduling::SECTION] {
        section_parameters(records, section, &mut parameters)?;
    }
    let table = match presets::table_of(&parameters) {
        None => return Err(PresetProblem::TableMissing),
        Some(Err(failure)) => return Err(PresetProblem::TableRefused(format!("{failure:?}"))),
        Some(Ok(table)) => table,
    };
    let judged = presets::current_preset(&table, &parameters);
    let members = judged.members.iter().map(preset_member).collect::<Result<Vec<_>, _>>()?;
    let current = (judged.preset != presets::CUSTOM).then_some(judged.preset);
    Ok(PresetRead { table, current, members })
}

fn section_parameters(
    records: &[RuntimeFactRecord],
    section: &'static str,
    parameters: &mut Vec<ConfigParameter>,
) -> Result<(), PresetProblem> {
    let key = config_parameters_fact_key(section);
    let record = records
        .iter()
        .find(|record| record.scope == RuntimeFactScope::Runtime && record.key == key)
        .ok_or(PresetProblem::SectionMissing(section))?;
    let FactValue::RecordList(rows) = &record.value else {
        return Err(PresetProblem::SectionUnreadable(section));
    };
    for row in rows {
        let parameter = presets::parameter_of_row(row)
            .ok_or(PresetProblem::SectionUnreadable(section))?;
        parameters.push(parameter);
    }
    Ok(())
}

/// The setting of a preset `key` is, if it is one this file knows.
fn preset_setting(key: &str) -> Option<PresetSetting> {
    match key {
        pacing::MODE => Some(PresetSetting::Mode),
        pacing::MAX_CONCURRENT_RUNS => Some(PresetSetting::MaxConcurrentRuns),
        pacing::HEAVY_DISPATCH_LIMIT_NORMAL => Some(PresetSetting::HeavyDispatchLimit),
        scheduling::PARALLEL_ENABLED => Some(PresetSetting::ParallelEnabled),
        _ => None,
    }
}

fn preset_member(member: &CurrentMember) -> Result<PresetMember, PresetProblem> {
    let setting = preset_setting(member.key).ok_or(PresetProblem::MemberUnknown(member.key))?;
    Ok(PresetMember {
        setting,
        value: member.value.as_ref().map(setting_value),
        source: setting_source(member.source),
    })
}

fn setting_value(value: &FactScalar) -> SettingValue {
    match value {
        FactScalar::Boolean(flag) => SettingValue::Flag(*flag),
        FactScalar::Integer(number) => SettingValue::Number(*number),
        FactScalar::String(word) => SettingValue::Word(word.clone()),
        FactScalar::TimestampMs(ms) | FactScalar::DurationMs(ms) => {
            SettingValue::Word(ms.to_string())
        }
    }
}

/// The servers read so far, by alias: those an instance is bound to; one bound to none, or to
/// an empty one, left out.
fn servers_by_alias(read: &BTreeMap<String, Option<String>>) -> BTreeMap<String, String> {
    read.iter()
        .filter_map(|(alias, server)| {
            let server = server.as_ref().filter(|server| !server.is_empty())?;
            Some((alias.clone(), server.clone()))
        })
        .collect()
}

/// `standby_asked` when the status asked the standbys (`with_standby`): only then is a row's taken.
fn live_snapshot(
    pid: u32, epoch: String, status: &RuntimeControlPlaneStatus, started: Instant,
    requested_owner: Option<OwnerEpoch>, standby_asked: bool,
) -> LiveSnapshot {
    let owner_epoch = status.owner_epoch();
    LiveSnapshot {
        started,
        pid,
        epoch,
        global_pause: status.scheduling_pause().map(|pause| global_pause_fact(pause, owner_epoch)),
        host: status.emulator_host().map(crate::host_desk::host_desk),
        instances: takeover::instances(status, requested_owner)
            .map(|(instance, hold)| instance_live(instance, owner_epoch, hold, standby_asked))
            .collect(),
        ledger_head: status.source().map(|source| source.ledger_committed_head),
        standby: standby_state::answer(status, standby_asked),
    }
}

fn instance_live(
    instance: &RuntimeInstanceStatus, owner_epoch: OwnerEpoch, takeover: Option<takeover::Takeover>,
    standby_asked: bool,
) -> InstanceLive {
    let alias = instance.instance_alias();
    let (emulator_on, emulator_off) = match instance.emulator_state() {
        EmulatorRunningState::On { observed_at_unix_ms } => (Some(observed_at_unix_ms), None),
        EmulatorRunningState::Off { observed_at_unix_ms } => (None, Some(observed_at_unix_ms)),
        EmulatorRunningState::Unknown => (None, None),
    };
    let provenance = instance.backend_provenance();
    InstanceLive {
        alias: alias.to_string(),
        instance_id: code(&instance.instance_id()),
        key: InstanceKey(instance.instance_id()),
        game_id: instance.game_id().map(str::to_owned),
        pause: instance.pause().map(|pause| instance_pause_fact(alias, pause, owner_epoch)),
        takeover,
        fence: instance.resource_fence().map(|fence| FenceFact {
            cause: fence.cause.as_str().to_owned(),
            awaiting_person: fence.awaiting_person,
        }),
        ladder_busy: instance.ladder_busy_hold().is_some(),
        activity: instance.activity().map(activity_fact),
        emulator_off,
        emulator_on,
        physical: provenance == Some(ExecutionBackendProvenance::PhysicalDevice),
        emulator_controls: emulator_controls(instance),
        unstated: Unstated {
            provenance: provenance.is_none(),
            capabilities: instance.capabilities().is_none(),
        },
        standby: instance
            .standby()
            .filter(|_| standby_asked)
            .map(standby_state::Standby::of),
    }
}

/// The emulator's controls the instance's capability profile has available; none without one.
fn emulator_controls(instance: &RuntimeInstanceStatus) -> EmulatorControls {
    let Some(profile) = instance.capabilities() else {
        return EmulatorControls::default();
    };
    let offered = |capability: EmulatorCapability| profile.capability(capability).is_ok();
    EmulatorControls {
        start: offered(EmulatorCapability::InstanceStart),
        stop: offered(EmulatorCapability::InstanceStop),
        restart: offered(EmulatorCapability::InstanceRestart),
    }
}

fn activity_fact(activity: &InstanceActivity) -> ActivityFact {
    ActivityFact {
        kind: match activity.kind {
            InstanceActivityKind::PolicyRun => ActivityKind::PolicyRun,
            InstanceActivityKind::DirectRun => ActivityKind::DirectRun,
            InstanceActivityKind::HostRun => ActivityKind::HostRun,
            InstanceActivityKind::Reconnect => ActivityKind::Reconnect,
            InstanceActivityKind::Selfcheck => ActivityKind::Selfcheck,
            InstanceActivityKind::EmulatorControl => ActivityKind::EmulatorControl,
            InstanceActivityKind::Ladder => ActivityKind::Ladder,
        },
        package_id: activity.package_id.clone(),
        run: activity.request_id.map(RunKey),
    }
}

fn explain_read(epoch: String, explanation: &RuntimeScheduleExplanation) -> ExplainRead {
    ExplainRead {
        epoch,
        evaluated: explanation.evaluated_at_unix_ms.is_some(),
        rows: explanation
            .instances
            .iter()
            .map(|entry| (entry.instance_alias.clone(), instance_explain(entry)))
            .collect(),
    }
}

fn instance_explain(entry: &ScheduleExplanationInstance) -> InstanceExplain {
    let why = &entry.not_running.why;
    let maintenance = maintenance_wait(why).unwrap_or_default();
    InstanceExplain {
        why: why.code().as_str().to_owned(),
        gap: reason_value(why, BENEFIT_GAP),
        hold: reason_value(why, POOL_LINE_HOLD),
        pause: (why.code().as_str() == POLICY_TASK_PAUSED)
            .then(|| reason_value(why, PAUSE_CAUSE))
            .flatten(),
        task_id: entry.not_running.task_id.clone(),
        next_wake: entry
            .not_running
            .next_wake_unix_ms
            .or(maintenance.until)
            .or(entry.next_wake_unix_ms),
        preparing: entry.selected.as_ref().is_some_and(|selected| {
            match selected.dispatch_state {
                ScheduleDispatchState::Pending
                | ScheduleDispatchState::Intent
                | ScheduleDispatchState::Admitted => true,
                ScheduleDispatchState::Rejected | ScheduleDispatchState::Completed => false,
            }
        }),
    }
}

/// A reason's value `key` when it is text: only the two that choose words are read.
fn reason_value(why: &Outcome, key: &str) -> Option<String> {
    why.value(key).and_then(|value| value.as_str()).map(str::to_owned)
}

/// The entry of `alias` in an answer asked of that one instance: the client has refused one that
/// names another, so the entry is there exactly when the evaluation decided for it.
fn tasks_read(epoch: String, alias: &str, explanation: &RuntimeScheduleExplanation) -> TasksRead {
    TasksRead {
        epoch,
        alias: alias.to_owned(),
        evaluated_at: explanation.evaluated_at_unix_ms,
        entry: explanation
            .instances
            .iter()
            .find(|entry| entry.instance_alias == alias)
            .map(tasks_entry),
        paused: explanation.paused_tasks.as_ref().map(|paused| paused_tasks(alias, paused)),
    }
}

/// Runtime 0.12.198: the answer's paused tasks of `alias`, in its order. The client has refused a
/// list that names another instance (runtime-client `client.rs:1692-1712` at 75bcaa34); one row of
/// another would be left out here all the same.
fn paused_tasks(alias: &str, paused: &SchedulePausedTasks) -> PausedTasks {
    PausedTasks {
        rows: paused
            .tasks
            .iter()
            .filter(|row| row.instance_alias == alias)
            .map(|row| PausedTask {
                task_id: row.task_id.clone(),
                in_catalog: row.in_catalog,
                cause: row.pause_cause.clone(),
                failure: row.failure_code.as_ref().map(|code| code.as_str().to_owned()),
                since_unix_ms: row.since_unix_ms,
            })
            .collect(),
        total: paused.tasks_total,
    }
}

fn tasks_entry(entry: &ScheduleExplanationInstance) -> TasksEntry {
    let rows: Vec<TaskRow> = entry
        .candidates
        .iter()
        .map(|row| {
            let maintenance = maintenance_wait(&row.why).unwrap_or_default();
            TaskRow {
                task_id: row.task_id.clone(),
                due: row.eligibility == ScheduleCandidateEligibility::True,
                why: row.why.code().as_str().to_owned(),
                gap: reason_value(&row.why, BENEFIT_GAP),
                hold: reason_value(&row.why, POOL_LINE_HOLD),
                wake: row.next_wake_unix_ms.or(maintenance.until),
                reasons: row.reasons.iter().map(|code| code.as_str().to_owned()).collect(),
            }
        })
        .collect();
    let cut_short =
        u32::try_from(rows.len()).map_or(true, |answered| answered < entry.candidates_total);
    TasksEntry {
        next_wake: entry.next_wake_unix_ms,
        selected: entry.selected.as_ref().map(|selected| SelectedTask {
            task_id: selected.task_id.clone(),
            stage: dispatch_stage(selected.dispatch_state),
        }),
        rows,
        cut_short,
    }
}

fn dispatch_stage(state: ScheduleDispatchState) -> DispatchStage {
    match state {
        ScheduleDispatchState::Pending => DispatchStage::Pending,
        ScheduleDispatchState::Intent => DispatchStage::Intent,
        ScheduleDispatchState::Admitted => DispatchStage::Admitted,
        ScheduleDispatchState::Rejected => DispatchStage::Rejected,
        ScheduleDispatchState::Completed => DispatchStage::Completed,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::Duration;

    use actingcommand_contract::codes::ReceiptCode;
    use actingcommand_contract::outcome::{Code, IoOp, Outcome};
    use actingcommand_contract::{
        InstancePauseStage, OriginModule, PauseObstacle, RuntimeReceiptState,
    };

    use super::{
        why_of, LimitRecord, RefusalWhy, ValueProblem, acipb_of, carries_notice, config_parameters_fact_key, failed_pause, idle, idle_action_read,
        lab_record_started, moment_of, notice_of, pause_answer, pause_verdict,
        ConfigParameterSource, EventType, FactScalar, FactValue, FailedPause, Obstacle,
        AcipbRefusal, PauseMoment, PauseOutcome, PauseSeen, PauseStage, PauseVerdict, RuntimeFactRecord,
        RuntimeFactScope, RuntimeNotice, ACCOUNT_PAUSE_SETTLES, GLOBAL_PAUSE_SETTLES,
        PAUSE_WATCH_LIMIT, PAUSE_WATCH_READS,
    };

    #[test]
    fn refreshing_invalidates_the_old_miss_even_if_the_lookup_lands_later() {
        use super::{EmptyLookup, InstanceKey};
        let item = InstanceKey(serde_json::from_value(serde_json::json!(
            "instance_0123456789abcdef0123456789abcdef"
        )).expect("instance"));
        let other = InstanceKey(serde_json::from_value(serde_json::json!(
            "instance_0123456789abcdef0123456789abcdee"
        )).expect("replacement instance"));
        let old = std::time::Instant::now();
        let settled = old + Duration::from_secs(1);
        let fresh = settled + Duration::from_secs(1);
        let mut lookup = EmptyLookup::default();
        lookup.missed(item, old, 10);
        assert!(lookup.permits(item));
        lookup.refreshing();
        lookup.missed(item, old, 11);
        assert!(!lookup.permits(item));
        lookup.settled(settled, true);
        for started in [old, settled] {
            lookup.missed(item, started, 13);
            assert!(!lookup.permits(item));
        }
        assert!(!lookup.polled(item, old, 10, 12));
        assert!(!lookup.polled(other, fresh, 12, 15));
        assert!(!lookup.permits(other));
        assert!(!lookup.polled(item, fresh, 13, 15)); // gap
        assert!(!lookup.permits(item));
        assert!(lookup.polled(item, fresh, 12, 15));
        assert!(lookup.permits(item));
        lookup.refreshing();
        lookup.settled(settled, true);
        lookup.missed(item, fresh, 16);
        assert!(lookup.permits(item));

        // A capture pending readback or an unknown result needs more than
        // a later miss. Even a second, refused refresh cannot settle the first.
        lookup.refreshing();
        lookup.settled(fresh, false);
        lookup.missed(item, fresh + Duration::from_secs(1), 17);
        assert!(!lookup.permits(item));
        lookup.refreshing();
        lookup.settled(fresh + Duration::from_secs(2), true);
        lookup.missed(item, fresh + Duration::from_secs(3), 18);
        assert!(!lookup.polled(item, fresh + Duration::from_secs(4), 16, 19));
        assert!(!lookup.permits(item));
    }

    /// #524 509k: the cards name the server an instance is bound to; one bound to none, or to an
    /// empty one, names none.
    #[test]
    fn servers_name_only_those_bound_to_one() {
        let read = BTreeMap::from([
            ("a".to_owned(), Some("jp".to_owned())),
            ("b".to_owned(), None),
            ("c".to_owned(), Some(String::new())),
        ]);
        let named = super::servers_by_alias(&read);
        assert_eq!(named, BTreeMap::from([("a".to_owned(), "jp".to_owned())]));
    }

    /// How long the Runtime takes to show a pause, here: an account's.
    const SETTLES: Duration = ACCOUNT_PAUSE_SETTLES;
    const SECOND: Duration = Duration::from_secs(1);
    const REVISION: u64 = 7;

    /// A code of the host's, which this crate does not use, by its spelling in the catalog the
    /// pinned contract crate embeds.
    fn host(spelling: &'static str) -> Code {
        Code::relayed(spelling).unwrap_or_else(|| panic!("the pinned catalog has no {spelling}"))
    }

    /// A completed pause's receipt outcome as the Runtime gives it
    /// (`RuntimeReceipt::scheduling_paused`): the success code, caused by `cause` when there is one.
    fn completed(cause: Option<Outcome>) -> Outcome {
        let success = Outcome::new(ReceiptCode::PauseSchedulingCompleted);
        match cause {
            Some(cause) => success.caused_by(cause),
            None => success,
        }
    }

    /// `scheduling_pause_standing` as the host builds it (`stages_cause`).
    fn standing(stage: InstancePauseStage, in_the_way: &[PauseObstacle]) -> Outcome {
        Outcome::new(host("scheduling_pause_standing"))
            .pause_stage(stage)
            .in_the_way(in_the_way.iter().copied())
    }

    #[test]
    fn a_pause_without_a_cause_holds() {
        assert_eq!(
            pause_answer(REVISION, &completed(None)),
            PauseOutcome::Applied { revision: REVISION, cause: None }
        );
    }

    #[test]
    fn a_standing_pause_says_its_stage_and_what_is_in_the_way() {
        let cause = standing(
            InstancePauseStage::Draining,
            &[PauseObstacle::ContainedRun, PauseObstacle::Lease],
        );
        assert_eq!(
            pause_answer(REVISION, &completed(Some(cause))),
            PauseOutcome::Standing {
                revision: REVISION,
                stage: Some(PauseStage::Draining),
                in_the_way: Some(vec![Obstacle::ContainedRun, Obstacle::Lease]),
            }
        );
        // Nothing in the way at that read, the hand-back not finished.
        let cause = standing(InstancePauseStage::Paused, &[]);
        assert_eq!(
            pause_answer(REVISION, &completed(Some(cause))),
            PauseOutcome::Standing {
                revision: REVISION,
                stage: Some(PauseStage::Paused),
                in_the_way: Some(Vec::new()),
            }
        );
    }

    #[test]
    fn a_standing_pause_whose_check_failed_is_read_from_the_first_cause() {
        let failure =
            Outcome::from_io_error(&std::io::Error::from(std::io::ErrorKind::TimedOut), IoOp::Read);
        let cause =
            standing(InstancePauseStage::Paused, &[PauseObstacle::CheckFailed]).caused_by(failure);
        assert_eq!(
            pause_answer(REVISION, &completed(Some(cause))),
            PauseOutcome::Standing {
                revision: REVISION,
                stage: Some(PauseStage::Paused),
                in_the_way: Some(vec![Obstacle::CheckFailed]),
            }
        );
    }

    #[test]
    fn a_resume_or_a_shutdown_during_the_stages_says_so() {
        let lifted = Outcome::new(host("scheduling_pause_lifted_by_resume"))
            .pause_stage(InstancePauseStage::Draining);
        assert_eq!(
            pause_answer(REVISION, &completed(Some(lifted))),
            PauseOutcome::LiftedByResume { revision: REVISION, stage: Some(PauseStage::Draining) }
        );
        let kept = Outcome::new(host("scheduling_pause_kept_at_shutdown"))
            .pause_stage(InstancePauseStage::Paused);
        assert_eq!(
            pause_answer(REVISION, &completed(Some(kept))),
            PauseOutcome::KeptAtShutdown { revision: REVISION, stage: Some(PauseStage::Paused) }
        );
    }

    #[test]
    fn a_cause_this_console_does_not_read_holds_and_is_kept() {
        let other = Outcome::new(host("scheduling_resume_without_reconnect"));
        assert_eq!(
            pause_answer(REVISION, &completed(Some(other))),
            PauseOutcome::Applied {
                revision: REVISION,
                cause: Some("scheduling_resume_without_reconnect".to_owned()),
            }
        );
    }

    #[test]
    fn a_received_cause_with_words_this_build_does_not_read_keeps_none_of_them() {
        // As a newer Runtime might answer it: a stage and an obstacle the pinned contract lacks.
        let outcome: Outcome = serde_json::from_value(serde_json::json!({
            "code": "request_pause_scheduling_completed",
            "category": "success",
            "values": {},
            "causes": [{
                "code": "scheduling_pause_standing",
                "category": "info",
                "relation": "caused_by",
                "values": {"pause_stage": "parked", "in_the_way": ["contained_run", "new_word"]},
            }],
        }))
        .expect("a receipt outcome's form");
        assert_eq!(
            pause_answer(REVISION, &outcome),
            PauseOutcome::Standing { revision: REVISION, stage: None, in_the_way: None }
        );
        // No list at all is an empty one.
        let outcome: Outcome = serde_json::from_value(serde_json::json!({
            "code": "request_pause_scheduling_completed",
            "category": "success",
            "values": {},
            "causes": [{
                "code": "scheduling_pause_standing",
                "category": "info",
                "relation": "caused_by",
                "values": {"pause_stage": "paused"},
            }],
        }))
        .expect("a receipt outcome's form");
        assert_eq!(
            pause_answer(REVISION, &outcome),
            PauseOutcome::Standing {
                revision: REVISION,
                stage: Some(PauseStage::Paused),
                in_the_way: Some(Vec::new()),
            }
        );
    }

    #[test]
    fn a_standing_record_says_its_stage_what_was_in_the_way_and_a_failed_check() {
        // As the ledger window reads it: the public projection, codes only.
        let record =
            standing(InstancePauseStage::Draining, &[PauseObstacle::ContainedRun]).codes_only();
        assert_eq!(
            moment_of(&record),
            Some(PauseMoment::Standing {
                stage: Some(PauseStage::Draining),
                in_the_way: Some(vec![Obstacle::ContainedRun]),
                cause: None,
            })
        );
        let failure =
            Outcome::from_io_error(&std::io::Error::from(std::io::ErrorKind::TimedOut), IoOp::Read);
        let record = standing(InstancePauseStage::Paused, &[PauseObstacle::CheckFailed])
            .caused_by(failure)
            .codes_only();
        assert_eq!(
            moment_of(&record),
            Some(PauseMoment::Standing {
                stage: Some(PauseStage::Paused),
                in_the_way: Some(vec![Obstacle::CheckFailed]),
                cause: Some("foreign_os_error".to_owned()),
            })
        );
    }

    #[test]
    fn the_records_of_no_member_say_which_moment_alone() {
        for (code, moment) in [
            ("scheduling_pause_settled", PauseMoment::Settled),
            ("scheduling_resume_without_reconnect", PauseMoment::ResumedWithoutReconnect),
            ("scheduling_resume_without_backend", PauseMoment::ResumedWithoutBackend),
            ("scheduling_resume_reconnect_deferred", PauseMoment::ResumedReconnectDeferred),
        ] {
            let record = Outcome::new(host(code)).codes_only();
            assert_eq!(moment.code(), code);
            assert_eq!(moment_of(&record), Some(moment), "{code}");
        }
    }

    #[test]
    fn a_pause_kept_at_a_shutdown_says_where_it_stood() {
        let record = Outcome::new(host("scheduling_pause_kept_at_shutdown"))
            .pause_stage(InstancePauseStage::Paused)
            .codes_only();
        assert_eq!(
            moment_of(&record),
            Some(PauseMoment::KeptAtShutdown { stage: Some(PauseStage::Paused) })
        );
    }

    #[test]
    fn a_battle_seen_over_is_its_pause_lifted_by_the_runtime() {
        // As the Runtime writes it (`host/pause_expiry.rs:310-313, 347-348` at 51426808), the
        // pause's reason and the stage it was lifted in beside the code, then as the ledger window
        // reads it.
        let record = Outcome::new(host("realtime_battle_left"))
            .pause_reason("takeover.running_out")
            .pause_stage(InstancePauseStage::Released)
            .codes_only();
        // The projection drops the reason, a name: the code alone says which pause it was.
        assert!(record.value("pause_reason").is_none());
        assert_eq!(PauseMoment::BattleLeft.code(), "realtime_battle_left");
        assert_eq!(moment_of(&record), Some(PauseMoment::BattleLeft));
    }

    /// Runtime 0.12.197: a pause kept beside another application's battle that a person let go,
    /// and a takeover handed over at its deadline, the battle's own with the hand-over's warning as
    /// its cause (runtime-host `host/pause_expiry.rs:352-357`, `host/realtime/at_deadline.rs:
    /// 300-313` at 85472454), as the ledger window reads them.
    #[test]
    fn a_battle_let_go_and_a_hand_over_at_the_deadline_are_moments_of_the_pause() {
        let let_go = Outcome::new(host("realtime_battle_let_go"))
            .pause_reason("takeover.running_out")
            .pause_stage(InstancePauseStage::Released)
            .codes_only();
        assert_eq!(PauseMoment::BattleLetGo.code(), "realtime_battle_let_go");
        assert_eq!(moment_of(&let_go), Some(PauseMoment::BattleLetGo));
        // As the host writes it (`host/realtime/at_deadline.rs:278-280`): the catalog asks for both.
        let warning = Outcome::new(host("realtime_hand_over_unresumed"))
            .alias("alpha")
            .due_at_unix_ms(1_798_000_000_000_u64);
        let own = Outcome::new(host("realtime_hand_over_at_deadline"))
            .pause_reason("agent.realtime")
            .caused_by(warning)
            .codes_only();
        let cause = Some("realtime_hand_over_unresumed".to_owned());
        assert_eq!(moment_of(&own), Some(PauseMoment::HandOverAtDeadline { cause }));
        let beside = Outcome::new(host("realtime_hand_over_at_deadline"))
            .pause_reason("agent.realtime")
            .codes_only();
        assert_eq!(moment_of(&beside), Some(PauseMoment::HandOverAtDeadline { cause: None }));
        assert_eq!(
            PauseMoment::HandOverAtDeadline { cause: None }.code(),
            "realtime_hand_over_at_deadline"
        );
    }

    #[test]
    fn a_hold_lifted_not_quiet_keeps_what_was_in_the_way_and_its_failure_but_not_whose() {
        let record = Outcome::new(host("scheduling_pause_lifted_not_quiet"))
            .pause_reason("lab-record-1")
            .in_the_way([PauseObstacle::QueuedEntry])
            .caused_by(Outcome::new(host("scheduling_pause_release_busy")))
            .codes_only();
        // The projection drops the hold's reason, a name.
        assert!(record.value("pause_reason").is_none());
        assert_eq!(
            moment_of(&record),
            Some(PauseMoment::LiftedNotQuiet {
                in_the_way: Some(vec![Obstacle::QueuedEntry]),
                cause: Some("scheduling_pause_release_busy".to_owned()),
            })
        );
        // Another party held the admission guard: nothing read in the way.
        let record = Outcome::new(host("scheduling_pause_lifted_not_quiet"))
            .in_the_way(std::iter::empty::<PauseObstacle>())
            // Runtime 0.12.160 (HOLD-WAIT): the drain's failure names the runs still in flight.
            .caused_by(Outcome::new(host("scheduling_pause_drain_incomplete")).count(1))
            .codes_only();
        assert_eq!(
            moment_of(&record),
            Some(PauseMoment::LiftedNotQuiet {
                in_the_way: Some(Vec::new()),
                cause: Some("scheduling_pause_drain_incomplete".to_owned()),
            })
        );
    }

    #[test]
    fn another_record_of_a_device_state_is_no_moment_of_a_pause() {
        // The emulator watch's and the idle check's, written as the same phase.
        for code in ["emulator_autostart_skipped", "instance_idle_action"] {
            let record = Outcome::new(host(code)).codes_only();
            assert_eq!(moment_of(&record), None, "{code}");
        }
        // A pause's receipt's cause, which no record carries on top.
        let lifted = Outcome::new(host("scheduling_pause_lifted_by_resume"))
            .pause_stage(InstancePauseStage::Draining)
            .codes_only();
        assert_eq!(moment_of(&lifted), None);
    }

    #[test]
    fn a_record_with_words_this_build_does_not_read_keeps_none_of_them() {
        // As a newer Runtime might write it: a stage and an obstacle the pinned contract lacks.
        let record: Outcome = serde_json::from_value(serde_json::json!({
            "code": "scheduling_pause_standing",
            "category": "info",
            "values": {"pause_stage": "parked", "in_the_way": ["lease", "new_word"]},
        }))
        .expect("a record outcome's form");
        assert_eq!(
            moment_of(&record),
            Some(PauseMoment::Standing { stage: None, in_the_way: None, cause: None })
        );
    }

    #[test]
    fn a_record_past_its_bound_is_told_apart_by_its_key() {
        // As the preflight answers it (Runtime 805c45b7 `contracts/runtime-config.md:2948`).
        let refused = |key: Option<&str>, count: i64, limit: i64| -> Outcome {
            let mut values = serde_json::json!({"operation": "configure_settings", "count": count, "limit_count": limit});
            if let Some(key) = key {
                values["fact_key"] = serde_json::json!(key);
            }
            serde_json::from_value(serde_json::json!({
                "code": "runtime_fact_record_list_too_large",
                "category": "error",
                "values": values,
            }))
            .expect("a refusal's form")
        };
        let why = |key, count, limit| why_of("runtime_fact_record_list_too_large", Some(&refused(key, count, limit)));
        assert_eq!(
            why(Some("host.config_overrides"), 257, 256),
            RefusalWhy::AtLimit { record: LimitRecord::Overrides, count: Some(257), limit: Some(256) }
        );
        assert_eq!(
            why(Some("config.parameters.instance.instance_0123"), 65, 64),
            RefusalWhy::AtLimit {
                record: LimitRecord::Section("instance.instance_0123".to_owned()),
                count: Some(65),
                limit: Some(64)
            }
        );
        assert_eq!(
            why(Some("device.screen"), 3, 2),
            RefusalWhy::AtLimit { record: LimitRecord::Other(Some("device.screen".to_owned())), count: Some(3), limit: Some(2) }
        );
        assert!(matches!(why(None, 1, 1), RefusalWhy::AtLimit { record: LimitRecord::Other(None), .. }));
        // The persist failure keeps its own class; an unknown code is Other.
        assert_eq!(why_of("host_config_overrides_persist_failed", None), RefusalWhy::NotSaved);
        assert_eq!(why_of("some_new_code", None), RefusalWhy::Other);
    }

    #[test]
    fn an_acipb_refusal_says_its_code_and_why_after_the_projection() {
        // As the admission writes it (Runtime ed6d713b runtime-host `host/input.rs:61-82`): the
        // code on top, its `acipb_problem`, and a value the projection drops.
        let refused = |code: &str, problem: &str| -> Outcome {
            serde_json::from_value(serde_json::json!({
                "code": code,
                "category": "error",
                "values": {"acipb_problem": problem, "raw_text": "dropped"},
            }))
            .expect("a record outcome's form")
        };
        for (code, problem, frame_required) in [
            ("input_acipb_frame_required", "frame_missing", true),
            ("input_acipb_unsupported", "point_outside", false),
            ("input_acipb_unsupported", "plan_unusable", false),
            ("input_acipb_unsupported", "key_unsupported", false),
            ("input_acipb_unsupported", "text_unsupported", false),
        ] {
            let refusal = acipb_of(&refused(code, problem).codes_only());
            assert_eq!(
                refusal,
                Some(AcipbRefusal { frame_required, problem: Some(problem.to_owned()) }),
                "{code} {problem}"
            );
            assert_eq!(refusal.map(|refusal| refusal.code()), Some(code));
        }
        // Under another code, as a cause: found there.
        let under: Outcome = serde_json::from_value(serde_json::json!({
            "code": "contained_task_page_unknown",
            "category": "error",
            "values": {},
            "causes": [{
                "code": "input_acipb_unsupported",
                "category": "error",
                "relation": "caused_by",
                "values": {"acipb_problem": "key_unsupported"},
            }],
        }))
        .expect("a record outcome's form");
        assert_eq!(
            acipb_of(&under.codes_only()),
            Some(AcipbRefusal { frame_required: false, problem: Some("key_unsupported".to_owned()) })
        );
        // Another code anywhere: none.
        let other: Outcome = serde_json::from_value(serde_json::json!({
            "code": "application_not_foreground",
            "category": "error",
            "values": {},
        }))
        .expect("a record outcome's form");
        assert_eq!(acipb_of(&other), None);
    }

    /// A `runtime.failed` record's outcome as the Runtime 0.12.76 writes it, with values the
    /// public projection drops (`attempts`, `next_occurrence_unix_ms`), before that projection.
    fn notice_record(
        code: &str,
        category: &str,
        operation: &str,
        failure: Option<&str>,
    ) -> Outcome {
        let mut values = serde_json::json!({
            "operation": operation,
            "attempts": 3,
            "next_occurrence_unix_ms": 1_763_700_000_000_u64,
        });
        if let Some(failure) = failure {
            values["failure_code"] = serde_json::Value::from(failure);
        }
        serde_json::from_value(serde_json::json!({
            "code": code,
            "category": category,
            "values": values,
        }))
        .expect("a record outcome's form")
    }

    #[test]
    fn a_notice_says_which_record_with_its_failure_code_as_its_cause() {
        // The projection keeps the operation and the failure code, and drops the counts and times.
        let written = notice_record(
            "instance_unavailable_probe_failed",
            "warning",
            "run_unavailable_probe",
            Some("paired_backend_open_failed"),
        );
        assert!(written.value("attempts").is_some());
        let projected = written.codes_only();
        assert!(projected.value("attempts").is_none());
        assert!(projected.value("next_occurrence_unix_ms").is_none());
        assert_eq!(
            projected.value("operation").and_then(|value| value.as_str()),
            Some("run_unavailable_probe")
        );
        let cause = || Some("paired_backend_open_failed".to_owned());
        for (code, category, operation, failure, notice) in [
            (
                "instance_unavailable_probe_failed",
                "warning",
                "run_unavailable_probe",
                Some("paired_backend_open_failed"),
                RuntimeNotice::ProbeFailed { cause: cause() },
            ),
            // A failure the catalog does not list is left out.
            (
                "instance_unavailable_probe_failed",
                "warning",
                "run_unavailable_probe",
                None,
                RuntimeNotice::ProbeFailed { cause: None },
            ),
            (
                "instance_unavailable_probe_passed",
                "info",
                "run_unavailable_probe",
                Some("paired_backend_open_failed"),
                RuntimeNotice::ProbePassed { cause: cause() },
            ),
            (
                "instance_unavailable_awaiting_person",
                "warning",
                "queue_unavailable_probes",
                Some("paired_backend_open_failed"),
                RuntimeNotice::AwaitingPerson { cause: cause() },
            ),
            // A probe panicked: no more probes of this unavailability.
            (
                "instance_unavailable_awaiting_person",
                "warning",
                "queue_unavailable_probes",
                Some("panic_caught"),
                RuntimeNotice::ProbesStopped,
            ),
            (
                "fact_store_capacity_share_reached",
                "warning",
                "publish_facts",
                None,
                RuntimeNotice::FactShareReached,
            ),
        ] {
            let record = notice_record(code, category, operation, failure).codes_only();
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&record), Some(notice), "{code} {failure:?}");
        }
        // An entry-blocked instance's records (Runtime 0.12.77), as `host/entry_blocks.rs`
        // 1545-1616 and 1843-1854 at 3285143f write them, with the values the projection drops.
        let entry_record = |code: &str, extra: serde_json::Value| {
            let mut values = serde_json::json!({
                "operation": "instance_entry_block",
                "task_id": "daily_mail",
                "decision_id": "d-1",
                "observed_at_unix_ms": 1_763_700_000_000_u64,
                "failure_code": "contained_task_page_unknown",
            });
            for (key, value) in extra.as_object().expect("an object") {
                values[key] = value.clone();
            }
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": "warning",
                "values": values,
            }))
            .expect("a record outcome's form");
            written.codes_only()
        };
        let entry_cause = || Some("contained_task_page_unknown".to_owned());
        let waited = entry_record(
            "instance_entry_blocked_awaiting_person",
            serde_json::json!({"elapsed_ms": 3_600_000_u64, "limit_ms": 3_600_000_u64}),
        );
        assert!(waited.value("elapsed_ms").is_none());
        assert!(waited.value("task_id").is_none());
        assert_eq!(
            notice_of(&waited),
            Some(RuntimeNotice::EntryAwaitingPerson { cause: entry_cause() })
        );
        for end in ["exhausted", "update_dialog", "worker_panicked"] {
            let failed = entry_record(
                "instance_entry_blocked_recovery_failed",
                serde_json::json!({
                    "entry_recovery_end": end,
                    "trigger_rule": "page_unknown",
                    "next_occurrence_unix_ms": 1_763_700_600_000_u64,
                }),
            );
            assert!(failed.value("next_occurrence_unix_ms").is_none());
            assert_eq!(
                notice_of(&failed),
                Some(RuntimeNotice::EntryRecoveryFailed {
                    end: Some(end.to_owned()),
                    cause: entry_cause()
                }),
                "{end}"
            );
        }
        let set_aside = entry_record(
            "instance_entry_task_set_aside_reported",
            serde_json::json!({
                "count": 3,
                "limit_count": 3,
                "window_end_unix_ms": 1_763_740_000_000_u64,
            }),
        );
        assert!(set_aside.value("window_end_unix_ms").is_none());
        let notice = RuntimeNotice::EntryTaskSetAside { cause: entry_cause() };
        assert_eq!(notice.code(), "instance_entry_task_set_aside_reported");
        assert_eq!(notice_of(&set_aside), Some(notice));
        // A task failing at its entry while nothing else runs (Runtime 0.12.144, E5), as
        // `host/entry_blocks.rs` 2230-2258 at 9a35798f writes it: what it counted and for how long
        // the projection drops, and its notice says neither.
        let failing_alone = entry_record(
            "instance_entry_task_failing_awaiting_person",
            serde_json::json!({
                "count": 5,
                "elapsed_ms": 3_700_000_u64,
                "limit_ms": 3_600_000_u64,
            }),
        );
        for dropped in ["count", "elapsed_ms", "limit_ms", "task_id", "decision_id"] {
            assert!(failing_alone.value(dropped).is_none(), "{dropped}");
        }
        let notice = RuntimeNotice::EntryTaskFailing { cause: entry_cause() };
        assert_eq!(notice.code(), "instance_entry_task_failing_awaiting_person");
        assert_eq!(notice_of(&failing_alone), Some(notice));
        // A switch before a run that keeps failing (Runtime 0.12.147, SWITCH-ALERT): its step and
        // its cause are kept, how many times and for how long are not.
        let switching = entry_record(
            "instance_switch_failing_awaiting_person",
            serde_json::json!({
                "count": 2,
                "elapsed_ms": 3_700_000_u64,
                "limit_ms": 3_600_000_u64,
                "application_switch_step": "startup_package",
            }),
        );
        for dropped in ["count", "elapsed_ms", "limit_ms"] {
            assert!(switching.value(dropped).is_none(), "{dropped}");
        }
        let notice = RuntimeNotice::SwitchFailing {
            step: Some("startup_package".to_owned()),
            cause: entry_cause(),
        };
        assert_eq!(notice.code(), "instance_switch_failing_awaiting_person");
        assert_eq!(notice_of(&switching), Some(notice));
        // A run that broke its own account (Runtime 0.12.149): its check's code is kept, the
        // alias it names is not.
        let breach = entry_record(
            "contained_task_breach_contained",
            serde_json::json!({"alias": "alpha"}),
        );
        assert!(breach.value("alias").is_none());
        let notice = RuntimeNotice::BreachContained { cause: entry_cause() };
        assert_eq!(notice.code(), "contained_task_breach_contained");
        assert_eq!(notice_of(&breach), Some(notice));
        // A task that kept failing through its longest waits (Runtime 0.12.100, #503 PACE), with
        // the values the projection drops.
        let failing = entry_record(
            "instance_task_failure_set_aside_reported",
            serde_json::json!({
                "count": 7,
                "limit_count": 7,
                "window_end_unix_ms": 1_763_740_000_000_u64,
            }),
        );
        assert!(failing.value("window_end_unix_ms").is_none());
        let notice = RuntimeNotice::TaskFailureSetAside { cause: entry_cause() };
        assert_eq!(notice.code(), "instance_task_failure_set_aside_reported");
        assert_eq!(notice_of(&failing), Some(notice));
        // Facts reclaimed (0.12.103, #503 FACT-R) and the held automatic emulator starts (0.12.102,
        // #503 MEM): only the code chooses the words, and a failed commit read its failure.
        for (code, category, failure, notice) in [
            ("fact_store_expired_facts_reclaimed", "warning", None, RuntimeNotice::FactsReclaimed),
            ("emulator_autostart_commit_short", "warning", None, RuntimeNotice::CommitShort),
            (
                "emulator_autostart_commit_unknown",
                "warning",
                Some("paired_backend_open_failed"),
                RuntimeNotice::CommitUnknown { cause: cause() },
            ),
            ("emulator_autostart_commit_ready", "info", None, RuntimeNotice::CommitReady),
            ("emulator_relief_unavailable", "warning", None, RuntimeNotice::ReliefUnavailable),
            ("emulator_relief_ended", "info", None, RuntimeNotice::ReliefEnded),
        ] {
            let record = notice_record(code, category, "publish_facts", failure).codes_only();
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&record), Some(notice), "{code}");
        }
        // An emulator relief stopped (0.12.105, #503 MEM-R): the projection keeps why relief chose
        // it and drops the alias and the bytes; a record without the value says no why.
        let relief = |why: Option<&str>| {
            let mut values = serde_json::json!({
                "operation": "publish_facts",
                "alias": "alpha",
                "commit_available_bytes": 4_000_000_000_u64,
                "commit_limit_bytes": 110_000_000_000_u64,
                "commit_relief_bytes": 6_442_450_944_u64,
            });
            if let Some(why) = why {
                values["relief_cause"] = serde_json::json!(why);
            }
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": "emulator_stopped_commit_short",
                "category": "warning",
                "values": values,
            }))
            .expect("a record outcome's form");
            written.codes_only()
        };
        for why in ["entry_blocked", "idle"] {
            let projected = relief(Some(why));
            assert!(projected.value("alias").is_none());
            assert!(projected.value("commit_available_bytes").is_none());
            let notice = RuntimeNotice::ReliefStopped { why: Some(why.to_owned()) };
            assert_eq!(notice.code(), "emulator_stopped_commit_short");
            assert_eq!(notice_of(&projected), Some(notice), "{why}");
        }
        assert_eq!(notice_of(&relief(None)), Some(RuntimeNotice::ReliefStopped { why: None }));
        // An emulator restart that had to start the emulator after all (0.12.108, #503 MEM-3):
        // what held its start is the record's cause, which the projection keeps.
        let held_codes = [
            ("recovery_emulator_start_commit_short", "warning"),
            ("recovery_emulator_start_behind_another", "info"),
        ];
        for (held_by, held_category) in held_codes {
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": "recovery_emulator_start_hand_off_refused",
                "category": "warning",
                "values": {"operation": "publish_facts", "alias": "alpha"},
                "causes": [{
                    "code": held_by,
                    "category": held_category,
                    "relation": "caused_by",
                    "values": {},
                }],
            }))
            .expect("a record outcome's form");
            let projected = written.codes_only();
            assert!(projected.value("alias").is_none());
            let notice = RuntimeNotice::RecoveryStartForced { held_by: Some(held_by.to_owned()) };
            assert_eq!(notice.code(), "recovery_emulator_start_hand_off_refused");
            assert_eq!(notice_of(&projected), Some(notice), "{held_by}");
        }
        // A standard pack's rule its package does not fit (0.12.106 and 0.12.108): a lifecycle
        // record, which carries notices as a failed one does; only the code chooses the words.
        assert!(carries_notice(&EventType::RuntimeFailed));
        assert!(carries_notice(&EventType::RuntimeLifecycleObserved));
        for (code, category, notice) in [
            (
                "standard_pack_rule_outcome_undeclared",
                "error",
                RuntimeNotice::RuleOutcomeUndeclared,
            ),
            (
                "standard_pack_rule_maximum_not_opted_in",
                "warning",
                RuntimeNotice::RuleMaximumNotOptedIn,
            ),
        ] {
            let record = notice_record(code, category, "publish_facts", None).codes_only();
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&record), Some(notice), "{code}");
        }
        // A placement of the emulator host program held (0.12.155, HOSTDESK-HELD), as the
        // public projection hands it on: of its values only `placement_hold`, a vocabulary token;
        // which desktops and which programs ran it drops. Built as projected, since the pinned
        // key table may not have the keys yet.
        for hold in
            ["emulator_running", "busy_process", "service_twice", "host_ambiguous", "changed_meanwhile"]
        {
            let projected: Outcome = serde_json::from_value(serde_json::json!({
                "code": "emulator_host_placement_held",
                "category": "warning",
                "values": {"placement_hold": hold},
            }))
            .expect("a record outcome's form");
            let notice = RuntimeNotice::PlacementHeld { hold: Some(hold.to_owned()) };
            assert_eq!(notice.code(), "emulator_host_placement_held");
            assert_eq!(notice_of(&projected), Some(notice), "{hold}");
        }
        let bare: Outcome = serde_json::from_value(serde_json::json!({
            "code": "emulator_host_placement_held",
            "category": "warning",
            "values": {},
        }))
        .expect("a record outcome's form");
        assert_eq!(notice_of(&bare), Some(RuntimeNotice::PlacementHeld { hold: None }));
        // A rest withheld (0.12.181) and a channel judged slow, still slow, back (0.12.181), as
        // the public projection hands them on: only `idle_hold`, `signal_kind`.
        for hold in ["next_work_close", "other_in_front", "handset_unready"] {
            let projected: Outcome = serde_json::from_value(serde_json::json!({
                "code": "instance_idle_rest_withheld",
                "category": "warning",
                "values": {"idle_hold": hold},
            }))
            .expect("a record outcome's form");
            let notice = RuntimeNotice::RestWithheld { hold: Some(hold.to_owned()) };
            assert_eq!(notice.code(), "instance_idle_rest_withheld");
            assert_eq!(notice_of(&projected), Some(notice), "{hold}");
        }
        let signal = || Some("capture_acquire".to_owned());
        for (code, category, notice) in [
            ("perf_signal_slow", "warning", RuntimeNotice::ChannelSlow { signal: signal() }),
            (
                "perf_signal_slow_unresolved",
                "warning",
                RuntimeNotice::ChannelSlowAfterRestart { signal: signal() },
            ),
            ("perf_signal_recovered", "info", RuntimeNotice::ChannelRecovered { signal: signal() }),
        ] {
            let projected: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": category,
                "values": {"signal_kind": "capture_acquire"},
            }))
            .expect("a record outcome's form");
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&projected), Some(notice), "{code}");
        }
        // The automatic starts put off for physical memory, the memory back, and the start gone on
        // after its longest wait (0.12.191, #503 MEM-5), as written and then projected: only the
        // code chooses the words; the alias, the bytes and the time are dropped.
        for (code, category, notice) in [
            ("emulator_autostart_memory_short", "warning", RuntimeNotice::MemoryShort),
            ("emulator_autostart_memory_ready", "info", RuntimeNotice::MemoryReady),
            ("emulator_autostart_memory_waited_out", "warning", RuntimeNotice::MemoryWaitedOut),
        ] {
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": category,
                "values": {
                    "alias": "alpha",
                    "elapsed_ms": 65_000,
                    "memory_available_bytes": 1_000_000_000_u64,
                    "memory_total_bytes": 16_000_000_000_u64,
                    "memory_reserve_bytes": 2_000_000_000_u64,
                },
            }))
            .expect("a record outcome's form");
            let projected = written.codes_only();
            assert!(projected.value("alias").is_none(), "{code}");
            assert!(projected.value("memory_available_bytes").is_none(), "{code}");
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&projected), Some(notice), "{code}");
        }
        // A standby package set aside (0.12.192, Workflow #526 standby): the projection keeps
        // `standby_problem` and drops the alias, the package, the count and the time.
        for problem in ["run_failed", "not_registered", "end_page_unlisted"] {
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": "instance_idle_standby_set_aside",
                "category": "warning",
                "values": {
                    "operation": "run_idle_action",
                    "alias": "alpha",
                    "package_id": "neutral_standby",
                    "standby_problem": problem,
                    "attempts": 2,
                    "next_eligible_unix_ms": 1_763_740_000_000_u64,
                },
            }))
            .expect("a record outcome's form");
            let projected = written.codes_only();
            assert!(projected.value("alias").is_none());
            assert!(projected.value("package_id").is_none());
            let notice = RuntimeNotice::StandbySetAside { problem: Some(problem.to_owned()) };
            assert_eq!(notice.code(), "instance_idle_standby_set_aside");
            assert_eq!(notice_of(&projected), Some(notice), "{problem}");
        }
        let bare: Outcome = serde_json::from_value(serde_json::json!({
            "code": "instance_idle_standby_set_aside",
            "category": "warning",
            "values": {},
        }))
        .expect("a record outcome's form");
        assert_eq!(notice_of(&bare), Some(RuntimeNotice::StandbySetAside { problem: None }));
        // #524 509y: a task held paused, with why and the failure; a reading left unresolved and
        // read again, with its problem; as projected, the task and the reading's id dropped.
        let held: Outcome = serde_json::from_value(serde_json::json!({
            "code": "policy_task_pause_held",
            "category": "warning",
            "values": {"pause_cause": "unrecorded_screen", "failure_code": "contained_task_linear_unrecorded_screen"},
        }))
        .expect("a record outcome's form");
        let notice = RuntimeNotice::PauseHeld {
            cause: Some("unrecorded_screen".to_owned()),
            failure: Some("contained_task_linear_unrecorded_screen".to_owned()),
        };
        assert_eq!(notice.code(), "policy_task_pause_held");
        assert_eq!(notice_of(&held), Some(notice));
        for (code, unresolved) in [
            ("contained_task_resource_reading_unresolved", true),
            ("contained_task_resource_reading_recovered", false),
        ] {
            let reading: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": if unresolved { "warning" } else { "info" },
                "values": {"reading_problem": "low_confidence"},
            }))
            .expect("a record outcome's form");
            let problem = Some("low_confidence".to_owned());
            let notice = if unresolved {
                RuntimeNotice::ReadingUnresolved { problem }
            } else {
                RuntimeNotice::ReadingRecovered { problem }
            };
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&reading), Some(notice), "{code}");
        }
        // Workflow #526 rest here (0.12.193) and the adb guard of an external step (0.12.194), as
        // written and then projected: the projection keeps `idle_hold` and `adb_refusal`, and drops
        // the aliases, the counts, the time, the application, the runner, the subcommand and the
        // processes.
        for (code, category, values, notice) in [
            (
                "instance_idle_rest_here_set_aside",
                "warning",
                serde_json::json!({
                    "operation": "run_idle_action",
                    "alias": "alpha",
                    "attempts": 1,
                    "remaining_count": 2,
                    "next_eligible_unix_ms": 1_763_740_000_000_u64,
                }),
                RuntimeNotice::RestHereSetAside,
            ),
            (
                "instance_idle_rest_here_not_back",
                "warning",
                serde_json::json!({
                    "operation": "run_idle_action",
                    "alias": "alpha",
                    "idle_hold": "handset_unready",
                    "idle_hold_alias": "beta",
                }),
                RuntimeNotice::RestHereNotBack { hold: Some("handset_unready".to_owned()) },
            ),
            (
                "instance_idle_rest_here_not_back",
                "warning",
                serde_json::json!({"operation": "run_idle_action", "alias": "alpha"}),
                RuntimeNotice::RestHereNotBack { hold: None },
            ),
            (
                "instance_idle_rest_here_taken_meanwhile",
                "info",
                serde_json::json!({
                    "operation": "run_idle_action",
                    "alias": "alpha",
                    "application_id": "com.example.other",
                }),
                RuntimeNotice::RestHereTakenMeanwhile,
            ),
            (
                "external_adb_command_refused",
                "warning",
                serde_json::json!({
                    "pack_operation_id": "external",
                    "external_runner": "engine_a",
                    "subcommand": "kill-server",
                    "adb_refusal": "command_not_allowed",
                    "count": 2,
                }),
                RuntimeNotice::AdbCommandRefused { refusal: Some("command_not_allowed".to_owned()) },
            ),
            (
                "external_adb_server_changed",
                "error",
                serde_json::json!({
                    "pack_operation_id": "external",
                    "external_runner": "engine_a",
                    "replaced_pid": 4_100,
                    "pid": 4_200,
                }),
                RuntimeNotice::AdbServerChanged,
            ),
        ] {
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": category,
                "values": values,
            }))
            .expect("a record outcome's form");
            let projected = written.codes_only();
            for dropped in ["alias", "idle_hold_alias", "application_id", "external_runner", "subcommand", "count"] {
                assert!(projected.value(dropped).is_none(), "{code} {dropped}");
            }
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&projected), Some(notice), "{code}");
        }
        // Another `runtime.failed` record: the scheduler driver's after a stopped run.
        let stopped = Outcome::new(host("contained_task_cancelled")).codes_only();
        assert_eq!(notice_of(&stopped), None);
    }

    /// Runtime 0.12.197: the ten records of the adb gate the Runtime keeps, each with the values
    /// the catalog gives it (`contracts/outcome-codes/adb-gate-link.json` at 85472454), as the
    /// ledger window reads them: the projection keeps the reason, the request and what is in the
    /// way, and drops who, where, which process, how often and when.
    #[test]
    fn the_adb_gates_records_say_why_and_never_who() {
        let words = |text: &str| Some(text.to_owned());
        for (code, category, values, notice) in [
            (
                "adb_gate_program_refused",
                "warning",
                serde_json::json!({
                    "adb_gate_refusal": "not_listed",
                    "adb_request": "looks_at_devices",
                    "adb_path": "tools/platform-tools/adb.exe",
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "program": "apps/speaker.exe",
                    "actual_sha256": format!("sha256:{}", "ab".repeat(32)),
                }),
                RuntimeNotice::GateProgramRefused {
                    refusal: words("not_listed"),
                    request: words("looks_at_devices"),
                    beyond_lent: None,
                },
            ),
            (
                "adb_gate_refusals_counted",
                "info",
                serde_json::json!({
                    "count": 4,
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "adb_gate_refusal": "other_adb",
                    "program": "apps/speaker.exe",
                }),
                RuntimeNotice::GateRefusalsCounted { refusal: words("other_adb"), beyond_lent: None },
            ),
            (
                "adb_gate_refusals_observed",
                "info",
                serde_json::json!({"count": 2, "at_unix_ms": 1_766_000_000_000_u64}),
                RuntimeNotice::GateRefusalsObserved { refusal: None, beyond_lent: None },
            ),
            (
                "adb_gate_server_closed",
                "warning",
                serde_json::json!({
                    "pid": 4_100,
                    "program": "apps/other/adb.exe",
                    "adb_port": 5037,
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "count": 1,
                }),
                RuntimeNotice::GateServerClosed,
            ),
            (
                "adb_gate_server_started",
                "info",
                serde_json::json!({"pid": 4_200, "adb_port": 5038, "at_unix_ms": 1_766_000_000_000_u64}),
                RuntimeNotice::GateServerStarted,
            ),
            (
                "adb_gate_server_taken_on",
                "info",
                serde_json::json!({"pid": 4_200, "adb_port": 5038, "at_unix_ms": 1_766_000_000_000_u64}),
                RuntimeNotice::GateServerTakenOn,
            ),
            (
                "adb_gate_relieved",
                "info",
                serde_json::json!({"pid": 4_300, "at_unix_ms": 1_766_000_000_000_u64, "replaced_pid": 4_000}),
                RuntimeNotice::GateRelieved,
            ),
            (
                "adb_gate_news_lost",
                "warning",
                serde_json::json!({"pid": 4_300, "count": 12}),
                RuntimeNotice::GateNewsLost,
            ),
            (
                "adb_gate_not_standing",
                "warning",
                serde_json::json!({"adb_gate_trouble": "port_other_program", "pid": 4_100}),
                RuntimeNotice::GateNotStanding { trouble: words("port_other_program") },
            ),
            (
                "adb_gate_server_unready",
                "warning",
                serde_json::json!({"adb_gate_trouble": "server_not_started"}),
                RuntimeNotice::GateServerUnready { trouble: words("server_not_started") },
            ),
        ] {
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": category,
                "values": values,
            }))
            .expect("a record outcome's form");
            let projected = written.codes_only();
            for dropped in
                ["program", "actual_sha256", "adb_path", "pid", "count", "at_unix_ms", "adb_port"]
            {
                assert!(projected.value(dropped).is_none(), "{code} {dropped}");
            }
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&projected), Some(notice), "{code}");
        }
    }

    /// Runtime 0.12.198: the records new in it that the ledger window words, each with the values
    /// the catalog requires of it, as the Runtime writes them (75bcaa34
    /// `contracts/outcome-codes/adb-gate-link.json`, `runtime-host.json`, `display-adapter.json`):
    /// the projection keeps the words (why the gate left a server or does not know a step, what of
    /// the lent device a step's program asked beyond, what a closing volume is used for, why a
    /// refined factor did not hold and why its page was not recognised) and drops the processes,
    /// the programs, the ports, the steps, the bytes, the pages, the targets and every number.
    #[test]
    fn the_records_new_in_0_12_198_say_why_and_drop_the_rest() {
        let words = |text: &str| Some(text.to_owned());
        for (code, category, values, notice) in [
            (
                "adb_gate_program_refused",
                "warning",
                serde_json::json!({
                    "adb_gate_refusal": "external_step",
                    "adb_request": "device_service",
                    "adb_path": "tools/platform-tools/adb.exe",
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "adb_refusal": "device_not_lent",
                    "program": "runners/engine/engine.exe",
                }),
                RuntimeNotice::GateProgramRefused {
                    refusal: words("external_step"),
                    request: words("device_service"),
                    beyond_lent: words("device_not_lent"),
                },
            ),
            (
                "adb_gate_refusals_counted",
                "info",
                serde_json::json!({
                    "count": 3,
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "adb_gate_refusal": "external_step",
                    "adb_refusal": "device_not_named",
                }),
                RuntimeNotice::GateRefusalsCounted {
                    refusal: words("external_step"),
                    beyond_lent: words("device_not_named"),
                },
            ),
            (
                "adb_gate_closes_counted",
                "info",
                serde_json::json!({
                    "count": 9,
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "program": "apps/emulator/adb.exe",
                    "adb_port": 5_555,
                }),
                RuntimeNotice::GateClosesCounted,
            ),
            (
                "adb_gate_server_left",
                "warning",
                serde_json::json!({
                    "adb_gate_trouble": "elsewhere_close_refused",
                    "at_unix_ms": 1_766_000_000_000_u64,
                    "pid": 4_400,
                    "program": "apps/emulator/adb.exe",
                    "adb_port": 5_555,
                    "os_error": 5,
                }),
                RuntimeNotice::GateServerLeft { trouble: words("elsewhere_close_refused") },
            ),
            (
                "adb_gate_step_untold",
                "warning",
                serde_json::json!({
                    "adb_gate_trouble": "job_unseen",
                    "pack_operation_id": "step.engine",
                    "external_runner": "engine",
                    "os_error": 2,
                }),
                RuntimeNotice::GateStepUntold { trouble: words("job_unseen") },
            ),
            (
                "capacity_gate_closed",
                "error",
                serde_json::json!({
                    "limit_bytes": 1_073_741_824_u64,
                    "capacity_purposes": ["state", "artifact"],
                    "free_bytes": 1_000_u64,
                    "count": 1,
                }),
                RuntimeNotice::CapacityGateClosed {
                    purposes: vec!["state".to_owned(), "artifact".to_owned()],
                },
            ),
            (
                "capacity_gate_opened",
                "info",
                serde_json::json!({
                    "elapsed_ms": 60_000,
                    "limit_bytes": 1_073_741_824_u64,
                }),
                RuntimeNotice::CapacityGateOpened,
            ),
            (
                "device_watch_recovered",
                "info",
                serde_json::json!({"device_watch_problem": "first_list_overdue"}),
                RuntimeNotice::DeviceWatchRecovered,
            ),
            (
                "device_watch_lines_skipped",
                "warning",
                serde_json::json!({"count": 2}),
                RuntimeNotice::DeviceWatchLinesSkipped,
            ),
            (
                "display_calibration_refined",
                "info",
                serde_json::json!({
                    "page_id": "home",
                    "factor_milli": 1_500,
                    "misplaced_px": 9,
                    "refined_factor_milli": 1_512,
                    "refined_misplaced_px": 1,
                }),
                RuntimeNotice::CalibrationRefined,
            ),
            (
                "display_calibration_refinement_refused",
                "info",
                serde_json::json!({
                    "display_problem": "calibration_unverified",
                    "page_id": "home",
                    "factor_milli": 1_500,
                    "misplaced_px": 9,
                    "refined_factor_milli": 1_512,
                    "unmet_target_id": "home.banner",
                    "unmet_target_problem": "template_below_threshold",
                    "unmet_target_score_milli": 712,
                }),
                RuntimeNotice::CalibrationRefinementRefused {
                    problem: words("calibration_unverified"),
                    unmet: words("template_below_threshold"),
                },
            ),
        ] {
            let written: Outcome = serde_json::from_value(serde_json::json!({
                "code": code,
                "category": category,
                "values": values,
            }))
            .expect("a record outcome's form");
            let projected = written.codes_only();
            for dropped in [
                "program",
                "pid",
                "adb_port",
                "os_error",
                "count",
                "at_unix_ms",
                "pack_operation_id",
                "external_runner",
                "limit_bytes",
                "free_bytes",
                "elapsed_ms",
                "page_id",
                "factor_milli",
                "refined_factor_milli",
                "misplaced_px",
                "unmet_target_id",
                "unmet_target_score_milli",
            ] {
                assert!(projected.value(dropped).is_none(), "{code} {dropped}");
            }
            assert_eq!(notice.code(), code);
            assert_eq!(notice_of(&projected), Some(notice), "{code}");
        }
        // A closing that names no volume (a sample the ledger refused) says no use.
        let bare: Outcome = serde_json::from_value(serde_json::json!({
            "code": "capacity_gate_closed",
            "category": "error",
            "values": {"limit_bytes": 1_073_741_824_u64},
        }))
        .expect("a record outcome's form");
        assert_eq!(
            notice_of(&bare.codes_only()),
            Some(RuntimeNotice::CapacityGateClosed { purposes: Vec::new() })
        );
    }

    /// Runtime 0.12.198 (`runtime-client` 45): the paused tasks of the answer to a list asked with
    /// them are read in its order, each with whether the catalog in use still has it, why and since
    /// when it is held; a row of another instance is left out; an answer not asked for them has
    /// none, and the evaluation's own rows stand beside them, before any evaluation too.
    #[test]
    fn the_paused_tasks_of_an_answer_are_read_in_its_order() {
        let answer: super::RuntimeScheduleExplanation = serde_json::from_value(serde_json::json!({
            "instances": [],
            "paused_tasks": {
                "tasks": [
                    {
                        "instance_alias": "inst-a",
                        "task_id": "daily.a",
                        "in_catalog": true,
                        "decision_id": "decision-1",
                        "pause_cause": "repeated_failure",
                        "failure_code": "instance_unavailable_probe_failed",
                        "since_unix_ms": 1_766_000_000_000_u64,
                    },
                    {
                        "instance_alias": "inst-a",
                        "task_id": "event.old",
                        "in_catalog": false,
                        "decision_id": "decision-2",
                    },
                    {
                        "instance_alias": "inst-b",
                        "task_id": "daily.a",
                        "in_catalog": true,
                        "decision_id": "decision-3",
                    },
                ],
                "tasks_total": 3,
            },
        }))
        .expect("an answer's form");
        let read = super::tasks_read("epoch-a".to_owned(), "inst-a", &answer);
        assert_eq!((read.evaluated_at, read.entry), (None, None));
        let paused = read.paused.expect("asked with the paused tasks");
        assert_eq!(
            paused.rows,
            [
                super::PausedTask {
                    task_id: "daily.a".to_owned(),
                    in_catalog: true,
                    cause: Some("repeated_failure".to_owned()),
                    failure: Some("instance_unavailable_probe_failed".to_owned()),
                    since_unix_ms: Some(1_766_000_000_000),
                },
                super::PausedTask {
                    task_id: "event.old".to_owned(),
                    in_catalog: false,
                    cause: None,
                    failure: None,
                    since_unix_ms: None,
                },
            ]
        );
        // The other instance's row is not this list's; the total is the Runtime's.
        assert_eq!(paused.total, 3);
        let unasked: super::RuntimeScheduleExplanation =
            serde_json::from_value(serde_json::json!({"instances": []})).expect("an answer's form");
        assert_eq!(super::tasks_read("epoch-a".to_owned(), "inst-a", &unasked).paused, None);
    }

    /// Runtime 0.12.198 (`actingd-config` 77, 75bcaa34 `contracts/component-interfaces.md:178`):
    /// the resource book's second switch, the section's and an instance's own, has the tier
    /// `hidden`, so the settings page shows neither and the console sets neither.
    #[test]
    fn the_resource_books_spending_switch_stays_hidden() {
        let spending = super::scheduling::RESOURCE_BOOK_SPENDING;
        assert_eq!(spending, "scheduling.resource_book.spending");
        let own = super::instance_key("instance_0123456789abcdef0123456789abcdef", spending);
        for key in [spending.to_owned(), own] {
            assert!(super::find_row(&key).is_some(), "{key} is in the key table");
            assert_eq!(super::ui_tier(&key), super::UiTier::Hidden, "{key}");
            assert_eq!(super::shown_tier(&key), None, "{key}");
        }
    }

    #[test]
    fn a_denied_pause_or_a_refused_record_set_nothing() {
        assert_eq!(
            failed_pause(Some(RuntimeReceiptState::Denied), Some("scheduling_already_paused")),
            FailedPause::Refused
        );
        assert_eq!(
            failed_pause(Some(RuntimeReceiptState::Failed), Some("scheduling_pause_persist_failed")),
            FailedPause::Refused
        );
    }

    #[test]
    fn a_failed_pause_lifted_nothing_and_no_receipt_says_nothing() {
        assert_eq!(
            failed_pause(Some(RuntimeReceiptState::Failed), Some("instance_resources_fenced")),
            FailedPause::Failed
        );
        assert_eq!(failed_pause(Some(RuntimeReceiptState::Failed), None), FailedPause::Failed);
        assert_eq!(failed_pause(None, None), FailedPause::Unanswered);
    }

    #[test]
    fn an_account_pause_shows_as_soon_as_a_global_one() {
        assert_eq!(ACCOUNT_PAUSE_SETTLES, GLOBAL_PAUSE_SETTLES);
    }

    #[test]
    fn a_pause_that_holds_holds_at_once() {
        for shown in [false, true] {
            for reads in [1, PAUSE_WATCH_READS, PAUSE_WATCH_READS * 10] {
                for watched in [Duration::ZERO, SETTLES, PAUSE_WATCH_LIMIT * 2] {
                    let verdict = pause_verdict(PauseSeen::Holds, shown, reads, watched, SETTLES);
                    assert_eq!(verdict, PauseVerdict::Held, "{shown} {reads} {watched:?}");
                }
            }
        }
    }

    #[test]
    fn a_pause_still_staging_gets_no_verdict_past_the_settling() {
        for shown in [false, true] {
            for reads in [1, PAUSE_WATCH_READS, PAUSE_WATCH_READS * 10] {
                for watched in [Duration::ZERO, SETTLES, SETTLES * 2, PAUSE_WATCH_LIMIT - SECOND] {
                    let verdict =
                        pause_verdict(PauseSeen::Staging, shown, reads, watched, SETTLES);
                    assert_eq!(verdict, PauseVerdict::Watching, "{shown} {reads} {watched:?}");
                }
            }
        }
    }

    #[test]
    fn a_pause_shown_and_gone_held_and_was_lifted_later() {
        for reads in [1, PAUSE_WATCH_READS, PAUSE_WATCH_READS * 10] {
            for watched in [SECOND, SETTLES, PAUSE_WATCH_LIMIT, PAUSE_WATCH_LIMIT * 2] {
                let verdict = pause_verdict(PauseSeen::Absent, true, reads, watched, SETTLES);
                assert_eq!(verdict, PauseVerdict::LiftedLater, "{reads} {watched:?}");
            }
        }
    }

    #[test]
    fn no_pause_never_shown_does_not_hold_after_the_reads_and_the_time_or_at_the_end() {
        // Never shown: only with both the reads and the settling time behind.
        let reads = PAUSE_WATCH_READS;
        let verdict = pause_verdict(PauseSeen::Absent, false, reads, SETTLES - SECOND, SETTLES);
        assert_eq!(verdict, PauseVerdict::Watching);
        let verdict = pause_verdict(PauseSeen::Absent, false, reads, SETTLES, SETTLES);
        assert_eq!(verdict, PauseVerdict::NotHeld);
        // At the end of the watch, however few reads landed: the watch ends on a verdict.
        let verdict = pause_verdict(PauseSeen::Absent, false, 1, PAUSE_WATCH_LIMIT, SETTLES);
        assert_eq!(verdict, PauseVerdict::NotHeld);
    }

    #[test]
    fn a_pause_staging_until_the_limit_is_still_staging_and_not_confirmed() {
        for shown in [false, true] {
            for watched in [PAUSE_WATCH_LIMIT, PAUSE_WATCH_LIMIT * 2] {
                let verdict = pause_verdict(PauseSeen::Staging, shown, 200, watched, SETTLES);
                assert_eq!(verdict, PauseVerdict::StillStaging, "{shown} {watched:?}");
            }
        }
        // A read at the limit that shows it held, or gone, a resume having lifted it, says that
        // instead.
        let verdict = pause_verdict(PauseSeen::Holds, true, 200, PAUSE_WATCH_LIMIT, SETTLES);
        assert_eq!(verdict, PauseVerdict::Held);
        let verdict = pause_verdict(PauseSeen::Absent, true, 200, PAUSE_WATCH_LIMIT, SETTLES);
        assert_eq!(verdict, PauseVerdict::LiftedLater);
    }

    #[test]
    fn another_partys_pause_is_never_this_presss() {
        for shown in [false, true] {
            for reads in [1, PAUSE_WATCH_READS, PAUSE_WATCH_READS * 10] {
                for watched in [Duration::ZERO, SETTLES, PAUSE_WATCH_LIMIT * 2] {
                    let verdict = pause_verdict(PauseSeen::Other, shown, reads, watched, SETTLES);
                    assert_eq!(verdict, PauseVerdict::Overtaken, "{shown} {reads} {watched:?}");
                }
            }
        }
    }

    #[test]
    fn the_end_for_no_pause_counts_from_the_answer() {
        // A pause, global or an account's, shows within 10 s, and its answer said nothing 36 s
        // after the press, the client's whole wait: the reads after that answer are watched all
        // the same.
        let settles = Duration::from_secs(10);
        for (reads, watched) in [(1, 39), (2, 42)] {
            let watched = Duration::from_secs(watched);
            let verdict = pause_verdict(PauseSeen::Absent, false, reads, watched, settles);
            assert_eq!(verdict, PauseVerdict::Watching, "{reads}");
        }
        let watched = Duration::from_secs(45);
        let verdict = pause_verdict(PauseSeen::Absent, false, PAUSE_WATCH_READS, watched, settles);
        assert_eq!(verdict, PauseVerdict::NotHeld);
        // Nor earlier than the settling time after the press, however many reads have landed.
        let verdict =
            pause_verdict(PauseSeen::Absent, false, PAUSE_WATCH_READS * 10, SECOND * 9, settles);
        assert_eq!(verdict, PauseVerdict::Watching);
    }

    #[test]
    fn a_recording_hold_gives_its_milliseconds() {
        assert_eq!(lab_record_started("lab-record-1763270000000"), Some(1_763_270_000_000));
        assert_eq!(lab_record_started("lab-record-0"), Some(0));
        assert_eq!(
            lab_record_started("lab-record-9223372036854775807"),
            Some(9_223_372_036_854_775_807)
        );
    }

    #[test]
    fn any_other_reason_gives_none() {
        for reason in [
            "lab-record-",
            "lab-record-12a",
            "lab-record-+1",
            "lab-record--1",
            "lab-record-1-2",
            "lab-record-9223372036854775808",
            "lab-record-18446744073709551615",
            "lab-record-99999999999999999999",
            "lab-down-1763270000000",
            "xlab-record-1",
            "console_pause_account",
        ] {
            assert_eq!(lab_record_started(reason), None, "{reason}");
        }
    }

    /// A reason of the maintenance deferral as the Runtime 0.12.153 writes it, with the values it
    /// names (runtime-host `maintenance.rs` at faffa4e4), and others the console does not read.
    fn maintenance_reason(values: serde_json::Value) -> Outcome {
        serde_json::from_value(serde_json::json!({
            "code": "maintenance_pending",
            "category": "info",
            "values": values,
        }))
        .expect("a reason's form")
    }

    #[test]
    fn a_maintenance_deferral_says_its_count_and_its_end() {
        let why = maintenance_reason(serde_json::json!({
            "instance_id": "inst-a",
            "fact_key": "health.application.maintenance",
            "count": 2,
            "observed_at_unix_ms": 1_796_880_000_000_u64,
            "next_eligible_unix_ms": 1_796_881_800_000_u64,
        }));
        assert_eq!(
            super::maintenance_wait(&why),
            Some(super::MaintenanceWait { count: Some(2), until: Some(1_796_881_800_000) })
        );
    }

    #[test]
    fn a_maintenance_deferral_without_its_values_is_one_still() {
        let why = maintenance_reason(serde_json::json!({}));
        assert_eq!(super::maintenance_wait(&why), Some(super::MaintenanceWait::default()));
        // A value of another form is not read as a number.
        let why = maintenance_reason(serde_json::json!({"count": "2", "next_eligible_unix_ms": -1}));
        assert_eq!(super::maintenance_wait(&why), Some(super::MaintenanceWait::default()));
    }

    #[test]
    fn another_reason_is_no_maintenance_deferral_whatever_it_names() {
        let why: Outcome = serde_json::from_value(serde_json::json!({
            "code": "instance_task_failure_waiting",
            "category": "info",
            "values": {"count": 3, "next_eligible_unix_ms": 1_796_881_800_000_u64},
        }))
        .expect("a reason's form");
        assert_eq!(super::maintenance_wait(&why), None);
    }

    /// A candidate row whose reasons are `reasons`, its `why` the last of them, as the Runtime
    /// gives it.
    fn row(task: &str, reasons: &[&str]) -> super::TaskRow {
        super::TaskRow {
            task_id: task.to_owned(),
            due: true,
            why: reasons.last().copied().unwrap_or_default().to_owned(),
            gap: None,
            hold: None,
            wake: None,
            reasons: reasons.iter().map(|code| (*code).to_owned()).collect(),
        }
    }

    #[test]
    fn goal_records_reasons_are_said_once_each_and_the_rest_counted() {
        use super::{RecordNote, RecordNotes};
        for (code, note) in [
            ("goal_records_need", RecordNote::Need),
            ("goal_records_not_applied", RecordNote::NotApplied),
            ("goal_records_not_held", RecordNote::NotHeld),
            ("goal_records_progress_unknown", RecordNote::ProgressUnknown),
            ("goal_records_row_missing", RecordNote::RowMissing),
            ("goal_records_reading_missing", RecordNote::ReadingMissing),
            ("goal_records_position_unknown", RecordNote::PositionUnknown),
            ("goal_records_holding_unknown", RecordNote::HoldingUnknown),
            ("goal_records_item_unweighed", RecordNote::ItemUnweighed),
            ("goal_records_condition", RecordNote::Condition),
            ("goal_records_not_stacked", RecordNote::NotStacked),
        ] {
            assert_eq!(RecordNote::of(code), Some(note), "{code}");
        }
        assert_eq!(RecordNote::of("goal_records"), None);
        assert_eq!(RecordNote::of("goal_value_rule_missing"), None);

        // Two rows of one package: the needs on both, a note on one, each said once in the order
        // given; the rows' whys not counted, the other codes once each.
        let first = row(
            "neutral.first",
            &[
                "task_eligible",
                "resource_target_applied",
                "goal_records_need",
                "goal_records_progress_unknown",
                "score_promoted",
                "instance_already_selected",
            ],
        );
        let second = row(
            "neutral.second",
            &["task_eligible", "goal_records_need", "score_deferred"],
        );
        assert_eq!(
            RecordNotes::of(&[&first, &second]),
            RecordNotes {
                notes: vec![RecordNote::Need, RecordNote::ProgressUnknown],
                weighing: Vec::new(),
                others: 3,
            }
        );
        // Rows the records did nothing to: no note, and no other code beside the why.
        let plain = row("neutral.plain", &["trigger_false"]);
        assert_eq!(RecordNotes::of(&[&plain]), RecordNotes::default());
        assert_eq!(RecordNotes::of(&[]), RecordNotes::default());
    }

    #[test]
    fn a_line_that_pressed_a_candidate_and_a_reading_owed_are_said_beside_the_records() {
        use super::{RecordNote, RecordNotes, WeighNote};
        assert_eq!(WeighNote::of("spend_line_pressed"), Some(WeighNote::LinePressed));
        assert_eq!(WeighNote::of("list_reading_owed"), Some(WeighNote::ReadingOwed));
        assert_eq!(WeighNote::of("goal_records_need"), None);
        // A spender pressed by the line still ends with the code that decided (the net benefit not
        // positive); a reader owed its reading ends with its cooldown. Each note once; neither is
        // counted with the other codes.
        let spender = row(
            "neutral.spend",
            &[
                "task_eligible",
                "spend_line_pressed",
                "goal_records_need",
                "spend_line_pressed",
                "policy_benefit_nonpositive",
            ],
        );
        let reader = row("neutral.read", &["list_reading_owed", "task_cooldown_active"]);
        assert_eq!(
            RecordNotes::of(&[&spender, &reader]),
            RecordNotes {
                notes: vec![RecordNote::Need],
                weighing: vec![WeighNote::LinePressed, WeighNote::ReadingOwed],
                others: 1,
            }
        );
    }

    /// A change refused by the section's check is told apart by the key it names: the rest's gap,
    /// an instance's own or the section's, under `auto` longer than the gap the game is closed
    /// from; any other key of the section is another conflict.
    #[test]
    fn a_rest_later_than_the_close_is_told_apart_by_its_key() {
        let why = |problem: &str, key: &str| {
            let refused: Outcome = serde_json::from_value(serde_json::json!({
                "code": "config_value_invalid",
                "category": "error",
                "values": {"config_key": key, "config_value_problem": problem},
            }))
            .expect("a refusal's form");
            why_of("config_value_invalid", Some(&refused))
        };
        for (problem, key, read) in [
            ("section_check", "instance.i1.idle.return_home_min_gap_ms", ValueProblem::RestPastClose),
            ("section_check", "idle.return_home_min_gap_ms", ValueProblem::RestPastClose),
            ("section_check", "instance.i1.idle.action", ValueProblem::SectionCheck),
            ("out_of_range", "instance.i1.idle.return_home_min_gap_ms", ValueProblem::OutOfRange),
        ] {
            let expected = RefusalWhy::Value { problem: read, range: None };
            assert_eq!(why(problem, key), expected, "{problem} on {key}");
        }
    }

    /// A `config.parameters` row `{key, value, source, settable}`.
    pub(super) fn parameter(key: &str, value: FactScalar) -> BTreeMap<String, FactScalar> {
        let source = ConfigParameterSource::Default.as_str().to_owned();
        BTreeMap::from([
            ("key".to_owned(), FactScalar::String(key.to_owned())),
            ("value".to_owned(), value),
            ("source".to_owned(), FactScalar::String(source)),
            ("settable".to_owned(), FactScalar::Boolean(true)),
        ])
    }

    /// The snapshot's record of `config.parameters.<section>`.
    pub(super) fn parameters(
        section: &str,
        rows: Vec<BTreeMap<String, FactScalar>>,
    ) -> RuntimeFactRecord {
        RuntimeFactRecord {
            scope: RuntimeFactScope::Runtime,
            key: config_parameters_fact_key(section),
            value: FactValue::RecordList(rows),
            observed_at_unix_ms: 1,
            source: OriginModule::RuntimeFacts,
            ttl_ms: None,
        }
    }

    /// What the settings' read makes of `records`, of a Runtime that declares `actingd-config` 58.
    pub(super) fn read_of(records: Vec<RuntimeFactRecord>) -> super::ConfigRead {
        super::ConfigRead {
            epoch: "epoch".to_owned(),
            version: None,
            preset: Err(super::PresetProblem::TableMissing),
            servers: Ok(BTreeMap::new()),
            settings: super::settings_read(&records),
            backends: BTreeMap::new(),
            idle_action: None,
            device_groups: BTreeMap::new(),
            device_kinds: super::backends::drives(&records),
            idle_rows: super::rest_gap::idle_rows(&records),
            rest_members: super::rest_member::read(&records, None),
            config_revision: Ok(58),
            adb_gate: super::adb_gate::read(&records),
        }
    }

    /// Runtime 0.12.197: the adb gate's three keys are of the tier `developer`, each a named row of
    /// it, the list read whole by the Runtime's parser beside its row; every other tier keeps its
    /// rows as before, and a hidden key stays hidden.
    #[test]
    fn the_adb_gates_keys_are_developer_rows() {
        use super::{shown_tier, SettingName, SettingTier, ShownValue};
        for key in [
            "adb_gate.server_port", "adb_gate.mode", "adb_gate.allow", super::GATE_CHECK_REGISTRATION,
        ] {
            assert_eq!(shown_tier(key), Some(SettingTier::Developer), "{key}");
        }
        assert_eq!(shown_tier("mumu_root"), Some(SettingTier::Advanced));
        assert_eq!(shown_tier("scheduling.blackout.host"), Some(SettingTier::Daily));
        assert_eq!(shown_tier("scheduling.realtime.resume_rounds"), None);
        let records = vec![parameters(
            "adb_gate",
            vec![
                parameter("adb_gate.server_port", FactScalar::Integer(5037)),
                parameter("adb_gate.mode", FactScalar::String("enforce".to_owned())),
                parameter("adb_gate.allow", FactScalar::String("[]".to_owned())),
            ],
        )];
        let settings = super::settings_read(&records).expect("a section of the configuration");
        assert!(settings.unread().is_empty(), "{:?}", settings.unread());
        let rows = settings.rows(&[]);
        let developer: Vec<_> = rows
            .iter()
            .filter(|setting| setting.tier == SettingTier::Developer)
            .map(|setting| (setting.name.clone(), setting.value.clone()))
            .collect();
        assert_eq!(
            developer,
            [
                (SettingName::AdbServerPort, ShownValue::Number(5037)),
                (SettingName::AdbGateMode, ShownValue::Word("enforce".to_owned())),
                (SettingName::AdbGateAllow, ShownValue::Unset),
            ]
        );
        assert_eq!(
            settings.gate_allow(),
            Some(&super::adb_gate::AllowRead::Read(Vec::new()))
        );
        // No record of the gate: the adb server on adb's own port keeps none.
        assert_eq!(read_of(records).adb_gate, super::adb_gate::GateRead::NoRecord);
        for on in [false, true] {
            let records = vec![parameters("adb_gate", vec![parameter(
                super::GATE_CHECK_REGISTRATION, FactScalar::Boolean(on),
            )])];
            let settings = super::settings_read(&records).expect("registration setting");
            let rows = settings.rows(&[]);
            let check = rows.iter().find(|row| row.name == SettingName::AdbGateCheckRegistration)
                .expect("the reported registration check");
            assert_eq!(check.tier, SettingTier::Developer);
            assert_eq!(check.value, ShownValue::Flag(on));
            assert_eq!(read_of(records).adb_gate, super::adb_gate::GateRead::NoRecord);
        }
    }

    #[test]
    fn the_idle_action_in_effect_is_the_idle_sections_row_of_it() {
        let word = |text: &str| FactScalar::String(text.to_owned());
        let gap = || parameter(idle::MIN_GAP_MS, FactScalar::Integer(1_800_000));
        let records = vec![
            // An instance's own action is no row of the section's.
            parameters("instance", vec![parameter("instance.i1.idle.action", word("none"))]),
            parameters(idle::SECTION, vec![gap(), parameter(idle::ACTION, word("stop_emulator"))]),
        ];
        assert_eq!(idle_action_read(&records).as_deref(), Some("stop_emulator"));
        // No such section, no row of the key, or a value that is not text: not known.
        assert_eq!(idle_action_read(&records[..1]), None);
        assert_eq!(idle_action_read(&[parameters(idle::SECTION, vec![gap()])]), None);
        let number = parameters(idle::SECTION, vec![parameter(idle::ACTION, FactScalar::Integer(1))]);
        assert_eq!(idle_action_read(&[number]), None);
    }

    /// Workflow #526: an instance's idle action shows on the settings page, its word with it, and
    /// so does how long it has no task before it rests, as the time it is. The gap from which its
    /// game is closed and the section's own keys, which the tiers hide, do not.
    #[test]
    fn the_rest_is_shown_and_so_is_its_gap() {
        let gap = |key: &str| parameter(key, FactScalar::DurationMs(600_000));
        let records = vec![
            parameters(
                "instance",
                vec![
                    parameter(
                        "instance.i1.idle.action",
                        FactScalar::String("return_home".to_owned()),
                    ),
                    gap("instance.i1.idle.return_home_min_gap_ms"),
                    gap("instance.i1.idle.min_gap_ms"),
                ],
            ),
            parameters(idle::SECTION, vec![gap(idle::RETURN_HOME_MIN_GAP_MS)]),
        ];
        let settings = super::settings_read(&records).expect("a section of the configuration");
        assert!(settings.unread().is_empty());
        let rows = settings.rows(&["i1"]);
        let idle_row = rows.iter().find(|row| row.name == super::SettingName::IdleAction);
        assert_eq!(
            idle_row.map(|row| &row.value),
            Some(&super::ShownValue::Word(super::IDLE_RETURN_HOME.to_owned()))
        );
        let gaps: Vec<_> =
            rows.iter().filter(|row| row.name == super::SettingName::RestGap).collect();
        assert_eq!(gaps.len(), 1);
        assert_eq!(gaps[0].instance.as_deref(), Some("i1"));
        assert_eq!(gaps[0].value, super::ShownValue::Duration(600_000));
        assert!(!rows.iter().any(|row| matches!(row.name, super::SettingName::Unnamed(_))));
    }

    /// Workflow #526 standby: an instance's standby package is a named row of the settings page,
    /// the package as written; one that names none is unset, and settable as the key table says.
    #[test]
    fn the_standby_package_is_a_named_row_as_written() {
        let records = vec![parameters(
            "instance",
            vec![parameter(
                "instance.i1.idle.standby_package",
                FactScalar::String("neutral_standby".to_owned()),
            )],
        )];
        let settings = super::settings_read(&records).expect("a section of the configuration");
        assert!(settings.unread().is_empty());
        let rows = settings.rows(&["i1", "i2"]);
        let standby: Vec<_> =
            rows.iter().filter(|row| row.name == super::SettingName::StandbyPackage).collect();
        let said: Vec<_> =
            standby.iter().map(|row| (row.instance.as_deref(), &row.value, row.settable)).collect();
        assert_eq!(
            said,
            [
                (Some("i1"), &super::ShownValue::Word("neutral_standby".to_owned()), true),
                (Some("i2"), &super::ShownValue::Unset, true),
            ]
        );
        assert!(!rows.iter().any(|row| matches!(row.name, super::SettingName::Unnamed(_))));
    }

    /// Workflow #526 rest here (Runtime 0.12.193, a daily key): whether a shared device rests on an
    /// instance is a named row of the settings page, the flag as written; one that names none is
    /// unset, and settable as the key table says.
    #[test]
    fn the_member_a_device_rests_on_is_a_named_row() {
        let records = vec![parameters(
            "instance",
            vec![parameter("instance.i1.idle.rest_device_here", FactScalar::Boolean(true))],
        )];
        let settings = super::settings_read(&records).expect("a section of the configuration");
        assert!(settings.unread().is_empty());
        let rows = settings.rows(&["i1", "i2"]);
        let here: Vec<_> =
            rows.iter().filter(|row| row.name == super::SettingName::RestDeviceHere).collect();
        let said: Vec<_> =
            here.iter().map(|row| (row.instance.as_deref(), &row.value, row.settable)).collect();
        assert_eq!(
            said,
            [
                (Some("i1"), &super::ShownValue::Flag(true), true),
                (Some("i2"), &super::ShownValue::Unset, true),
            ]
        );
        assert!(here.iter().all(|row| row.tier == super::SettingTier::Daily));
        assert!(!rows.iter().any(|row| matches!(row.name, super::SettingName::Unnamed(_))));
    }

    /// Workflow #526: what an instance drives is its `device_kind` row's word: a phone of either
    /// system, an iOS one, which names no backend, too; an emulator, with the row or without; and
    /// not known by a word this console does not know, a value that is no word, or rows among
    /// which one names no key. A phone set to close its game, as it is by default, is inert.
    #[test]
    fn what_an_instance_drives_is_its_rows_word() {
        use super::backends::Drives;
        let word = |text: &str| FactScalar::String(text.to_owned());
        let records = vec![parameters(
            "instance",
            vec![
                parameter("instance.i1.device_kind", word("handset")),
                parameter("instance.i2.device_kind", word("handset")),
                parameter("instance.i2.device_system", word("ios")),
                parameter("instance.i3.device_kind", word("emulator")),
                parameter("instance.i5.device_kind", word("tablet")),
                parameter("instance.i6.device_kind", FactScalar::Integer(1)),
                parameter("instance.i1.idle.action", word("close_app")),
                parameter("instance.i3.idle.action", word("close_app")),
                parameter("instance.i5.idle.action", word("close_app")),
            ],
        )];
        let read = read_of(records.clone());
        for (instance, drives) in [
            ("i1", Some(Drives::Phone)),
            ("i2", Some(Drives::Phone)),
            ("i3", Some(Drives::Emulator)),
            ("i4", Some(Drives::Emulator)),
            ("i5", None),
            ("i6", None),
        ] {
            assert_eq!(read.drives(instance).ok(), drives, "{instance}");
        }
        for (instance, inert) in [("i1", true), ("i3", false), ("i5", false)] {
            assert_eq!(read.idle_inert(instance), inert, "{instance}");
        }
        let mut keyless = records;
        keyless.push(parameters("other", vec![BTreeMap::new()]));
        assert!(read_of(keyless).drives("i4").is_err());
    }

    /// #524 509d: the device group each instance's entry names is its row's value; another key of
    /// an instance, or a value that is not text, names none.
    #[test]
    fn each_instance_names_its_device_group_by_its_row() {
        let word = |text: &str| FactScalar::String(text.to_owned());
        let records = vec![parameters(
            "instance",
            vec![
                parameter("instance.i1.device_group", word("phone")),
                parameter("instance.i2.device_group", word("phone")),
                parameter("instance.i3.idle.action", word("none")),
                parameter("instance.i4.device_group", FactScalar::Integer(1)),
            ],
        )];
        let named = super::groups::read(&records);
        let phone = |instance: &str| (instance.to_owned(), "phone".to_owned());
        assert_eq!(named, BTreeMap::from([phone("i1"), phone("i2")]));
    }
}
