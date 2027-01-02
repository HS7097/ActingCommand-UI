// SPDX-License-Identifier: GPL-3.0-only
//! The read face, and the only place that touches a state root.
//!
//! The console never joins a path into the state root but one, `runtime-info.json`,
//! which a console that belongs to an installation folder reads as the client
//! does before it connects (`runtime_connection`); it never opens `ledger/`,
//! `artifacts/` or `runtime-state.sqlite`, and never spawns a CLI. Everything
//! else goes through the Runtime's own entries. Offline, `GlobalLedger` picks
//! the medium and opens a bounded snapshot at one pinned point,
//! `query_view_page` projects the formal page (at most 256 records or 768 KiB,
//! with a cursor to the rest), and `read_material_complete` resolves, guards
//! and verifies material.
//! Offline, `runtime_facts_at` replays the instances' task facts at the pinned
//! position. Online, the same pages, material whole (the client's own
//! `read_material_complete` assembles the verified ranges), the instances'
//! status and task facts, and instance discovery are asked of the running
//! Runtime through `actingcommand_runtime_client`, the one typed IPC path a
//! client has. This
//! crate is a client only: it never starts, kills or waits on the Runtime, and
//! never writes into the state root. The launcher's two
//! questions — is a Runtime running here, and will it accept a shutdown
//! request — are asked through that same typed client, and its start press is
//! recorded through it, at the end of this file; so is a person's conditional
//! resume of the one scheduling pause a status read reported (`resume_paused`).
//! Every connection a session keeps is rebuilt after the client latched it
//! (see `Rebuilding`); what a person does goes out on a fresh connection each
//! time. Every connection to a Runtime, a read's as a person's, is made in one
//! place (`runtime_connection`), where a console that belongs to an installation
//! folder first has the Runtime its state root names checked to be that folder's
//! (`guard_connections`), before anything is connected: one that is not, or cannot
//! be told to be, is not connected to at all. The workbench's own reads, which
//! follow the Runtime across restarts, are in `workbench`; where the console
//! belongs, as plain judgment, is in `place`.
//!
//! One part of this crate does spawn programs, and reads files of an installation folder
//! besides `runtime-info.json`: the panel that adds an instance (`add_instance`, Workflow #492
//! slice C1). It reads the folder's own Lab through its read-only rows `help`, `emulators` and
//! `op status`, the folder's configuration and standard packs, and what this machine runs;
//! it never touches a state root. Four functions of it change the installation, through the
//! folder's own Lab alone: `add_instance::run_add` (slice D1) runs its `instance add`, with
//! `--hot-only` while the Runtime runs, `run_remove` (slice E4) its `instance remove --hot-only`,
//! `run_release` and `run_finish` (slice E2) its `pause`, `release-hold` and `op resume`. The
//! ledger window's problem report runs the folder's Lab too (`report_export`, Workflow #467
//! UI-RPT-1): its `report export`, which writes one archive into a folder a person picked and
//! changes nothing of the installation; and it starts Explorer to show that archive. So does the
//! Settings page's list of this machine's external runners (`external_runners`): the Lab's
//! read-only `external-runner` and `external-runner check`, which write nothing; and its changes of
//! one runner (`runner_change`): the Lab's `external-runner add`, `update` and `remove`, which
//! change the installation's configuration, each looked at first with `--plan`.

use std::cell::{Cell, Ref, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use acui_rows::outcome::{
    CONSOLE_CLIENT_ACTION_TERMINAL_MISSING, CONSOLE_INSTANCE_BINDING_MISSING,
    CONSOLE_ONLINE_PAGE_UNBOUNDED, CONSOLE_RUNTIME_GONE, CONSOLE_RUNTIME_NOT_THIS_ROOT,
    CONSOLE_RUNTIME_OWNER_CHANGED, CONSOLE_STATUS_SOURCE_MISSING,
};
use acui_rows::{
    code, page_source_complete, ArtifactEvictionObservation, ClientActionKind, ClientActionRecord,
    EventActor, EventQuery, EventSource, EventType, LedgerCount, LedgerEventPosition, OpenReport,
    PortBindings, PortEntry, ProjectedArtifactReference, ProjectionProfile,
    RuntimeEventQueryCursor, RuntimeEventQueryPage, RuntimeEventQueryPageRequest,
    RuntimeMaterialReadLimit, RuntimeMaterialReadState, WriterFacts,
    MAX_RUNTIME_EVENT_QUERY_EVENTS,
};
use actingcommand_contract::outcome::{Code, Location, Outcome};
use actingcommand_contract::{
    FactValue, InstanceId, InstancePauseStage, InstancePauseState, OwnerEpoch, RuntimeFactRecord,
    RuntimeFactScope, RuntimeFactSnapshot, RuntimeInfo, RuntimeResult, SchedulingPauseExpectation,
    SchedulingPauseMode, SchedulingPauseScope, SchedulingPauseState, RUNTIME_INFO_FILE,
};
use actingcommand_ledger::{
    GlobalLedger, GlobalLedgerError, GlobalLedgerEvidenceConfig, GlobalLedgerMetadata,
    GlobalLedgerWriterMetadataObservation, LedgerArtifactSelection,
};
use actingcommand_ledger_forensics::{ForensicMaterialCompleteResult, ForensicRuntimeFactsResult};
use actingcommand_runtime_client::{
    RuntimeChannel, RuntimeClient, RuntimeClientConfig, RuntimeClientError,
    RuntimeMaterialCompleteResult, RuntimeMaterialSelection,
};
use anyhow::{anyhow, bail, Result};
use crate::workbench::Obstacle;

pub mod add_instance;
/// Workflow #492 E3: what the add panel offers after an add, and when it can be pressed.
pub mod add_recover;
mod connected_build;
/// External runners E2: the Settings page's list of the configuration's external runners and the
/// state of their files, through the root's Lab's read-only rows.
pub mod external_runners;
/// External runners E3: the Settings page's add, update and removal of one external runner,
/// through the root's Lab, each planned before it is made.
pub mod runner_change;
/// External runners L2 (Runtime 0.12.196 on): the add panel's optional step after an application is
/// added, one external runner attached to it from the program's own folder alone, looked at by the
/// root's Lab's `external-runner inspect` before it is planned and added.
pub mod runner_inspect;
/// #524 509z: where the emulator host program runs and where its next start belongs.
pub mod host_desk;
/// #524 510c: whether an installer operation is under way at a root (`install\current.json`, `install\writer.lock`).
pub mod install_guard;
/// One start of an installed Runtime, through its own Lab.
pub mod installed_start;
/// The console's live view (Runtime 0.12.182 on, `runtime-client` 34): a device's frames through
/// a shared memory surface, never the disk.
pub mod live_view;
/// Workflow #518: configured handsets and the root's on-demand USB listing.
pub mod phone_devices;
pub mod place;
/// Runtime 0.12.198 (`runtime-client` 45): whether the reads of that revision are asked of the
/// Runtime of an owner epoch, judged once per epoch by its manifest.
pub mod reads_45;
/// Workflow #467 UI-RPT-1: the ledger window's problem report, through the root's Lab's `report export`.
pub mod report_export;
/// Workflow #526 standby (Runtime 0.12.193): the package an idle application rests by, which it may
/// name, and the change of it, through the root's Lab's `standby` rows.
pub mod standby;
pub mod workbench;

/// The console's cap on one material, on either face: 8 MiB, the bound it kept
/// while it still assembled 64 KiB online ranges itself (128 of them). Both
/// faces' whole-object reads take it as their byte limit.
pub const MAX_FRAME_BYTES: u64 = 8 * 1024 * 1024;

// Bound on one whole-object read, offline or online. The contract's 4 s
// `RUNTIME_MATERIAL_READ_BUDGET_MS` bounds a single range read, not a whole
// object; a verified read of at most `MAX_FRAME_BYTES` is expected to finish
// well inside it. Online the deadline is cooperative: the client checks it
// between ranges, not inside one exchange.
// `frame_read_seconds` of the settings file (`acui_model::tuning`), 30 s unless it says otherwise.

// Bound on the offline face's one fact replay per session.
// `ledger_facts_read_seconds` of the settings file, 30 s unless it says otherwise.

// The offline face's own opening of the ledger. On an SQLite root the opening
// is a bounded snapshot (Runtime 0.12.32, Workflow #422 LN-OFF-1): the writer
// open's checks, `1..=head` contiguous, the newest records authenticated and
// the eviction proof set read, no other history; each later read is one page
// of at most `MAX_RUNTIME_EVENT_QUERY_EVENTS` records or 768 KiB with a cursor
// to the rest (the owner, decision 115). So the opening takes a deadline only, no
// byte or event limit, which would refuse a ledger for how much it holds.
// 60 s, not the ledger's 600 s default: the session opens before the window
// shows. Past it, `ledger_read_budget_exceeded` (detail `phase=open|proofs`)
// and the session stays unopened, loudly. A Segment root (test builds only)
// is read whole within it.
// `ledger_offline_open_seconds` of the settings file, 60 s unless it says otherwise.

// Bound on each later read of the offline snapshot: one page, or the port
// map's binding read. On an SQLite root the ledger gives each read its own
// 10 s from its start (`ledger_observer.writer_reply_timeout_ms`'s factory
// value) and a caller can only tighten it, so for one page this changes
// nothing; it caps the binding read, which pages under one call, at 30 s in
// all. The deadline a snapshot holds is sticky, so each read sets its own
// first (`set_read_deadline`). 30 s, as the facts replay and a material read,
// each of which opens the ledger anew within that same bound.
// `ledger_offline_read_seconds` of the settings file, 30 s unless it says otherwise.

// The io timeout of the session's ledger page connection (see `LedgerPages`):
// how long one page exchange waits for its receipt, and the bound of that
// connection's connect and owner check. The client's default, kept by the
// main connection, is 5 s; a page the Runtime answers from a busy host (CPU at
// 100 %) can take longer, and one timeout latches the connection it happened
// on. The client refuses anything above 60 s at connect
// (`runtime_client_config_invalid`). A page query runs synchronously on the
// UI event loop, so the longer this is, the longer one slow page can hang the
// window: hence 20 s, not the 60 s cap. One page query can wait several
// times this. A rebuild of the page connection waits for its TCP connect, for
// its owner check's receipt (`Health`) and for its channel binding's receipt
// (`BindChannel`), each bounded by this; a query whose last one latched the
// connection rebuilds it first, then asks, and on a timeout waits
// `ledger_page_retry_ms`, rebuilds again and asks once more: at worst
// eight times this plus the backoff, 161 s, and on loopback, where the connect
// is answered at once, about six times, 121 s.
// `ledger_page_io_seconds` of the settings file, 20 s unless it says otherwise.

// The wait before the one retry of a page exchange that timed out.
// `ledger_page_retry_ms` of the settings file, a second unless it says otherwise.

/// The widest window of positions an online page reads, `from_sequence` to
/// `to_sequence` inclusive: 16 pages of `MAX_RUNTIME_EVENT_QUERY_EVENTS`, the
/// ledger window's widest timeline window (acui-model's `MAX_WIDTH`). The
/// Runtime does not bound the gap between the two; the console does, so a
/// page's work stays a window's whatever the ledger's length (#429, B plan).
pub const MAX_ONLINE_WINDOW: u64 = 16 * MAX_RUNTIME_EVENT_QUERY_EVENTS as u64;

/// How far either side of the event that names it a frame's lookup reads, in
/// positions: a capture's diagnostic records are appended when its run ends,
/// so they may lie well after the event (#411 A24). A lookup is keyed by its
/// frame id, a per-run link whose own index drives the Runtime's statement,
/// so its cost follows that frame's rows, not this reach (#429 Q7).
pub const FRAME_LOOKUP_REACH: u64 = 65_536;

/// The Runtime's codes of a page it did not answer (#411 A51 R3, #422
/// IDLE-OV): its read budget ran out where the page could not go on
/// (`ledger_read_budget_exceeded`; a Lab view page, or a page reaching a row
/// that names a request, a correlation or a run, before the reader pool has
/// built its Lab relations reads the whole history's Lab anchors, and is
/// refused so), or its writer did not answer in time
/// (`writer_response_timeout`). QueryEvents relays either as
/// `runtime_unavailable`, state `failed`, and latches nothing; the receipt's
/// outcome names the ledger's code. Such a page is said with its code and
/// never asked again here: a person reads again.
pub const UNANSWERED_PAGE_CODES: [&str; 2] = [LEDGER_READ_BUDGET_EXCEEDED, WRITER_RESPONSE_TIMEOUT];
/// The two codes of `UNANSWERED_PAGE_CODES`, each said in its own words.
pub const LEDGER_READ_BUDGET_EXCEEDED: &str = "ledger_read_budget_exceeded";
pub const WRITER_RESPONSE_TIMEOUT: &str = "writer_response_timeout";

/// The spelling of a client error's `code()` or `operation()`, whichever type
/// the pinned client returns them as: `&'static str`, or the contract's
/// registered `Code` and `Location`, whose `as_str` is that same spelling.
/// Every comparison of a client error's code, and every `&'static str` field
/// filled from one, reads it through here.
trait Spelling {
    fn spelling(self) -> &'static str;
}

impl Spelling for &'static str {
    fn spelling(self) -> &'static str {
        self
    }
}

impl Spelling for Code {
    fn spelling(self) -> &'static str {
        self.as_str()
    }
}

impl Spelling for Location {
    fn spelling(self) -> &'static str {
        self.as_str()
    }
}

/// One bounded snapshot of one state root, pinned at its opening.
pub struct EvidenceSource {
    root: PathBuf,
    /// In a cell because each read resets its deadline (see `snapshot_for_read`)
    /// while the session reads through `&self`, on the event loop only.
    snapshot: RefCell<GlobalLedgerMetadata>,
}

/// The ledger's refusal to open a state root: its own code, operation and
/// detail, verbatim, and for an io error its kind as the ledger spells it
/// (`not_found`, `permission_denied`, …). The kind, not the localized
/// `detail`, tells a state root with no ledger yet from one whose ledger
/// cannot be read; `detail` is never parsed here.
#[derive(Debug, Clone)]
pub struct LedgerOpenFailure {
    pub code: &'static str,
    pub operation: &'static str,
    pub detail: Option<String>,
    pub io_kind: Option<String>,
}

impl From<GlobalLedgerError> for LedgerOpenFailure {
    fn from(error: GlobalLedgerError) -> Self {
        Self {
            code: error.code(),
            operation: error.operation(),
            detail: error.detail().map(str::to_string),
            io_kind: error.io_kind().map(|kind| code(&kind)),
        }
    }
}

impl EvidenceSource {
    pub fn open(state_root: impl Into<PathBuf>) -> Result<Self, LedgerOpenFailure> {
        let root = state_root.into();
        let config = GlobalLedgerEvidenceConfig::new(&root)
            .with_deadline(Instant::now() + acui_model::tuning::get().ledger_offline_open());
        let snapshot = GlobalLedger::open_metadata(config)?;
        Ok(Self { root, snapshot: RefCell::new(snapshot) })
    }

    pub fn state_root(&self) -> &Path {
        &self.root
    }

    /// The committed position this whole session reads at.
    pub fn snapshot_position(&self) -> u64 {
        self.snapshot.borrow().latest_sequence()
    }

    /// The snapshot for one read, its deadline first set to
    /// `ledger_offline_read_seconds` from now, so no read runs under the deadline an
    /// earlier one set.
    fn snapshot_for_read(&self) -> Ref<'_, GlobalLedgerMetadata> {
        self.snapshot
            .borrow_mut()
            .set_read_deadline(Instant::now() + acui_model::tuning::get().ledger_offline_read());
        self.snapshot.borrow()
    }

    /// One formal page: events, their view membership, read scope, cursor,
    /// run recovery groups (unless `recovery` skips them) and artifact
    /// eviction facts. Each effect intent with its sampling evidence: the
    /// pinned reader projects it, whatever Runtime wrote the ledger.
    pub fn query(
        &self,
        query: &EventQuery,
        limit: u16,
        cursor: Option<RuntimeEventQueryCursor>,
        recovery: RunRecovery,
    ) -> Result<RuntimeEventQueryPage> {
        // The pinned reader projects both, whatever Runtime wrote the ledger.
        let request =
            page_request(limit, cursor, self.snapshot_position(), recovery, true, true)?;
        actingcommand_ledger_forensics::query_view_page(
            &self.snapshot_for_read(),
            query,
            ProjectionProfile::Ui,
            &request,
        )
        .map_err(|error| anyhow!("账本查询失败：{}", error))
    }

    /// Instance identity by ADB port at this session's snapshot, as the read
    /// face derives it from every `runtime.instance_bound` fact. Read once per
    /// session: the snapshot is pinned, so the answer cannot change. A ledger
    /// with no binding facts is an empty map, not an error; a typed refusal
    /// (`instance_bindings_incomplete`, `instance_binding_malformed`, …) comes
    /// back with its code as the outermost context.
    pub fn instance_bindings(&self) -> Result<PortBindings> {
        let bindings = actingcommand_ledger_forensics::instance_bindings(
            &self.snapshot_for_read(),
            self.snapshot_position(),
        )
        .map_err(|error| {
            let code = error.code();
            anyhow::Error::new(error).context(code)
        })?;
        let mut ports = Vec::with_capacity(bindings.ports.len());
        for (port, members) in &bindings.ports {
            // The facts shown for a port are those of its latest binding.
            let latest = members
                .iter()
                .filter_map(|id| bindings.latest.get(id))
                .max_by_key(|binding| binding.sequence)
                .ok_or_else(|| {
                    anyhow!("{CONSOLE_INSTANCE_BINDING_MISSING}: 端口 {port} 没有绑定事实")
                })?;
            ports.push(PortEntry {
                port: *port,
                members: members.clone(),
                latest_instance_id: latest.instance_id,
                latest_alias: latest.instance_alias.clone(),
                latest_provenance: code(&latest.provenance),
                latest_sequence: latest.sequence,
            });
        }
        // An id's own port is the one its latest binding names as HOST:PORT —
        // the same rule the read face uses for port membership.
        let port_of: BTreeMap<_, _> = bindings
            .latest
            .values()
            .filter(|binding| !binding.serial_configured)
            .filter_map(|binding| binding.adb_port.map(|port| (binding.instance_id, port)))
            .collect();
        Ok(PortBindings {
            ports,
            unported: bindings.unported.into_iter().collect(),
            port_of,
        })
    }

    /// The runtime fact store replayed at this session's snapshot position by
    /// the read face's own `runtime_facts_at`: the same position every page
    /// reads at. Read once per session; the snapshot is pinned.
    pub fn instance_facts(&self) -> OfflineFacts {
        let position = self.snapshot_position();
        // Positions start at 1: at 0 the ledger holds no event, and the read
        // face would refuse the position itself rather than say so.
        if position == 0 {
            return OfflineFacts::NoEvents;
        }
        let deadline = Instant::now() + acui_model::tuning::get().ledger_facts_read();
        let result =
            actingcommand_ledger_forensics::runtime_facts_at(&self.root, position, deadline);
        match result {
            ForensicRuntimeFactsResult::Available { position, facts, .. } => {
                let mut instances = Vec::new();
                fold_task_facts(&facts.records, &mut instances);
                OfflineFacts::Available { position, instances }
            }
            ForensicRuntimeFactsResult::NotAvailable { position, latest_sequence, reason } => {
                OfflineFacts::NotAvailable { position, latest_sequence, reason: code(&reason) }
            }
            ForensicRuntimeFactsResult::Failed { position, outcome, detail, io_kind } => {
                let io_kind = io_kind.map(|kind| acui_rows::code(&kind));
                let operation = outcome
                    .value("operation")
                    .and_then(|value| value.as_str())
                    .map(str::to_owned);
                let code = outcome.code().as_str().to_owned();
                OfflineFacts::Failed { position, code, operation, detail, io_kind }
            }
        }
    }

    pub fn open_report(&self) -> OpenReport {
        let snapshot = self.snapshot.borrow();
        let event_count = snapshot.event_count() as u64;
        let complete = snapshot.read_complete() && snapshot.corrupt_tail().is_none();
        OpenReport {
            backend: snapshot.backend().to_string(),
            latest_sequence: snapshot.latest_sequence(),
            event_count: if complete {
                LedgerCount::Counted(event_count)
            } else {
                LedgerCount::VerifiedPrefix(event_count)
            },
            read_complete: Some(snapshot.read_complete()),
            corrupt_tail: snapshot.corrupt_tail().map(|tail| {
                format!(
                    "{} 段{} 偏移{} 悬挂{}字节",
                    tail.code, tail.segment_index, tail.byte_offset, tail.dangling_byte_count
                )
            }),
            repair_count: match snapshot.repair_count() {
                Some(count) => LedgerCount::Counted(count as u64),
                None => LedgerCount::NoRepairLog,
            },
            writer: match snapshot.writer_metadata() {
                GlobalLedgerWriterMetadataObservation::Absent => WriterFacts::Absent,
                GlobalLedgerWriterMetadataObservation::Locked { byte_count } => {
                    WriterFacts::Locked { byte_count: *byte_count }
                }
                GlobalLedgerWriterMetadataObservation::Readable(metadata) => {
                    WriterFacts::Readable {
                        owner_id: metadata.owner_id().to_string(),
                        pid: metadata.pid(),
                        active: metadata.active(),
                        started_at_unix_ms: metadata.started_at_unix_ms(),
                    }
                }
            },
        }
    }
}

/// One session against the running Runtime, read at one pinned snapshot: the
/// ledger head the Runtime stated in memory when the session opened (its
/// status read, else its fact snapshot; see `read_instances`) — the same
/// pinned-snapshot session the offline face gives, so both faces page and
/// cursor alike. No page is ever asked without that pin.
pub struct OnlineSource {
    root: PathBuf,
    /// The session's main connection, at the client's default io timeout:
    /// the status and fact reads a pin is taken from, follow polls, and
    /// `open_report`. Rebuilt after the client latched it (see `Rebuilding`).
    main: Rebuilding,
    /// The connection every page reads through.
    pages: LedgerPages,
    /// The connection material reads go through, on the frame worker, at the
    /// client's default io timeout. Apart from the main one: the clones of a
    /// connection share it, and their exchanges wait for one another, so a
    /// material read, which may run up to `frame_read_seconds`, would
    /// otherwise hold a follow poll or a status read behind it. Rebuilt after
    /// a read latched it (see `MaterialReader::Online`).
    material: Rebuilding,
    /// The pin every page reads at. `repin` moves it on a person's jump to the
    /// latest; `poll` moves it when following is turned on and while following.
    snapshot: Cell<u64>,
    /// Whether every page read at the current pin read its source whole
    /// (`page_source_complete`); `None` until a page at that pin came back.
    /// Starts over whenever the pin moves.
    read_complete: Cell<Option<bool>>,
    instances: RefCell<Result<RuntimeInstances, ClientFailure>>,
    /// Workflow #392: whether every page asks for its effect intents' sampling evidence, by the
    /// Runtime's build manifest as the session opened (`asks_sampling`); why not, when that
    /// manifest could not be read, and then no page asks.
    sampling: Result<bool, String>,
    /// #524 510b: whether the task facts are read by their keys (FACT-PREFIX), by the Runtime's
    /// build manifest as the session opened (`asks_fact_prefixes`); a manifest that does not
    /// read is no, and the whole store is read and kept here.
    fact_prefixes: bool,
    /// #524 510b: whether every page asks for its lifecycle records' phases, by the Runtime's
    /// build manifest as the session opened (`asks_lifecycle_phase`); a manifest that does not
    /// read is no.
    lifecycle: bool,
}

/// How a kept connection is made again: `OnlineSource::connect` for the main
/// and the material connection, `LedgerPages::connect` for the page one, each
/// through `runtime_connection`.
type Connect = fn(&Path) -> Result<RuntimeClient, NoConnection>;

/// A connection the session keeps — the main, the page or the material one —
/// rebuilt after the client latched it. R-0c (Runtime contracts/runtime-interface.md,
/// the client methods): a receipt timeout, and any exchange that fails fatally
/// (`is_fatal`: without the Runtime's error projection, or with a fatal one),
/// latches the connection, and every later exchange on it or on a clone of it
/// fails the same way; the Runtime is asked again only on a new connection. So
/// the first exchange after such a failure connects anew, to the session's
/// owner epoch, and goes out there. Nothing is sent again here: a failed
/// exchange comes back as it failed. A rebuild waits for its TCP connect,
/// `Health` and `BindChannel`, each within the connection's io timeout. (A fatal
/// failure before the send latches nothing; the rebuild then costs one connect.)
struct Rebuilding {
    connect: Connect,
    connection: RefCell<RuntimeClient>,
    /// The session's owner epoch, of its first connection: a rebuilt connection
    /// must reach that same Runtime, since every pin was stated by it.
    owner_epoch: OwnerEpoch,
    /// Set once an exchange on the connection, or on a clone of it, failed
    /// fatally; a material read on the frame worker sets it on the material
    /// connection (see `MaterialReader::Online`). Cleared by a rebuild.
    latched: Arc<AtomicBool>,
}

/// Why a rebuild left the latched connection in place.
enum RebuildFailed {
    /// No connection: the client's failure, or, in root mode, a Runtime not connected to
    /// (`runtime_connection`).
    Connect(NoConnection),
    /// The new connection reached a Runtime of another owner epoch.
    OwnerEpochChanged,
}

impl fmt::Display for RebuildFailed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connect(error) => write!(formatter, "{error}"),
            Self::OwnerEpochChanged => formatter.write_str(CONSOLE_RUNTIME_OWNER_CHANGED),
        }
    }
}

impl RebuildFailed {
    /// As the card shows a client failure: the client's own error, or the
    /// console's own `CONSOLE_RUNTIME_OWNER_CHANGED` at the client's connect
    /// operation.
    fn into_failure(self) -> ClientFailure {
        match self {
            Self::Connect(error) => ClientFailure::from(error),
            Self::OwnerEpochChanged => ClientFailure {
                code: CONSOLE_RUNTIME_OWNER_CHANGED,
                operation: CONNECT_RUNTIME,
                runtime_code: None,
                host: None,
            },
        }
    }

    /// As a read's error shows it: `prefix`, then the reason, as text. A
    /// Runtime of another owner epoch, and one not connected to in root mode,
    /// also carries the console's own code beneath that text, for
    /// `console_code`; the text is the same either way.
    fn into_error(self, prefix: &str) -> anyhow::Error {
        let text = format!("{prefix}{self}");
        let code = match &self {
            Self::Connect(not) => not.console_code(),
            Self::OwnerEpochChanged => Some(CONSOLE_RUNTIME_OWNER_CHANGED),
        };
        match code {
            Some(code) => anyhow::Error::new(ConsoleCode(code)).context(text),
            None => anyhow!(text),
        }
    }
}

/// One outcome code beneath the text of a read's error: one of the console's
/// own, or the Runtime's code of a page it did not answer
/// (`UNANSWERED_PAGE_CODES`). The text already holds the code, and this lets
/// the window find it and show its words without reading the text.
#[derive(Debug)]
struct ConsoleCode(&'static str);

impl fmt::Display for ConsoleCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for ConsoleCode {}

/// The outcome code a read's error carries, if any: the console's own
/// `CONSOLE_RUNTIME_OWNER_CHANGED`, from a rebuild that reached a Runtime of
/// another owner epoch, or `CONSOLE_ONLINE_PAGE_UNBOUNDED`, from a page the
/// online face refused to send; or the Runtime's code of a page it did not
/// answer (`UNANSWERED_PAGE_CODES`).
pub fn console_code(error: &anyhow::Error) -> Option<&'static str> {
    error.chain().find_map(|cause| cause.downcast_ref::<ConsoleCode>()).map(|code| code.0)
}

impl Rebuilding {
    fn new(connect: Connect, client: RuntimeClient, owner_epoch: OwnerEpoch) -> Self {
        Self {
            connect,
            connection: RefCell::new(client),
            owner_epoch,
            latched: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Replaces the connection with a fresh one to the session's Runtime and
    /// clears `latched`. When the connect fails, or reaches a Runtime of another
    /// owner epoch, the old connection and `latched` stay.
    fn reconnect(&self, root: &Path) -> Result<(), RebuildFailed> {
        let client = (self.connect)(root).map_err(RebuildFailed::Connect)?;
        if client.runtime_info().owner_epoch() != self.owner_epoch {
            return Err(RebuildFailed::OwnerEpochChanged);
        }
        *self.connection.borrow_mut() = client;
        self.latched.store(false, Ordering::SeqCst);
        Ok(())
    }

    /// The connection to ask on: rebuilt first when an earlier exchange latched it.
    fn client(&self, root: &Path) -> Result<RuntimeClient, RebuildFailed> {
        if self.latched.load(Ordering::SeqCst) {
            self.reconnect(root)?;
        }
        Ok(self.current())
    }

    /// The connection as it stands, latched or not.
    fn current(&self) -> RuntimeClient {
        self.connection.borrow().clone()
    }

    /// Marks the connection for a rebuild when `error` is fatal, the failures
    /// the client latches a connection on.
    fn note(&self, error: &RuntimeClientError) {
        if error.is_fatal() {
            self.latched.store(true, Ordering::SeqCst);
        }
    }

    /// `note`, then the error as the card shows it.
    fn failure(&self, error: RuntimeClientError) -> ClientFailure {
        self.note(&error);
        ClientFailure::from(error)
    }
}

/// The session's own connection for ledger pages: actor `ui`, source `ui`,
/// channel `ui`, as the main connection, but at `ledger_page_io_seconds`, and
/// apart from it, so a slow page latches neither the follow polls nor the
/// material reads. Rebuilt after the client latched it, as the main connection
/// is (see `Rebuilding`).
struct LedgerPages {
    connection: Rebuilding,
}

impl LedgerPages {
    fn connect(root: &Path) -> Result<RuntimeClient, NoConnection> {
        runtime_connection(
            RuntimeClientConfig::new(root, RuntimeChannel::Ui, EventActor::Ui, EventSource::Ui)
                .with_io_timeout(acui_model::tuning::get().ledger_page_io()),
        )
    }

    /// The page connection at open, to the Runtime of the session's owner
    /// epoch, the one the main connection reached. A failed connect fails the
    /// online face as its main connect does.
    fn open(root: &Path, owner_epoch: OwnerEpoch) -> Result<Self> {
        let client = Self::connect(root).map_err(|not| online_unavailable(&not))?;
        if client.runtime_info().owner_epoch() != owner_epoch {
            bail!("在线读面不可用 / online source unavailable: {CONSOLE_RUNTIME_OWNER_CHANGED}");
        }
        Ok(Self { connection: Rebuilding::new(Self::connect, client, owner_epoch) })
    }

    /// One page exchange, `call` on the page connection, rebuilt first when an
    /// earlier exchange latched it. A page query only reads; it writes nothing
    /// into the ledger, so asking it again is safe. But the query that timed
    /// out may still be running on the Runtime's ledger reader pool, so a
    /// timeout (see `page_timed_out`) is retried once only, after
    /// `ledger_page_retry_ms`, on a rebuilt connection, and not at all
    /// when the rebuilt connection reaches a Runtime of another owner epoch:
    /// the pin was stated by the one that is gone. Any other failure, and the
    /// retry's, comes back as it is (`page_failed`): a page the Runtime did not
    /// answer (`UNANSWERED_PAGE_CODES`) is not asked again. Every failure reads
    /// `Runtime 查询失败：` and the client's error; a timeout whose rebuild
    /// failed carries the rebuild's reason after it.
    fn exchange<T>(
        &self,
        root: &Path,
        call: impl Fn(&RuntimeClient) -> Result<T, RuntimeClientError>,
    ) -> Result<T> {
        let client = self
            .connection
            .client(root)
            .map_err(|reason| reason.into_error("Runtime 查询失败："))?;
        let first = match call(&client) {
            Ok(value) => return Ok(value),
            Err(error) => error,
        };
        drop(client);
        self.connection.note(&first);
        if !page_timed_out(&first) {
            return Err(page_failed(&first));
        }
        std::thread::sleep(acui_model::tuning::get().ledger_page_retry());
        if let Err(reason) = self.connection.reconnect(root) {
            return Err(reason.into_error(&format!("Runtime 查询失败：{first}；")));
        }
        let client = self.connection.current();
        call(&client).map_err(|error| {
            self.connection.note(&error);
            page_failed(&error)
        })
    }
}

/// A page exchange's failure as a read's error: `Runtime 查询失败：` and the
/// client's error, which names the Runtime's code. A page the Runtime did not
/// answer — its receipt's outcome is one of `UNANSWERED_PAGE_CODES` — also
/// carries that code beneath the text, for `console_code`, so the window says
/// it with its code and leaves the next read to a person.
fn page_failed(error: &RuntimeClientError) -> anyhow::Error {
    let text = format!("Runtime 查询失败：{error}");
    let refused = error.receipt_outcome().map(|outcome| outcome.code().as_str());
    let unanswered = refused
        .and_then(|refused| UNANSWERED_PAGE_CODES.into_iter().find(|code| *code == refused));
    match unanswered {
        Some(code) => anyhow::Error::new(ConsoleCode(code)).context(text),
        None => anyhow!(text),
    }
}

/// Refuses, before it is sent, an online page the console's own bounds do not
/// allow (#429): every online page reads one window of positions at the pin,
/// `from_sequence` and `to_sequence` both stated, `1 <= from <= to <= pin`, at
/// most `MAX_ONLINE_WINDOW` positions — a frame's lookup, keyed by its frame
/// id, at most `FRAME_LOOKUP_REACH` either side of its event; the lookup of a
/// run's display map (UI-PT1), of exactly that query's shape
/// (`run_map_lookup`), back to the run's start, as wide as the pin: the run's
/// own link index drives the Runtime's statement then, and the window enters
/// it as that index's second term (Runtime 945727d4
/// `crates/ledger/src/global/sqlite.rs:4764-4790, 4856`), so its work follows
/// the run's rows, not the window. Any other page that carries a run id, such
/// as a timeline window read under a person's `run_` filter, is held to
/// `MAX_ONLINE_WINDOW` like every other page. Every online page, those two
/// lookups included, also carries no time condition: with one, the Runtime's
/// planner may read through the time index, where the sequence bounds do not
/// hold the scan, and a page's work grows with all the history before its
/// window. No read of the window asks for a page these bounds refuse; one that
/// did is a defect, said loudly with `CONSOLE_ONLINE_PAGE_UNBOUNDED`, and
/// nothing is sent.
fn check_online_page(query: &EventQuery, pin: u64) -> Result<()> {
    let widest = if query.frame_id.is_some() {
        2 * FRAME_LOOKUP_REACH + 1
    } else if run_map_lookup(query) {
        u64::MAX
    } else {
        MAX_ONLINE_WINDOW
    };
    let bounded = match (query.from_sequence, query.to_sequence) {
        (Some(from), Some(to)) => 1 <= from && from <= to && to <= pin && to - from < widest,
        _ => false,
    };
    let timed = query.from_timestamp_unix_ms.is_some() || query.to_timestamp_unix_ms.is_some();
    if bounded && !timed {
        return Ok(());
    }
    let text = format!(
        "{CONSOLE_ONLINE_PAGE_UNBOUNDED}: from_sequence={:?} to_sequence={:?} pin={pin} \
         widest={widest} from_timestamp_unix_ms={:?} to_timestamp_unix_ms={:?}",
        query.from_sequence,
        query.to_sequence,
        query.from_timestamp_unix_ms,
        query.to_timestamp_unix_ms,
    );
    Err(anyhow::Error::new(ConsoleCode(CONSOLE_ONLINE_PAGE_UNBOUNDED)).context(text))
}

/// Whether `query` is the lookup of a run's display map (UI-PT1), the ledger
/// window's one read of a run's `task.geometry_observed` records, and nothing
/// wider: it names a run id; its types are exactly that one, by `event_types`,
/// and it names no `event_type`; it names no other per-run link (a request, a
/// correlation, a causation, a task, a lease, a frame, an action or a
/// recognition); and it has no time condition.
fn run_map_lookup(query: &EventQuery) -> bool {
    let other_links = [
        query.request_id.is_some(),
        query.correlation_id.is_some(),
        query.causation_id.is_some(),
        query.task_id.is_some(),
        query.lease_id.is_some(),
        query.frame_id.is_some(),
        query.action_id.is_some(),
        query.recognition_id.is_some(),
    ];
    query.run_id.is_some()
        && query.event_types == [EventType::TaskGeometryObserved]
        && query.event_type.is_none()
        && !other_links.contains(&true)
        && query.from_timestamp_unix_ms.is_none()
        && query.to_timestamp_unix_ms.is_none()
}

/// Whether a page exchange timed out waiting for its receipt: the client's
/// `runtime_receipt_header_failed` (or `runtime_receipt_timeout`, which a
/// receipt deadline gives) with the header read's io kind `TimedOut` or
/// `WouldBlock`, as Windows and Unix spell a socket read timeout. The code is
/// compared as its spelling (see `Spelling`).
fn page_timed_out(error: &RuntimeClientError) -> bool {
    matches!(error.code().spelling(), "runtime_receipt_header_failed" | "runtime_receipt_timeout")
        && error.receipt_header_io().is_some_and(|io| {
            matches!(io.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock)
        })
}

/// The client's own spelling of its connect operation (`ClientLocation::ConnectRuntime`).
const CONNECT_RUNTIME: &str = "connect_runtime";

/// The running Runtime's instances: one status read and one fact snapshot, the
/// two reads the session's pin is taken from, at open and again on a person's
/// jump to the latest; while following, each poll's fact snapshot refreshes
/// the task facts alone. Each read is at the ledger position the Runtime stated for it, which
/// may be past the pin: state as last read, not state at the pinned snapshot,
/// and the card says so. Neither read appends a ledger record (AO-4q).
#[derive(Debug, Clone)]
pub struct RuntimeInstances {
    /// The ledger's committed head when the Runtime sampled the status
    /// (`ledger_committed_head`; 0 for an empty ledger).
    pub status_sequence: u64,
    /// The ledger position the fact snapshot is sealed at.
    pub facts_position: u64,
    /// The global scheduling pause, as the same status read reported it.
    pub global_pause: Option<PauseFact>,
    pub instances: Vec<RuntimeInstance>,
}

/// A scheduling pause as one status read reported it (Workflow #191 ps1): the
/// reason its caller gave, a name of `[a-z0-9_.-]` the contract keeps as it
/// was given; its revision and since when; an instance pause's stage, and,
/// since Runtime 0.12.75 (#480 PG-2e), its mode and what its latest check read
/// in its way; and what a conditional resume of exactly this pause names
/// (`resume_paused`). Since that release the status is where every observer
/// learns those two, this console of another party's pause too
/// (`contracts/scheduling-pause.md` 815-819, at 945727d4).
#[derive(Debug, Clone)]
pub struct PauseFact {
    pub reason: String,
    pub revision: u64,
    pub since_unix_ms: u64,
    /// `None` for the global pause, which has no stage.
    pub stage: Option<PauseStage>,
    /// The mode the Runtime treats an instance pause as (`pause_mode`), in every stage: the one
    /// its request set, and `stand` for one no request set (restored at a start, held at a first
    /// start, held again with `instance.added`). The mode is not kept across a restart, so every
    /// pause restored at a start answers `stand`, a tool's hold among them: who set a pause is its
    /// `reason`'s to say, never this (`contracts/scheduling-pause.md` 820-823, 849-852). `None`
    /// for the global pause, which has none, and only from a Runtime before 0.12.75, which
    /// answers no mode (803-806).
    pub mode: Option<PauseMode>,
    /// What an instance pause's own latest check read in its way (`in_the_way`), each word once:
    /// as old as that check, ten seconds after a failed one and older while a check waits
    /// (834-841). Empty for the global pause, always in stage `released`, from a Runtime before
    /// 0.12.75, and before `released` when that check read nothing or none ran yet: an empty one
    /// does not say that nothing is in the way, and only the stage says the pause is quiet
    /// (824-833, 842-849).
    pub in_the_way: Vec<Obstacle>,
    pub target: PauseTarget,
}

/// Where an instance pause stands (`InstancePauseStage`): its runs still
/// draining, its device being handed back, or handed back. Since Runtime 0.12.73
/// (#480 PG-2c) a person's pause (`stand`, this console's own among them) is
/// resumed in every stage, and a tool's hold (`quiet_or_lift`, a Lab recording's)
/// only once released: the Runtime refuses the other two of it
/// (`scheduling_pause_draining`, `scheduling_pause_releasing`; runtime-host
/// `host/policy_dispatch.rs` 1242-1280, `check_resumable`, at 945727d4), as
/// [`resume_taken`] reads it. A pause is quiet once released, and by nothing
/// else (`contracts/scheduling-pause.md` 848-849).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseStage {
    Draining,
    Paused,
    Released,
}

/// The contract's stage as this crate's.
pub(crate) const fn pause_stage(stage: InstancePauseStage) -> PauseStage {
    match stage {
        InstancePauseStage::Draining => PauseStage::Draining,
        InstancePauseStage::Paused => PauseStage::Paused,
        InstancePauseStage::Released => PauseStage::Released,
    }
}

/// What an instance pause does with what is still in its way at the end of its caller's time
/// (`SchedulingPauseMode`, #480 PG-2c; contract `runtime.rs` 2295-2321 at 945727d4), as the
/// status answers it since Runtime 0.12.75 ([`PauseFact::mode`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseMode {
    /// A person's or an agent's pause (this console's, `actingctl`'s, the Lab's `pause` row's and
    /// MCP's): the Runtime never lifts it, and takes a person's resume of it in every stage.
    Stand,
    /// A tool's hold (the Lab's rescue module's, a recording's): quiet within its caller's time or
    /// lifted; its resume is taken only once it is released.
    QuietOrLift,
}

/// The contract's mode as this crate's.
const fn pause_mode(mode: SchedulingPauseMode) -> PauseMode {
    match mode {
        SchedulingPauseMode::Stand => PauseMode::Stand,
        SchedulingPauseMode::QuietOrLift => PauseMode::QuietOrLift,
    }
}

/// Whether the Runtime takes a person's resume of a pause now, by the `stage` and the `mode` one
/// status read reported of it ([`PauseFact`]) and the rule it judges an instance resume by
/// (runtime-host `host/policy_dispatch.rs` 1242-1280, `check_resumable`, at 945727d4;
/// `contracts/scheduling-pause.md` 543-547, 574-575, 708-709):
///
/// - the global pause, which has no stage, is taken (5138-5173), and so is an instance pause
///   handed back, in either mode (1278);
/// - a person's pause (`stand`) still draining or handing its device back is taken (1263, 1278);
/// - a tool's hold (`quiet_or_lift`) still on its way is refused, `scheduling_pause_draining` or
///   `scheduling_pause_releasing` (1270-1277);
/// - `None`: a pause still on its way from a Runtime before 0.12.75, whose status answers no mode,
///   so this read does not say.
///
/// Neither the reason nor who should lift a pause moves this: that is the caller's to say. Nor is
/// whether the pause is still the one read: that is the resume's own condition (`resume_paused`).
pub fn resume_taken(stage: Option<PauseStage>, mode: Option<PauseMode>) -> Option<bool> {
    match (stage, mode) {
        (None | Some(PauseStage::Released), _) => Some(true),
        (Some(PauseStage::Draining | PauseStage::Paused), Some(PauseMode::Stand)) => Some(true),
        (Some(PauseStage::Draining | PauseStage::Paused), Some(PauseMode::QuietOrLift)) => {
            Some(false)
        }
        (Some(PauseStage::Draining | PauseStage::Paused), None) => None,
    }
}

/// The one pause a conditional resume lifts (Workflow #338 R4): its scope, and
/// the owner epoch and the revision of the status read that reported it. The
/// Runtime compares both under its pause table's lock and refuses the resume
/// of any other pause (`scheduling_pause_owner_epoch_mismatch`,
/// `scheduling_pause_revision_mismatch`). Made only from a status read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseTarget {
    scope: SchedulingPauseScope,
    expected: SchedulingPauseExpectation,
}

impl PauseTarget {
    /// The paused instance's alias; `None` for the global pause.
    pub fn instance_alias(&self) -> Option<&str> {
        self.scope.instance_alias()
    }

    /// The revision the status read reported.
    pub fn revision(&self) -> u64 {
        self.expected.revision
    }

    /// The owner epoch of the status read, as the wire spells it.
    pub fn owner_epoch(&self) -> String {
        code(&self.expected.owner_epoch)
    }
}

/// One instance as the status read registers it, with the `task.` facts the
/// snapshot holds for its id. A fact the snapshot holds for an id the status
/// does not register gets a row of its own with `status: None`; offline there
/// is no status read, and every row has `status: None`.
#[derive(Debug, Clone)]
pub struct RuntimeInstance {
    pub instance_id: String,
    pub status: Option<RuntimeInstanceLive>,
    pub game: Option<String>,
    pub server: Option<String>,
    pub page: Option<String>,
}

/// The instances' task facts as the offline face replays them at the pinned
/// position, or why it could not: the read face's own reason or error.
#[derive(Debug, Clone)]
pub enum OfflineFacts {
    /// The pinned position is 0: the ledger holds no event yet.
    NoEvents,
    Available { position: u64, instances: Vec<RuntimeInstance> },
    /// `reason` as the read face spells it (`ledger_empty`, `position_beyond_snapshot`).
    NotAvailable { position: u64, latest_sequence: u64, reason: String },
    /// The read face's failure as its outcome states it (ledger revision 3):
    /// the relayed code, and its `operation` value when the catalog lists that
    /// spelling (`None` otherwise).
    Failed {
        position: u64,
        code: String,
        operation: Option<String>,
        detail: String,
        /// The io error's kind, when the failure came from one.
        io_kind: Option<String>,
    },
}

/// What a session read about its instances: online, status and facts as last
/// read (see `RuntimeInstances`); offline, the facts at the pin.
pub enum InstanceFacts<'a> {
    Online(Ref<'a, Result<RuntimeInstances, ClientFailure>>),
    Offline(&'a OfflineFacts),
}

#[derive(Debug, Clone)]
pub struct RuntimeInstanceLive {
    /// The id the status read states for the instance, typed: what a pick in
    /// the ledger window's instance box queries by. `RuntimeInstance` carries
    /// the same id as text.
    pub id: InstanceId,
    pub alias: String,
    pub adb_port: Option<u16>,
    pub lease_active: bool,
    /// Never true together with `lease_active`, by contract.
    pub takeover_cooldown_active: bool,
    pub queued_request_count: u32,
    /// The instance's own scheduling pause, apart from the global one.
    pub pause: Option<PauseFact>,
}

impl OnlineSource {
    /// Discovery is the client's: it reads `runtime-info.json`, takes the
    /// loopback address from it and checks the owner epoch on connect. This is
    /// the console's own connection (actor `ui`, source `ui`), for what it asks
    /// on its own — the status and facts read at open, follow polls, probes,
    /// and, on a connection of their own, material reads and the status read
    /// again after a person's resume; pages go through the session's page
    /// connection (`LedgerPages`). Made through `runtime_connection`, as every
    /// connection is.
    fn connect(root: &Path) -> Result<RuntimeClient, NoConnection> {
        runtime_connection(RuntimeClientConfig::new(
            root,
            RuntimeChannel::Ui,
            EventActor::Ui,
            EventSource::Ui,
        ))
    }

    /// A connection for what a person does at the console — a button press, a
    /// shutdown request, a discovery query, a scheduling resume: actor `user`,
    /// source `ui`. The Runtime admits a shutdown request, an instance
    /// discovery and a scheduling resume only from this origin or an
    /// operator's CLI.
    ///
    /// Both console connections bind channel `ui` (Runtime
    /// contracts/runtime-interface.md, #389 U-2). Every press takes a fresh one
    /// and drops it after: a connection the client latched (R-0c: a receipt
    /// timeout, or any fatal failure) is never asked again, and nothing written
    /// is sent twice. The console keeps no write connection. Made through
    /// `runtime_connection`, as every connection is.
    fn connect_as_person(root: &Path) -> Result<RuntimeClient, NoConnection> {
        runtime_connection(RuntimeClientConfig::new(
            root,
            RuntimeChannel::Ui,
            EventActor::User,
            EventSource::Ui,
        ))
    }

    /// The position this session reads at is the ledger head the Runtime
    /// states in memory (`read_instances`): its status read's
    /// `ledger_committed_head`, else its fact snapshot's `ledger_position`. No
    /// page is asked for it. When neither read states a head the session does
    /// not open, with both reads' errors; it never falls back to a page asked
    /// without a snapshot. The page and the material connection are made
    /// first, to the Runtime the main connection reached.
    fn pin(root: PathBuf, client: RuntimeClient) -> Result<Self> {
        let owner_epoch = client.runtime_info().owner_epoch();
        let main = Rebuilding::new(Self::connect, client, owner_epoch);
        let pages = LedgerPages::open(&root, owner_epoch)?;
        let material = Self::open_material(&root, owner_epoch)?;
        let fact_prefixes = asks_fact_prefixes().unwrap_or(false);
        let read = read_instances(&main, &root, fact_prefixes);
        let snapshot = read.head.map_err(|unstated| {
            unstated.into_error("在线读面不可用 / online source unavailable: ")
        })?;
        let sampling = asks_sampling();
        let lifecycle = asks_lifecycle_phase().unwrap_or(false);
        Ok(Self {
            root,
            main,
            pages,
            material,
            snapshot: Cell::new(snapshot),
            read_complete: Cell::new(None),
            instances: RefCell::new(read.instances),
            sampling,
            fact_prefixes,
            lifecycle,
        })
    }

    /// Why the pages ask for no sampling evidence, when the Runtime's build manifest could not be
    /// read as the session opened.
    pub fn sampling_unread(&self) -> Option<&str> {
        self.sampling.as_ref().err().map(String::as_str)
    }

    /// The material connection at open, to the Runtime of the session's owner
    /// epoch, as the page connection is made (`LedgerPages::open`): a failed
    /// connect fails the online face as its main connect does.
    fn open_material(root: &Path, owner_epoch: OwnerEpoch) -> Result<Rebuilding> {
        let client = Self::connect(root).map_err(|not| online_unavailable(&not))?;
        if client.runtime_info().owner_epoch() != owner_epoch {
            bail!("在线读面不可用 / online source unavailable: {CONSOLE_RUNTIME_OWNER_CHANGED}");
        }
        Ok(Rebuilding::new(Self::connect, client, owner_epoch))
    }

    pub fn instances(&self) -> Ref<'_, Result<RuntimeInstances, ClientFailure>> {
        self.instances.borrow()
    }

    /// A person's jump to the latest: status and facts read again, as at open
    /// (`read_instances`), and the pin moved to the head they state; `Ok(true)`
    /// when it moved. Pages read after this read at the new pin. The instances
    /// are what this read found, whatever became of the pin; when neither read
    /// stated a head the pin stays, and the error carries both reasons. Neither
    /// read appends a ledger record, and no page is asked.
    pub fn repin(&self) -> Result<bool> {
        let read = read_instances(&self.main, &self.root, self.fact_prefixes);
        *self.instances.borrow_mut() = read.instances;
        let snapshot = read.head.map_err(|unstated| unstated.into_error(""))?;
        let moved = snapshot != self.snapshot.get();
        if moved {
            self.snapshot.set(snapshot);
            self.read_complete.set(None);
        }
        Ok(moved)
    }

    /// One follow poll: a single fact snapshot. The Runtime keeps its fact
    /// store in memory and states it at the ledger's latest position, so this
    /// reads no ledger and writes nothing. When that position is past the pin,
    /// the pin moves to it (`Ok(true)`); the task facts are taken from the same
    /// snapshot, each instance keeping its status as last read — following
    /// reads no status; a person's jump to the latest does.
    pub fn poll(&self) -> Result<bool> {
        let client = self
            .main
            .client(&self.root)
            .map_err(|reason| reason.into_error("Runtime 事实快照读取失败："))?;
        let snapshot = client
            .runtime_fact_snapshot_kept(&TASK_FACT_KEYS, self.fact_prefixes)
            .map(|read| read.snapshot)
            .map_err(|error| {
                self.main.note(&error);
                anyhow!("Runtime 事实快照读取失败：{error}")
            })?;
        let moved = snapshot.ledger_position > self.snapshot.get();
        if moved {
            self.snapshot.set(snapshot.ledger_position);
            self.read_complete.set(None);
        }
        self.refold(&snapshot);
        Ok(moved)
    }

    /// The task facts of one snapshot over the instances as last read; a
    /// failed status read at open stays as it was.
    fn refold(&self, snapshot: &RuntimeFactSnapshot) {
        let refolded = match &*self.instances.borrow() {
            Err(_) => return,
            Ok(current) => {
                let mut instances: Vec<RuntimeInstance> = current
                    .instances
                    .iter()
                    .filter(|instance| instance.status.is_some())
                    .map(|instance| RuntimeInstance {
                        game: None,
                        server: None,
                        page: None,
                        ..instance.clone()
                    })
                    .collect();
                fold_task_facts(&snapshot.records, &mut instances);
                RuntimeInstances {
                    status_sequence: current.status_sequence,
                    facts_position: snapshot.ledger_position,
                    global_pause: current.global_pause.clone(),
                    instances,
                }
            }
        };
        *self.instances.borrow_mut() = Ok(refolded);
    }

    /// Re-reads status and facts, as at open, on a connection made for this
    /// read alone, to the session's Runtime, and let go after it: after a
    /// person's resume (`resume_paused`), whatever became of it. A connect that
    /// fails, or reaches a Runtime of another owner epoch, is the read's
    /// failure, as a rebuild's is.
    pub fn reread_instances(&self) {
        let owner_epoch = self.main.owner_epoch;
        let fresh = Self::connect(&self.root).map_err(RebuildFailed::Connect).and_then(|client| {
            if client.runtime_info().owner_epoch() != owner_epoch {
                return Err(RebuildFailed::OwnerEpochChanged);
            }
            Ok(Rebuilding::new(Self::connect, client, owner_epoch))
        });
        let reread = match fresh {
            Ok(connection) => read_instances(&connection, &self.root, self.fact_prefixes).instances,
            Err(reason) => Err(reason.into_failure()),
        };
        *self.instances.borrow_mut() = reread;
    }

    pub fn state_root(&self) -> &Path {
        &self.root
    }

    pub fn snapshot_position(&self) -> u64 {
        self.snapshot.get()
    }

    /// The same page request as offline, at the pin, answered by the Runtime on
    /// the page connection; only a page within the console's own bounds is
    /// sent (`check_online_page`). Each page that comes back at the pin is
    /// folded into whether the pages at that pin read their source whole.
    pub fn query(
        &self,
        query: &EventQuery,
        limit: u16,
        cursor: Option<RuntimeEventQueryCursor>,
        recovery: RunRecovery,
    ) -> Result<RuntimeEventQueryPage> {
        let pin = self.snapshot.get();
        check_online_page(query, pin)?;
        let sampling = matches!(self.sampling, Ok(true));
        let request = page_request(limit, cursor, pin, recovery, sampling, self.lifecycle)?;
        let page = self.pages.exchange(&self.root, |client| {
            client.query_event_page(query.clone(), ProjectionProfile::Ui, request.clone())
        })?;
        if page.snapshot_ledger_position() == pin {
            let whole = self.read_complete.get().unwrap_or(true) && page_source_complete(&page);
            self.read_complete.set(Some(whole));
        }
        Ok(page)
    }

    /// The medium, the corrupt tail, the writer record and the repair count are
    /// the offline face's observations of the files; the Runtime does not
    /// state them through its page or its runtime info. Online, the writer is
    /// the Runtime this session is connected to, as its own
    /// `runtime-info.json` describes it. The event count is the pinned position:
    /// the contract states sequences are gap-free from 1, so the count at a
    /// position is that position (`runtime-state-observation.md`). Whether the
    /// ledger read whole is what the pages read at the pin said, `None` before
    /// the first of them.
    pub fn open_report(&self) -> OpenReport {
        let client = self.main.current();
        let info = client.runtime_info();
        OpenReport {
            backend: "runtime".to_string(),
            latest_sequence: self.snapshot.get(),
            event_count: LedgerCount::Counted(self.snapshot.get()),
            read_complete: self.read_complete.get(),
            corrupt_tail: None,
            repair_count: LedgerCount::NotStatedByRuntime,
            writer: WriterFacts::Runtime {
                pid: info.pid(),
                owner_epoch: code(&info.owner_epoch()),
                started_at_unix_ms: info.started_at_unix_ms(),
            },
        }
    }

    /// The material handle on the material connection, rebuilt first when an
    /// earlier read latched it; when that rebuild fails, a handle whose read
    /// says why.
    fn material_reader(&self) -> MaterialReader {
        match self.material.client(&self.root) {
            Ok(client) => {
                MaterialReader::Online { client, latched: Arc::clone(&self.material.latched) }
            }
            Err(reason) => MaterialReader::Unavailable(reason.to_string()),
        }
    }
}

/// Whether a page derives its `run_recovery` groups (#422 QR-2). The
/// timeline's windows do: the view folds a run's resolved failures under it,
/// and a run whose context the read budget cut says so (`context_limit`). A
/// span's point read, a time cursor's point read and a frame's lookup show no
/// group, and the Runtime reads no run's context for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRecovery {
    Derived,
    Skipped,
}

/// The request of every page a session asks, on either face: at most `limit`
/// rows, from `cursor`, at the pinned `snapshot`, without run recovery when
/// `recovery` skips it.
fn page_request(
    limit: u16,
    cursor: Option<RuntimeEventQueryCursor>,
    snapshot: u64,
    recovery: RunRecovery,
    sampling: bool,
    lifecycle: bool,
) -> Result<RuntimeEventQueryPageRequest> {
    let request = RuntimeEventQueryPageRequest::new(limit, cursor)
        .map_err(|error| anyhow!("页请求无效：{}", error.code()))?
        .at_snapshot(snapshot)
        .map_err(|error| anyhow!("快照位置无效：{}", error.code()))?;
    let request = match recovery {
        RunRecovery::Derived => request,
        RunRecovery::Skipped => request.without_run_recovery(),
    };
    // Workflow #392: each effect intent with the boxes its points were drawn in; unasked, the
    // request serializes as before.
    let request = if sampling { request.with_sampling() } else { request };
    // #524 510b: each lifecycle record with its phase; unasked, as before.
    Ok(if lifecycle { request.with_lifecycle_phase() } else { request })
}

/// Which read face `--source` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceMode {
    /// Online when the client can reach a Runtime through the state root;
    /// otherwise no face at all, with why (`Session::OfflineOffered`): the
    /// offline face opens only when a person asks for it (`Offline`).
    #[default]
    Auto,
    Offline,
    Online,
}

impl SourceMode {
    pub fn from_wire(text: &str) -> Option<Self> {
        match text {
            "auto" => Some(Self::Auto),
            "offline" => Some(Self::Offline),
            "online" => Some(Self::Online),
            _ => None,
        }
    }
}

/// Why a session reads offline, or, for `auto`, why it reads nothing: `auto`
/// never opens the offline face by itself (`Session::OfflineOffered`). Stated
/// on the instance card, so neither is ever silent.
#[derive(Debug, Clone)]
pub enum OfflineReason {
    /// `SourceMode::Offline`: `--source offline`, or a person's press in a
    /// window of `auto` that could not read online.
    Requested,
    /// `auto`: the client found no `runtime-info.json` in the state root.
    RuntimeInfoAbsent,
    /// `auto`: the state root names a Runtime, but the client could not
    /// connect to it. Carries the client's own error code and operation; in
    /// root mode also the console's own `CONSOLE_RUNTIME_GONE`, for a Runtime
    /// whose process is gone, which nothing connected to.
    ConnectFailed { code: &'static str, operation: &'static str },
}

/// The read face this session uses. Both faces answer the same query with the
/// same page, cursor and snapshot semantics; only where the answer comes from
/// differs.
pub enum ReadSource {
    Offline { source: Box<EvidenceSource>, reason: OfflineReason, facts: OfflineFacts },
    Online(OnlineSource),
}

/// What this session reads through: an open read face; the offline face the
/// ledger refused to open; or, for `auto` that could not read online, no face
/// at all. Unopened or offered, nothing is read — no page, no port map, no
/// material, no fact replay — and the launcher still works: the Runtime it
/// starts is what creates the ledger.
pub enum Session {
    Open(ReadSource),
    Unopened { root: PathBuf, reason: OfflineReason, failure: LedgerOpenFailure },
    /// `auto` could not read online, for `reason` (`RuntimeInfoAbsent` or
    /// `ConnectFailed`): the offline face could be opened, and is not. The
    /// ledger is not opened; only a person's press opens it, as a session of
    /// `SourceMode::Offline`.
    OfflineOffered { root: PathBuf, reason: OfflineReason },
}

impl Session {
    /// `Online` fails loud with the client's own error. `Auto` never opens the
    /// offline face: when the client could not reach a Runtime, it is
    /// `OfflineOffered`, with the reason, and the ledger is not touched. A
    /// Runtime that was reached but stated no ledger head (`OnlineSource::pin`)
    /// is an error in every mode. In root mode a Runtime not taken for the
    /// installation folder's (`runtime_connection`) is an error in every mode
    /// too, with the console's own code, and nothing of it is read, offline
    /// either; one whose process is gone is a Runtime that does not run.
    /// `Offline` opens the offline face; one the ledger refuses to open is not
    /// an error of the session: it is `Unopened`, with the ledger's own error.
    pub fn open(state_root: impl Into<PathBuf>, mode: SourceMode) -> Result<Self> {
        let root = state_root.into();
        match mode {
            SourceMode::Offline => {}
            SourceMode::Auto | SourceMode::Online => match OnlineSource::connect(&root) {
                Ok(client) => {
                    return OnlineSource::pin(root, client)
                        .map(|source| Self::Open(ReadSource::Online(source)))
                }
                Err(NoConnection::Failed(error)) if mode == SourceMode::Auto => {
                    let reason = match error.code().spelling() {
                        "runtime_info_unavailable" => OfflineReason::RuntimeInfoAbsent,
                        code => OfflineReason::ConnectFailed {
                            code,
                            operation: error.operation().spelling(),
                        },
                    };
                    return Ok(Self::OfflineOffered { root, reason });
                }
                Err(NoConnection::Gone) if mode == SourceMode::Auto => {
                    let reason = OfflineReason::ConnectFailed {
                        code: CONSOLE_RUNTIME_GONE,
                        operation: CONNECT_RUNTIME,
                    };
                    return Ok(Self::OfflineOffered { root, reason });
                }
                Err(not) => return Err(online_unavailable(&not)),
            },
        }
        let reason = OfflineReason::Requested;
        Ok(match EvidenceSource::open(&root) {
            Ok(source) => {
                let facts = source.instance_facts();
                Self::Open(ReadSource::Offline { source: Box::new(source), reason, facts })
            }
            Err(failure) => Self::Unopened { root, reason, failure },
        })
    }

    pub fn state_root(&self) -> &Path {
        match self {
            Self::Open(source) => source.state_root(),
            Self::Unopened { root, .. } | Self::OfflineOffered { root, .. } => root,
        }
    }

    pub fn offline_reason(&self) -> Option<&OfflineReason> {
        match self {
            Self::Open(source) => source.offline_reason(),
            Self::Unopened { reason, .. } | Self::OfflineOffered { reason, .. } => Some(reason),
        }
    }
}

impl ReadSource {
    pub fn state_root(&self) -> &Path {
        match self {
            Self::Offline { source, .. } => source.state_root(),
            Self::Online(source) => source.state_root(),
        }
    }

    /// The committed position pages read at: offline, fixed for the whole
    /// session; online, the pin as last moved.
    pub fn snapshot_position(&self) -> u64 {
        match self {
            Self::Offline { source, .. } => source.snapshot_position(),
            Self::Online(source) => source.snapshot_position(),
        }
    }

    /// One page at the pin: at most `limit` rows, from `cursor`, with or
    /// without run recovery.
    pub fn query(
        &self,
        query: &EventQuery,
        limit: u16,
        cursor: Option<RuntimeEventQueryCursor>,
        recovery: RunRecovery,
    ) -> Result<RuntimeEventQueryPage> {
        match self {
            Self::Offline { source, .. } => source.query(query, limit, cursor, recovery),
            Self::Online(source) => source.query(query, limit, cursor, recovery),
        }
    }

    pub fn open_report(&self) -> OpenReport {
        match self {
            Self::Offline { source, .. } => source.open_report(),
            Self::Online(source) => source.open_report(),
        }
    }

    pub fn offline_reason(&self) -> Option<&OfflineReason> {
        match self {
            Self::Offline { reason, .. } => Some(reason),
            Self::Online(_) => None,
        }
    }

    /// Workflow #392: why the pages ask for no sampling evidence, when the online face could not
    /// read the Runtime's build manifest; the offline face always asks.
    pub fn sampling_unread(&self) -> Option<&str> {
        match self {
            Self::Offline { .. } => None,
            Self::Online(source) => source.sampling_unread(),
        }
    }

    /// The port map, offline only: the Runtime does not derive bindings
    /// through its page, so online is `Ok(None)`, not a read.
    pub fn instance_bindings(&self) -> Result<Option<PortBindings>> {
        match self {
            Self::Offline { source, .. } => source.instance_bindings().map(Some),
            Self::Online(_) => Ok(None),
        }
    }

    /// The instances' task facts: online with their status, as last read;
    /// offline replayed at the pinned position, once per session.
    pub fn instance_facts(&self) -> InstanceFacts<'_> {
        match self {
            Self::Offline { facts, .. } => InstanceFacts::Offline(facts),
            Self::Online(source) => InstanceFacts::Online(source.instances()),
        }
    }

    /// Whether this face can follow the ledger: online only. Offline there
    /// is no running Runtime to write newer events.
    pub fn follows(&self) -> bool {
        matches!(self, Self::Online(_))
    }

    /// Online, status and facts read again and the pin moved to the head they
    /// state (see `OnlineSource::repin`); offline, `Ok(false)`.
    pub fn repin(&self) -> Result<bool> {
        match self {
            Self::Offline { .. } => Ok(false),
            Self::Online(source) => source.repin(),
        }
    }

    /// Online, one follow poll (see `OnlineSource::poll`); offline, `Ok(false)`.
    pub fn poll(&self) -> Result<bool> {
        match self {
            Self::Offline { .. } => Ok(false),
            Self::Online(source) => source.poll(),
        }
    }

    /// Online, re-reads status and facts on a connection of their own (see
    /// `OnlineSource::reread_instances`); offline, nothing: there is no status.
    pub fn reread_instances(&self) {
        if let Self::Online(source) = self {
            source.reread_instances();
        }
    }

    /// A handle a background thread reads material through.
    pub fn material_reader(&self) -> MaterialReader {
        match self {
            Self::Offline { source, .. } => MaterialReader::Offline(source.root.clone()),
            Self::Online(source) => source.material_reader(),
        }
    }
}

/// The Runtime a state root names: the pid and owner epoch from its own
/// `runtime-info.json`, as one fresh connect learned them, after the client's
/// owner-epoch check on connect; or, for the guard of a console in root mode
/// (`guard_connections`), as the file states them before anything connects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFacts {
    pub pid: u32,
    pub owner_epoch: String,
}

impl RuntimeFacts {
    fn of(info: &RuntimeInfo) -> Self {
        Self { pid: info.pid(), owner_epoch: code(&info.owner_epoch()) }
    }
}

/// A client operation that did not succeed: the client's own error code and
/// operation, and, when the Runtime answered with a refusal, that refusal's
/// code verbatim, with the host failure behind it when the refusal names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientFailure {
    pub code: &'static str,
    pub operation: &'static str,
    pub runtime_code: Option<String>,
    /// The host's own code and operation (`host_code`, `host_operation`).
    pub host: Option<(String, String)>,
}

impl From<RuntimeClientError> for ClientFailure {
    fn from(error: RuntimeClientError) -> Self {
        Self {
            code: error.code().spelling(),
            operation: error.operation().spelling(),
            runtime_code: error.projection().map(|projection| code(&projection.code)),
            host: error
                .host_failure()
                .map(|(host_code, operation)| (host_code.to_string(), operation.to_string())),
        }
    }
}

/// One connect, nothing else: the launcher's "is a Runtime running here"
/// question, answered by the client's own discovery and owner-epoch check. In
/// root mode a Runtime not taken for the installation folder's is not connected
/// to, and answers with the console's own code (`runtime_connection`).
pub fn probe_runtime(state_root: &Path) -> Result<RuntimeFacts, ClientFailure> {
    let client = OnlineSource::connect(state_root)?;
    Ok(RuntimeFacts::of(client.runtime_info()))
}

/// Workflow #512: the first `runtime-client` revision whose event query takes a policy task
/// prefix. A Runtime that declares less cannot decode such a query and ends the connection
/// without a receipt (Runtime 0bd80623 `contracts/component-interfaces.md:181`).
pub const POLICY_TASK_PREFIX_REVISION: u64 = 20;

/// Workflow #392: the first `runtime-client` revision whose event page carries each effect intent's
/// input sampling evidence when asked (`RuntimeEventQueryPageRequest::with_sampling`). A Runtime
/// that declares less cannot decode a page request that names it and ends the connection (Runtime
/// v0.12.137 `crates/actingcommand-contract/src/runtime.rs:3778-3785`).
pub const SAMPLING_REVISION: u64 = 22;

/// Whether the pages asked of the Runtime may ask for the sampling evidence: its build manifest
/// declares `SAMPLING_REVISION` or later. Why not, when the manifest cannot be read
/// (`runtime_client_revision`).
pub fn asks_sampling() -> Result<bool, String> {
    runtime_client_revision().map(|revision| revision >= SAMPLING_REVISION)
}

/// #524 510b (LIFECYCLE-PHASE): the first `runtime-client` revision whose event page carries each
/// runtime lifecycle record's phase when asked (`RuntimeEventQueryPageRequest::with_lifecycle_phase`).
/// A Runtime that declares less cannot decode a page request that names it and ends the
/// connection (Runtime 890141d9 `crates/actingcommand-contract/src/runtime.rs:3813-3820`).
pub const LIFECYCLE_PHASE_REVISION: u64 = 26;

/// Whether the pages asked of the Runtime may ask for the lifecycle records' phases: its build
/// manifest declares `LIFECYCLE_PHASE_REVISION` or later. Why not, when the manifest cannot be
/// read (`runtime_client_revision`).
pub fn asks_lifecycle_phase() -> Result<bool, String> {
    runtime_client_revision().map(|revision| revision >= LIFECYCLE_PHASE_REVISION)
}

/// #524 510b (FACT-PREFIX): the first `runtime-client` revision whose runtime fact read keeps the
/// records of the key prefixes asked before it measures its answer, so a store whose whole image
/// is over one frame answers them. A Runtime that declares less passes over the member and
/// answers the whole store, which the client refuses as an unexpected answer (Runtime 5db455cd
/// `crates/runtime-client/src/client.rs:1261-1295`).
pub const FACT_PREFIX_REVISION: u64 = 27;

/// Whether the Runtime's facts may be read by key prefixes: its build manifest declares
/// `FACT_PREFIX_REVISION` or later. Why not, when the manifest cannot be read.
pub fn asks_fact_prefixes() -> Result<bool, String> {
    runtime_client_revision().map(|revision| revision >= FACT_PREFIX_REVISION)
}

/// #524 510b: the facts the ledger window reads of each instance (`fold_task_facts`): the game,
/// server and page its last task named, and nothing else of a store that may be over a frame.
const TASK_FACT_KEYS: [&str; 3] = ["task.game", "task.server", "task.page"];

/// The folder of the Runtime's programs this run starts and asks, the one its `actingd.exe` sits
/// in as the console resolved it at the start (`name_runtime_programs`), where the installer lays
/// the Runtime's build manifest beside the programs: a single-location root's `runtime\`, or, with
/// acui.toml's paths, the folder its `actingd_exe` names. The state root is not it: a configuration
/// may put the state root on another folder or drive than the programs.
static RUNTIME_PROGRAMS: OnceLock<PathBuf> = OnceLock::new();

/// Names the folder of the Runtime's programs for the whole run (`RUNTIME_PROGRAMS`); false when
/// one was named already, which then stays.
pub fn name_runtime_programs(folder: PathBuf) -> bool {
    RUNTIME_PROGRAMS.set(folder).is_ok()
}

/// The highest `runtime-client` revision the Runtime declares (`declared_revision`).
pub fn runtime_client_revision() -> Result<u64, String> {
    declared_revision("runtime-client")
}

/// Workflow #526: the highest `actingd-config` revision the Runtime declares
/// (`declared_revision`): which values of a setting it takes.
pub fn actingd_config_revision() -> Result<u64, String> {
    declared_revision("actingd-config")
}

/// The highest revision of `interface` the Runtime declares, by the `BUILD-MANIFEST.json` beside
/// its programs (`RUNTIME_PROGRAMS`, `declared_max`). Why not, with the file, when this run named
/// no such folder, or the file cannot be read, does not parse or declares none.
fn declared_revision(interface: &str) -> Result<u64, String> {
    let folder = RUNTIME_PROGRAMS.get().ok_or_else(|| {
        "this run names no folder of the Runtime's programs (no actingd_exe), so no build manifest is read"
            .to_owned()
    })?;
    let path = folder.join("BUILD-MANIFEST.json");
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    declared_max(&bytes, interface).map_err(|why| format!("{}: {why}", path.display()))
}

/// The second number of `interfaces.speaks.<interface>` of the build manifest `bytes`, with or
/// without a byte order mark; why not, when it does not parse or declares none.
fn declared_max(bytes: &[u8], interface: &str) -> Result<u64, String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let manifest: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    manifest
        .pointer(&format!("/interfaces/speaks/{interface}/1"))
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| format!("no interfaces.speaks.{interface}"))
}

/// What the guard of a console in root mode (`guard_connections`) says of the Runtime a
/// state root names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// It is the installation folder's: it is connected to as ever.
    Admitted,
    /// It is not the installation folder's, or cannot be told to be: nothing is connected to
    /// it, to read or to ask (`CONSOLE_RUNTIME_NOT_THIS_ROOT`).
    NotThisRoot,
    /// The process its `runtime-info.json` names is gone: no Runtime runs there, and nothing is
    /// connected to the address the file names (`CONSOLE_RUNTIME_GONE`).
    Gone,
}

/// The check every connection to a Runtime passes before it is made, set once at the start by
/// a console that belongs to an installation folder (`guard_connections`): given the Runtime
/// the state root's `runtime-info.json` names, read from the file alone, whether it may be
/// connected to at all. No other console sets one, and its connections go to whatever Runtime
/// its state root names, as ever.
type ConnectionGuard = Box<dyn Fn(&RuntimeFacts) -> Admission + Send + Sync>;

static CONNECTION_GUARD: OnceLock<ConnectionGuard> = OnceLock::new();

/// Sets the check of `CONNECTION_GUARD`, for the whole run; false when one was set already,
/// which then stays.
pub fn guard_connections(
    guard: impl Fn(&RuntimeFacts) -> Admission + Send + Sync + 'static,
) -> bool {
    CONNECTION_GUARD.set(Box::new(guard)).is_ok()
}

/// Why no connection was made: the client's failure, or, in root mode, the guard
/// (`guard_connections`) keeping the console from the Runtime the state root names, before
/// anything was connected. The client's failures of a request on a connection made come back
/// as `Failed` too, where a read hands them on with these.
pub(crate) enum NoConnection {
    Failed(RuntimeClientError),
    NotThisRoot,
    Gone,
}

impl NoConnection {
    /// The console's own code of a Runtime the guard kept the console from; `None` for the
    /// client's failure, which carries its own.
    fn console_code(&self) -> Option<&'static str> {
        match self {
            Self::Failed(_) => None,
            Self::NotThisRoot => Some(CONSOLE_RUNTIME_NOT_THIS_ROOT),
            Self::Gone => Some(CONSOLE_RUNTIME_GONE),
        }
    }
}

impl From<RuntimeClientError> for NoConnection {
    fn from(error: RuntimeClientError) -> Self {
        Self::Failed(error)
    }
}

impl fmt::Display for NoConnection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) => write!(formatter, "{error}"),
            Self::NotThisRoot => formatter.write_str(CONSOLE_RUNTIME_NOT_THIS_ROOT),
            Self::Gone => formatter.write_str(CONSOLE_RUNTIME_GONE),
        }
    }
}

impl From<NoConnection> for ClientFailure {
    /// A Runtime the guard kept the console from is the console's own code, at the client's
    /// connect operation.
    fn from(not: NoConnection) -> Self {
        let code = match not {
            NoConnection::Failed(error) => return Self::from(error),
            NoConnection::NotThisRoot => CONSOLE_RUNTIME_NOT_THIS_ROOT,
            NoConnection::Gone => CONSOLE_RUNTIME_GONE,
        };
        Self { code, operation: CONNECT_RUNTIME, runtime_code: None, host: None }
    }
}

/// A connect of the online read face that failed, as the face's error: with the console's own
/// code beneath the text when the guard kept the console from the Runtime (`console_code`).
fn online_unavailable(not: &NoConnection) -> anyhow::Error {
    let text = format!("在线读面不可用 / online source unavailable: {not}");
    match not.console_code() {
        Some(code) => anyhow::Error::new(ConsoleCode(code)).context(text),
        None => anyhow!(text),
    }
}

/// The client's own bound on `runtime-info.json`, which it reads whole before it connects.
const MAX_RUNTIME_INFO_BYTES: u64 = 64 * 1024;

/// The one way any connection to a Runtime is made — a read's (the workbench's lanes, the
/// picture's, the ledger window's main, page and material connections, the launcher's probe)
/// and a person's (a launcher press, a shutdown request, a pause or a resume, a change of
/// settings, a device's operation, a refresh of the picture, a task's switch or close, a
/// run's stop, a discovery) alike.
///
/// Without a guard, `config` connected, as ever. In root mode (`guard_connections`) the guard
/// is asked first, of the Runtime the state root's `runtime-info.json` names, read as the
/// client reads it (`stated_runtime`), and nothing is connected unless it is admitted: no
/// handshake, no read, no request. A file that does not read so is left to the client, whose
/// own discovery fails on it before it connects. The client reads the file again itself:
/// should it name another Runtime by then, the guard is asked of that one too, and a refused
/// connection is let go before anything is sent on it.
pub(crate) fn runtime_connection(
    config: RuntimeClientConfig,
) -> Result<RuntimeClient, NoConnection> {
    let Some(guard) = CONNECTION_GUARD.get() else {
        return RuntimeClient::connect(config).map_err(NoConnection::Failed);
    };
    let stated = stated_runtime(config.state_root());
    if let Some(stated) = &stated {
        admitted(guard(stated))?;
    }
    let client = RuntimeClient::connect(config).map_err(NoConnection::Failed)?;
    let reached = RuntimeFacts::of(client.runtime_info());
    if stated.as_ref() != Some(&reached) {
        admitted(guard(&reached))?;
    }
    Ok(client)
}

/// Whether a tool this console runs that connects to the Runtime by itself (the Runtime's
/// `actingctl watchdog status`, which asks a Runtime it finds for its health) may be run on
/// `state_root`: not, in root mode, while the Runtime its `runtime-info.json` names is one the
/// guard keeps the console from (`Admission::NotThisRoot`). Without a guard, without a file that
/// reads, and for a Runtime whose process is gone, it may: there is nothing there the console
/// would keep itself from.
pub fn tool_may_connect(state_root: &Path) -> bool {
    let Some(guard) = CONNECTION_GUARD.get() else {
        return true;
    };
    match stated_runtime(state_root) {
        Some(stated) => guard(&stated) != Admission::NotThisRoot,
        None => true,
    }
}

/// `Ok` for a Runtime the guard admitted; else why nothing is connected.
fn admitted(admission: Admission) -> Result<(), NoConnection> {
    match admission {
        Admission::Admitted => Ok(()),
        Admission::NotThisRoot => Err(NoConnection::NotThisRoot),
        Admission::Gone => Err(NoConnection::Gone),
    }
}

/// The Runtime `state_root`'s `runtime-info.json` names, read from the file alone as the
/// client reads it before it connects: a file of at most `MAX_RUNTIME_INFO_BYTES`, in the
/// contract's own shape, passing its own checks. `None` when it is not there or does not read
/// so.
fn stated_runtime(state_root: &Path) -> Option<RuntimeFacts> {
    let path = state_root.join(RUNTIME_INFO_FILE);
    let metadata = std::fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_RUNTIME_INFO_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let info = serde_json::from_slice::<RuntimeInfo>(&bytes).ok()?;
    info.validate().ok()?;
    Some(RuntimeFacts::of(&info))
}

/// What one `read_instances` found: the instances as the card shows them, and
/// the ledger head a session's pin is taken from.
struct InstancesRead {
    /// The status read's `ledger_committed_head`, else the fact snapshot's
    /// `ledger_position`. Both are the head the Runtime's writer handed its
    /// ledger reader pool, held in memory (runtime-state-observation.md W1-8),
    /// so every page asked at it can be answered there.
    head: Result<u64, HeadUnstated>,
    instances: Result<RuntimeInstances, ClientFailure>,
}

/// Why no ledger head could be taken: neither the status read nor the fact
/// snapshot stated one. Both reads' errors, as they read; with the console's
/// own `CONSOLE_RUNTIME_OWNER_CHANGED` when either reached a Runtime of
/// another owner epoch.
struct HeadUnstated {
    text: String,
    code: Option<&'static str>,
}

impl HeadUnstated {
    /// As a read's error shows it: `prefix`, then both reasons. The console's
    /// own code goes beneath the text, for `console_code`.
    fn into_error(self, prefix: &str) -> anyhow::Error {
        let text = format!("{prefix}账本头读不出 / ledger head unstated: {}", self.text);
        match self.code {
            Some(code) => anyhow::Error::new(ConsoleCode(code)).context(text),
            None => anyhow!(text),
        }
    }
}

/// A read on the main connection that failed: as the card shows it, and as the
/// client's error, or the rebuild's, says it.
type MainFailed = (ClientFailure, String);

/// One status read, then one fact snapshot, on the session's main connection,
/// rebuilt first when an earlier exchange latched it — before the fact snapshot
/// too, when the status read latched it. Neither appends a ledger record
/// (Runtime contracts/runtime-state-observation.md, AO-4q), and neither is a
/// page. The fact snapshot is read whatever became of the status: it brings
/// the task facts, and its position is the head when the status states none.
/// Either failing fails the instances with its own error; a status without its
/// source is the console's own `CONSOLE_STATUS_SOURCE_MISSING`, since the card
/// would otherwise state a position the Runtime did not give. Only the three
/// `task.` keys are taken.
fn read_instances(main: &Rebuilding, root: &Path, fact_prefixes: bool) -> InstancesRead {
    let rebuild = |reason: RebuildFailed| -> MainFailed {
        let text = reason.to_string();
        (reason.into_failure(), text)
    };
    let failed = |error: RuntimeClientError| -> MainFailed {
        let text = error.to_string();
        (main.failure(error), text)
    };
    let status = main
        .client(root)
        .map_err(rebuild)
        .and_then(|client| client.status().map_err(failed))
        .and_then(|status| {
            let head = status.source().map(|source| source.ledger_committed_head);
            match head {
                Some(head) => Ok((status, head)),
                None => Err((
                    ClientFailure {
                        code: CONSOLE_STATUS_SOURCE_MISSING,
                        operation: "runtime_status",
                        runtime_code: None,
                        host: None,
                    },
                    CONSOLE_STATUS_SOURCE_MISSING.to_owned(),
                )),
            }
        });
    let snapshot = main
        .client(root)
        .map_err(rebuild)
        .and_then(|client| {
            client
                .runtime_fact_snapshot_kept(&TASK_FACT_KEYS, fact_prefixes)
                .map(|read| read.snapshot)
                .map_err(failed)
        });
    let owner_changed = |failure: &ClientFailure| failure.code == CONSOLE_RUNTIME_OWNER_CHANGED;
    let head = match (&status, &snapshot) {
        (Ok((_, head)), _) => Ok(*head),
        (Err(_), Ok(snapshot)) => Ok(snapshot.ledger_position),
        (Err((status_failure, status_text)), Err((facts_failure, facts_text))) => {
            Err(HeadUnstated {
                text: format!(
                    "状态读取 / status: {status_text}；事实快照 / fact snapshot: {facts_text}"
                ),
                code: (owner_changed(status_failure) || owner_changed(facts_failure))
                    .then_some(CONSOLE_RUNTIME_OWNER_CHANGED),
            })
        }
    };
    let (status, status_sequence, snapshot) = match (status, snapshot) {
        (Ok((status, status_sequence)), Ok(snapshot)) => (status, status_sequence, snapshot),
        (Err((failure, _)), _) | (Ok(_), Err((failure, _))) => {
            return InstancesRead { head, instances: Err(failure) }
        }
    };
    // Every pause names the owner epoch of this one status read, with its own
    // scope's revision, so a resume of it lifts only what this read saw.
    let owner_epoch = status.owner_epoch();
    let global_pause = status.scheduling_pause().map(|pause| global_pause_fact(pause, owner_epoch));
    let mut instances: Vec<RuntimeInstance> = status
        .instances()
        .iter()
        .map(|instance| RuntimeInstance {
            instance_id: code(&instance.instance_id()),
            status: Some(RuntimeInstanceLive {
                id: instance.instance_id(),
                alias: instance.instance_alias().to_string(),
                adb_port: instance.adb_port(),
                lease_active: instance.lease_active(),
                takeover_cooldown_active: instance.takeover_cooldown_active(),
                queued_request_count: instance.queued_request_count(),
                pause: instance
                    .pause()
                    .map(|pause| instance_pause_fact(instance.instance_alias(), pause, owner_epoch)),
            }),
            game: None,
            server: None,
            page: None,
        })
        .collect();
    fold_task_facts(&snapshot.records, &mut instances);
    InstancesRead {
        head,
        instances: Ok(RuntimeInstances {
            status_sequence,
            facts_position: snapshot.ledger_position,
            global_pause,
            instances,
        }),
    }
}

/// The global pause one status read reported, naming that read's owner epoch. It has no stage,
/// and gains neither mode nor what is in its way (`contracts/scheduling-pause.md` 823 at
/// 945727d4).
fn global_pause_fact(pause: &SchedulingPauseState, owner_epoch: OwnerEpoch) -> PauseFact {
    PauseFact {
        reason: pause.pause_reason.as_str().to_owned(),
        revision: pause.revision,
        since_unix_ms: pause.since_unix_ms,
        stage: None,
        mode: None,
        in_the_way: Vec::new(),
        target: PauseTarget {
            scope: SchedulingPauseScope::Global,
            expected: SchedulingPauseExpectation { owner_epoch, revision: pause.revision },
        },
    }
}

/// The pause of the instance `alias` one status read reported, naming that
/// read's owner epoch, with its mode and what its latest check read in its way
/// as the status answers them: from the pause table's copy, no check of its
/// own (runtime-host `host/read_events.rs` 588-591, `host/policy_dispatch.rs`
/// 1104-1124, `answered_instance_state`, at 945727d4). The words come in the
/// order the status gives them; an absent member is an empty list or `None`.
fn instance_pause_fact(
    alias: &str,
    pause: &InstancePauseState,
    owner_epoch: OwnerEpoch,
) -> PauseFact {
    PauseFact {
        reason: pause.pause_reason.as_str().to_owned(),
        revision: pause.revision,
        since_unix_ms: pause.since_unix_ms,
        stage: Some(pause_stage(pause.stage)),
        mode: pause.pause_mode.map(pause_mode),
        in_the_way: pause.in_the_way.iter().copied().map(Obstacle::of).collect(),
        target: PauseTarget {
            scope: SchedulingPauseScope::Instance { instance_alias: alias.to_string() },
            expected: SchedulingPauseExpectation { owner_epoch, revision: pause.revision },
        },
    }
}

/// Folds a snapshot's instance-scoped `task.game` / `task.server` / `task.page`
/// records into `instances`, adding a row with `status: None` for an id not
/// there yet. The task keys are strings by contract; any other value is shown
/// as the wire states it, never dropped.
fn fold_task_facts(records: &[RuntimeFactRecord], instances: &mut Vec<RuntimeInstance>) {
    for record in records {
        let RuntimeFactScope::Instance { instance_id } = &record.scope else {
            continue;
        };
        if !matches!(record.key.as_str(), "task.game" | "task.server" | "task.page") {
            continue;
        }
        let id = code(instance_id);
        let index = match instances.iter().position(|instance| instance.instance_id == id) {
            Some(index) => index,
            None => {
                instances.push(RuntimeInstance {
                    instance_id: id,
                    status: None,
                    game: None,
                    server: None,
                    page: None,
                });
                instances.len() - 1
            }
        };
        let text = match &record.value {
            FactValue::String(text) => text.clone(),
            other => code(other),
        };
        let instance = &mut instances[index];
        match record.key.as_str() {
            "task.game" => instance.game = Some(text),
            "task.server" => instance.server = Some(text),
            _ => instance.page = Some(text),
        }
    }
}

/// One instance discovery query as the Runtime answered it: the provider's
/// version, the ledger's committed head when the Runtime sampled the answer
/// (`ledger_committed_head`), and every instance the provider reported, in
/// index order.
#[derive(Debug, Clone)]
pub struct Discovery {
    pub provider_version: String,
    pub sequence: u64,
    pub instances: Vec<DiscoveredInstance>,
}

/// One reported instance. `bound_alias` is the registered instance the
/// Runtime has bound to it, if any.
#[derive(Debug, Clone)]
pub struct DiscoveredInstance {
    pub index: u16,
    pub name: String,
    pub adb_host: Option<String>,
    pub adb_port: Option<u16>,
    pub running: bool,
    pub bound_alias: Option<String>,
    pub android_version: Option<String>,
}

/// Asks the running Runtime to re-run its provider's instance discovery: one
/// fresh person's connection (see `OnlineSource::connect_as_person`), one
/// `discover_instances()`. It binds nothing and touches no device; an answered
/// query appends no ledger record (AO-4q). A refusal carries the Runtime's
/// code and, when the provider's tool failed, the host failure.
pub fn discover_instances(state_root: &Path) -> Result<Discovery, ClientFailure> {
    let client = OnlineSource::connect_as_person(state_root)?;
    let discovery = client.discover_instances()?;
    let instances = discovery
        .instances()
        .iter()
        .map(|instance| DiscoveredInstance {
            index: instance.instance_index,
            name: instance.instance_name.clone(),
            adb_host: instance.adb_host.clone(),
            adb_port: instance.adb_port,
            running: instance.running,
            bound_alias: instance.bound_alias.clone(),
            android_version: instance.android_version.clone(),
        })
        .collect();
    Ok(Discovery {
        provider_version: discovery.provider_version().to_string(),
        sequence: discovery.source().ledger_committed_head,
        instances,
    })
}

/// What an accepted shutdown request came back with.
#[derive(Debug, Clone)]
pub struct ShutdownAccepted {
    /// The receipt's state, as the contract spells it.
    pub receipt_state: String,
    pub request_id: String,
    /// The ledger position of the console's own `client_action` record,
    /// committed before the shutdown request was sent.
    pub action_sequence: u64,
}

/// One press of request shutdown: the shutdown requests it sent, 0 when it
/// failed before the first, and how the last one was answered.
pub struct ShutdownOutcome {
    pub attempts: u32,
    pub result: Result<ShutdownAccepted, ClientFailure>,
}

/// Shutdown requests one press sends at most. The Runtime refuses one as
/// `runtime_busy` while another request still holds its lifecycle admission,
/// as one briefly does after its reply; each refusal is its own ledgered request.
/// It is also refused as busy while a lease is active or requests are queued,
/// which these retries will not outlast. The defaults of `shutdown_busy_tries` and
/// `shutdown_busy_wait_ms` of the settings file (`acui_model::tuning`), which a press goes by.
pub const SHUTDOWN_ATTEMPTS: u32 = acui_model::tuning::DEFAULT.shutdown_busy_tries();

/// Asks the running Runtime to shut down, through the typed client only: the
/// console's button press recorded once, first (see `record_press`), then
/// `request_shutdown` to the owner frozen at connect time, on that same
/// interaction, sent again `shutdown_busy_wait_ms` later (a second) while it is refused as
/// `runtime_busy`, `retrying` told each new attempt's number first. Any other
/// refusal or error, or the last busy refusal, comes back as a
/// [`ClientFailure`] with the Runtime's code. Nothing here kills the Runtime or
/// waits for it to stop.
pub fn request_shutdown(state_root: &Path, mut retrying: impl FnMut(u32)) -> ShutdownOutcome {
    let (interaction, action_sequence) =
        match record_press(state_root, "request_shutdown", None) {
            Ok(recorded) => recorded,
            Err(failure) => return ShutdownOutcome { attempts: 0, result: Err(failure) },
        };
    let tuned = acui_model::tuning::get();
    let mut attempts = 1;
    let result = loop {
        let error = match interaction.request_shutdown() {
            Ok(receipt) => {
                break Ok(ShutdownAccepted {
                    receipt_state: code(&receipt.state()),
                    request_id: code(&receipt.request_id()),
                    action_sequence,
                })
            }
            Err(error) => error,
        };
        // A fatal failure latched this person's connection, and one whose
        // receipt did not come back leaves the request unconfirmed: neither is
        // sent again (R-0c). The press's last probe reads the Runtime on a fresh
        // connection.
        let fatal = error.is_fatal();
        let failure = ClientFailure::from(error);
        let busy = failure.runtime_code.as_deref() == Some("runtime_busy");
        if fatal || !busy || attempts >= tuned.shutdown_busy_tries() {
            break Err(failure);
        }
        attempts += 1;
        retrying(attempts);
        std::thread::sleep(tuned.shutdown_busy_wait());
    };
    ShutdownOutcome { attempts, result }
}

/// Records the launcher's start press, once the Runtime it started, or found
/// already running, takes a connection. Before that there is no Runtime to
/// record it, so a start that never got ready records nothing. Whether a
/// process was launched is an outcome the ledger states on its own, not a
/// value of the press; a press that found the Runtime running is its own control.
pub fn record_start(
    state_root: &Path,
    spawned: bool,
    owner: &RuntimeFacts,
) -> Result<u64, ClientFailure> {
    let control_id = if spawned { "launcher.start" } else { "launcher.start.skipped_running" };
    let (_, sequence) = record_press(state_root, control_id, Some(owner))?;
    Ok(sequence)
}

/// One fresh person's connection, one interaction on it, and one launcher
/// press recorded there as a value-less button client action whose receipt
/// must carry a terminal event: a press is a person's act, so the record says
/// actor `user`, source `ui`. Gives back the interaction, on which a shutdown
/// request goes out as the same person, and the record's ledger position. A
/// record the contract refuses to build fails with the contract's own code; a
/// receipt without its terminal event is the console's own
/// `CONSOLE_CLIENT_ACTION_TERMINAL_MISSING`.
fn record_press(
    state_root: &Path,
    control_id: &str,
    expected: Option<&RuntimeFacts>,
) -> Result<(RuntimeClient, u64), ClientFailure> {
    let client = OnlineSource::connect_as_person(state_root)?;
    // The installation may have changed hands between the readiness probe and this press.
    if expected.is_some_and(|owner| *owner != RuntimeFacts::of(client.runtime_info())) {
        return Err(RebuildFailed::OwnerEpochChanged.into_failure());
    }
    let interaction = client.begin_interaction()?;
    let action =
        ClientActionRecord::new("acui.launcher", control_id, ClientActionKind::Button, None, None)
            .map_err(|error| ClientFailure {
                code: error.code().spelling(),
                operation: "record_client_action",
                runtime_code: None,
                host: None,
            })?;
    let recorded = interaction.record_client_action_receipt(action)?;
    let sequence = recorded
        .terminal()
        .ok_or(ClientFailure {
            code: CONSOLE_CLIENT_ACTION_TERMINAL_MISSING,
            operation: "record_client_action",
            runtime_code: None,
            host: None,
        })?
        .sequence;
    Ok((interaction, sequence))
}

/// The client's own spellings (`ContractLocation::ResumeScheduling`,
/// `ClientCode`): the resume's operation, the answer of a Runtime that does not
/// know the condition and lifted nothing, and a result the client should never
/// give back.
const RESUME_SCHEDULING: &str = "resume_scheduling";
const RUNTIME_OPERATION_UNSUPPORTED: &str = "runtime_operation_unsupported";
const RUNTIME_RESULT_UNEXPECTED: &str = "runtime_result_unexpected";

/// What became of one person's conditional resume (`resume_paused`).
#[derive(Debug, Clone)]
pub enum ResumeOutcome {
    /// The pause is lifted: its scope's revision after the lift; the cause its
    /// completed receipt carries under its success code, if any, which says why
    /// no reconnect ran ([`ResumeCause`]); and, for an instance, its self-check's
    /// `failure_code`, which never rolls the resume back: the code of a reconnect
    /// that failed, or one that says why none ran. What the two say of the
    /// device together is [`resumed_device`]'s.
    Resumed { revision: u64, cause: Option<ResumeCause>, device_failure: Option<String> },
    /// The Runtime answered and the resume did not succeed: its refusal, in
    /// `runtime_code`; or the client's own `runtime_operation_unsupported`,
    /// from a Runtime that does not know the condition and lifted nothing.
    Refused(ClientFailure),
    /// No connection: nothing was sent.
    NotSent(ClientFailure),
    /// Sent, and nothing says what became of it: a receipt that timed out, a
    /// connection that ended before it, the client's
    /// `runtime_scheduling_resume_unconfirmed`. It is not sent again.
    Unconfirmed(ClientFailure),
}

/// One person's resume of the one pause `target` names: a fresh person's
/// connection (see `OnlineSource::connect_as_person`), one `ResumeScheduling`
/// with its expectation on it, so the Runtime lifts that pause and no other
/// (Workflow #338 R4), and the connection let go. Sent once, whatever comes
/// back, and never as an unconditional resume; what to show after it is a
/// status read on another connection (`OnlineSource::reread_instances`).
///
/// Sent with the receipt's outcome kept (`resume_scheduling_expected_as`,
/// runtime-client `client.rs` 1968-2025 at 1067dfaf, #480 PG-2d), whose cause
/// says why no reconnect ran (`resume_cause`). It is the same request, the
/// same wait and the same failures as `resume_scheduling_expected`, which lets
/// that outcome go (1959-1966): a connection that ended before the receipt is
/// still reconnected and the `Status` read, and answers
/// `runtime_operation_unsupported` while the scope still stands at the expected
/// revision, `runtime_scheduling_resume_unconfirmed` otherwise (1987-2022).
pub fn resume_paused(state_root: &Path, target: &PauseTarget) -> ResumeOutcome {
    let client = match OnlineSource::connect_as_person(state_root) {
        Ok(client) => client,
        Err(error) => return ResumeOutcome::NotSent(ClientFailure::from(error)),
    };
    match client.resume_scheduling_expected_as(target.scope.clone(), target.expected) {
        Ok(answer) => match answer.result {
            RuntimeResult::SchedulingResumed { revision, selfcheck, .. } => {
                ResumeOutcome::Resumed {
                    revision,
                    cause: resume_cause(&answer.outcome),
                    device_failure: selfcheck.and_then(|check| check.failure_code),
                }
            }
            // The client checks the result itself and gives back no other.
            _ => ResumeOutcome::Unconfirmed(ClientFailure {
                code: RUNTIME_RESULT_UNEXPECTED,
                operation: RESUME_SCHEDULING,
                runtime_code: None,
                host: None,
            }),
        },
        Err(error) => {
            let failure = ClientFailure::from(error);
            if failure.runtime_code.is_some() || failure.code == RUNTIME_OPERATION_UNSUPPORTED {
                ResumeOutcome::Refused(failure)
            } else {
                ResumeOutcome::Unconfirmed(failure)
            }
        }
    }
}

/// The cause a completed instance resume's receipt carries under its success code (`caused_by`;
/// `RuntimeReceipt::scheduling_resumed`, contract `runtime.rs` 6167-6192 at 1067dfaf): why the
/// Runtime ran no reconnect, each informing (#480 PG-2d, Runtime 0.12.74;
/// `contracts/scheduling-pause.md` 541-573, 592-599). A global resume carries none, and neither does
/// one that reconnected, one held again by a first start's pause or one whose device a player holds
/// (runtime-host `host/policy_dispatch.rs` 5090-5099, 5173-5188, 5207-5224).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeCause {
    /// `scheduling_resume_without_reconnect` (since Runtime 0.12.73, #480 PG-2c): a person's pause
    /// was lifted while it still drained or handed its device back, on an instance not fenced, its
    /// hand-back's close not begun: nothing reconnected and the device's session was never closed,
    /// and what still used the instance goes on (5105-5123, 5264-5351).
    WithoutReconnect,
    /// `scheduling_resume_without_backend` (Workflow #479 F-2, Runtime 0.12.74): the instance is an
    /// iOS handset, whose device system has no backend in this Runtime, so the lift connected
    /// nothing, a person's resume or a tool's, fenced or not; a fenced one stays fenced (5124-5137,
    /// 5353-5431; `contracts/device-binding.md` 528-549, `contracts/scheduling-pause.md` 567-571).
    WithoutBackend,
    /// `scheduling_resume_reconnect_deferred` (RESUME-DEFER, Runtime 0.12.164): another
    /// application of the same device held it when the resume came, so the pause was lifted and
    /// the reconnect waits on a claim of the Runtime's own until the device is free, before the
    /// application's startup package and dispatch (runtime-host `host/policy_dispatch.rs`
    /// 6215-6243 at 04b2c8ce). No failure: its self-check has both sides `ok: false` with no code.
    ReconnectDeferred,
    /// A cause of another code, which this console does not read: kept for the log, and read as
    /// no cause.
    Other(String),
}

impl ResumeCause {
    /// Its code, as the wire spells it: for the log.
    pub fn as_str(&self) -> &str {
        match self {
            Self::WithoutReconnect => RESUME_WITHOUT_RECONNECT,
            Self::WithoutBackend => RESUME_WITHOUT_BACKEND,
            Self::ReconnectDeferred => RESUME_RECONNECT_DEFERRED,
            Self::Other(code) => code,
        }
    }
}

/// The two causes a resume's receipt carries, the host's own spellings, of a crate this one does
/// not use (runtime-host `codes.rs` 1722 and 1681 at 1067dfaf).
const RESUME_WITHOUT_RECONNECT: &str = "scheduling_resume_without_reconnect";
const RESUME_WITHOUT_BACKEND: &str = "scheduling_resume_without_backend";
/// RESUME-DEFER's cause (runtime-host `codes.rs` 2168 at 04b2c8ce).
const RESUME_RECONNECT_DEFERRED: &str = "scheduling_resume_reconnect_deferred";

/// What a completed resume's receipt `outcome` says of it, read as a pause's is
/// (`workbench::pause_answer`): its first cause under the success code, by its code's spelling
/// (the client hands the outcome back unchanged, runtime-client `client.rs` 1928-1945 at
/// 1067dfaf). Neither code carries a value (`contracts/outcome-codes/runtime-host.json`
/// 23886-23899, 24074-24087). No cause: `None`.
fn resume_cause(outcome: &Outcome) -> Option<ResumeCause> {
    let cause = outcome.causes().first()?.outcome();
    Some(match cause.code().as_str() {
        RESUME_WITHOUT_RECONNECT => ResumeCause::WithoutReconnect,
        RESUME_WITHOUT_BACKEND => ResumeCause::WithoutBackend,
        RESUME_RECONNECT_DEFERRED => ResumeCause::ReconnectDeferred,
        other => ResumeCause::Other(other.to_owned()),
    })
}

/// The two codes an instance resume's self-check names that are no failure of a reconnect, the
/// host's own spellings, of a crate this one does not use (runtime-host `codes.rs` 620 and 987,
/// at 1067dfaf).
const DISPATCH_PAUSED_INSTANCE: &str = "dispatch_paused_instance";
const PLAYER_HOLD_ACTIVE: &str = "player_hold_active";
/// The code of a self-check that saw no emulator process, or whose status read failed while the
/// Runtime held the binding pending (runtime-host `codes.rs` 836 and `host/selfcheck_emulator.rs`
/// 330-342 at 3285143f): the instance's emulator is not running, which is no failure of a resume.
const INSTANCE_NOT_RUNNING: &str = "instance_not_running";

/// What an instance resume says of the account's device: by the cause its receipt carries, which
/// says why no reconnect ran and decides when it is one this console reads ([`ResumeCause`]); else
/// by its self-check's `failure_code` (`ResumeOutcome::Resumed`'s `device_failure`), which names
/// more than a reconnect that failed (Runtime 0.12.74; runtime-host `host/policy_dispatch.rs`, at
/// 1067dfaf).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumedDevice<'a> {
    /// No such cause and no code: the reconnect passed.
    Fine,
    /// `scheduling_resume_without_reconnect`: the pause, a person's, was lifted while it still
    /// drained or handed its device back, and nothing reconnected, the device's session never
    /// closed. Its self-check's two sides are `ok: false` with no values and no code: the shape of
    /// no reconnect, not a failure (5310-5336). No failure.
    WithoutReconnect,
    /// `scheduling_resume_without_backend`: an iOS handset, which this Runtime has no backend for:
    /// nothing connected, its self-check of the same shape (5416-5430). No failure.
    WithoutBackend,
    /// `scheduling_resume_reconnect_deferred` (Runtime 0.12.164): another application of the same
    /// device held it, so the reconnect follows once it is free. No failure.
    ReconnectDeferred,
    /// `dispatch_paused_instance` (Workflow #453 S2): the instance was added while the Runtime
    /// was stopped and the pause it starts with (`start_paused`) was not applied yet, so the
    /// lift held it again with `instance.added` instead, at the revision the resume answers,
    /// and nothing reconnected (5151-5188, 5288-5304, 5390-5405): it is still paused.
    HeldAgain,
    /// `player_hold_active`: a player holds the device, so the lift reconnected nothing, which
    /// the contract calls the expected, not a failure (`contracts/scheduling-pause.md` 806-817).
    PlayerHolds,
    /// `instance_not_running`: the self-check saw no emulator running, so nothing connected. The
    /// pause is lifted all the same, and the instance connects when its emulator runs: no failure
    /// of the resume (the owner's ruling of 11-22, on a resume pressed while the emulator was off).
    EmulatorNotRunning,
    /// Any other: the code of the reconnect's failing step.
    ReconnectFailed(&'a str),
}

/// What an instance resume's `cause` and `device_failure`, its self-check's `failure_code`, say of
/// its device ([`ResumedDevice`]). A cause this console does not read (`ResumeCause::Other`) is
/// none.
pub fn resumed_device<'a>(
    cause: Option<&ResumeCause>,
    device_failure: Option<&'a str>,
) -> ResumedDevice<'a> {
    match (cause, device_failure) {
        (Some(ResumeCause::WithoutReconnect), _) => ResumedDevice::WithoutReconnect,
        (Some(ResumeCause::WithoutBackend), _) => ResumedDevice::WithoutBackend,
        (Some(ResumeCause::ReconnectDeferred), _) => ResumedDevice::ReconnectDeferred,
        (_, None) => ResumedDevice::Fine,
        (_, Some(DISPATCH_PAUSED_INSTANCE)) => ResumedDevice::HeldAgain,
        (_, Some(PLAYER_HOLD_ACTIVE)) => ResumedDevice::PlayerHolds,
        (_, Some(INSTANCE_NOT_RUNNING)) => ResumedDevice::EmulatorNotRunning,
        (_, Some(code)) => ResumedDevice::ReconnectFailed(code),
    }
}

/// Where a material read goes. Offline it is the forensic read face over the
/// state root; online it is the Runtime's own typed material read, on the
/// session's material connection, neither the main nor the page connection.
#[derive(Clone)]
pub enum MaterialReader {
    Offline(PathBuf),
    /// The material connection as last rebuilt, with its latch: a read that
    /// fails fatally sets it, so the next handle the session gives out
    /// connects anew (see `Rebuilding`).
    Online { client: RuntimeClient, latched: Arc<AtomicBool> },
    /// The material connection was latched and its rebuild failed: the read
    /// fails with why.
    Unavailable(String),
}

impl MaterialReader {
    /// See [`read_material`]; online, the client's own complete read assembles
    /// the ranges, each verified by the Runtime against the whole committed
    /// material, with the offline result semantics.
    pub fn read(
        &self,
        event: LedgerEventPosition,
        artifact: &ProjectedArtifactReference,
        snapshot_position: u64,
        still_wanted: &dyn Fn() -> bool,
    ) -> Result<Option<MaterialOutcome>> {
        match self {
            Self::Offline(root) => {
                read_material(root, event, artifact, snapshot_position, still_wanted)
            }
            Self::Online { client, latched } => Ok(read_material_online(
                client,
                latched,
                event,
                artifact,
                snapshot_position,
                still_wanted,
            )),
            Self::Unavailable(reason) => {
                if !still_wanted() {
                    return Ok(None);
                }
                Err(anyhow!("Runtime 材料读取失败：{reason}"))
            }
        }
    }
}

/// What one material read produced. `bytes` is present only for a fully
/// verified material; everything else is the read face's own typed outcome.
pub struct MaterialOutcome {
    pub bytes: Option<Vec<u8>>,
    pub state: RuntimeMaterialReadState,
    pub limit: Option<RuntimeMaterialReadLimit>,
    pub eviction: Option<ArtifactEvictionObservation>,
    pub failure: Option<String>,
}

/// Reads one committed material whole: the read face resolves and guards the
/// reference, re-checks it and its retention, and hands bytes back only once
/// the whole object is hash-verified; no prefix is ever exposed.
///
/// `still_wanted` is asked before the read and after it. The read itself
/// cannot be stopped midway, so a read superseded while it ran gives back
/// `None` and its result is dropped.
pub fn read_material(
    state_root: &Path,
    event: LedgerEventPosition,
    artifact: &ProjectedArtifactReference,
    snapshot_position: u64,
    still_wanted: &dyn Fn() -> bool,
) -> Result<Option<MaterialOutcome>> {
    if !still_wanted() {
        return Ok(None);
    }
    let selection = LedgerArtifactSelection {
        event,
        artifact_id: artifact.artifact_id,
        snapshot_position,
        sha256: artifact.sha256.clone(),
        byte_count: artifact.byte_count,
        run_id: artifact.run_id,
        frame_id: artifact.frame_id,
        request_id: None,
        correlation_id: artifact.correlation_id,
    };
    let result = actingcommand_ledger_forensics::read_material_complete(
        state_root,
        selection,
        MAX_FRAME_BYTES as usize,
        Instant::now() + acui_model::tuning::get().frame_read(),
    );
    if !still_wanted() {
        return Ok(None);
    }
    Ok(Some(match result {
        ForensicMaterialCompleteResult::Verified { bytes, .. } => MaterialOutcome {
            bytes: Some(bytes),
            state: RuntimeMaterialReadState::Verified,
            limit: None,
            eviction: None,
            failure: None,
        },
        // A retention limit carries no failure record; any other limit does,
        // or at least the read face's own error.
        ForensicMaterialCompleteResult::NotProvided { source, limit, failure, error } => {
            MaterialOutcome {
                bytes: None,
                state: RuntimeMaterialReadState::NotProvided,
                limit: Some(limit),
                eviction: source.and_then(|source| source.eviction),
                failure: failure
                    .map(|failure| failure.code)
                    .or_else(|| error.map(|error| error.code().to_string())),
            }
        }
        ForensicMaterialCompleteResult::Failed { source, state, failure, .. } => MaterialOutcome {
            bytes: None,
            state,
            limit: None,
            eviction: source.and_then(|source| source.eviction),
            failure: Some(failure.code),
        },
    }))
}

/// The online counterpart of [`read_material`]: `RuntimeClient::read_material_complete`
/// on the session's material connection, under the same byte cap and deadline. The
/// client asks `still_wanted` between ranges and drops an unfinished assembly
/// itself; a read stopped that way is superseded, and nothing is shown. A client error is kept whole (code, operation,
/// the Runtime's refusal and host failure), not reduced to its code.
fn read_material_online(
    client: &RuntimeClient,
    latched: &AtomicBool,
    event: LedgerEventPosition,
    artifact: &ProjectedArtifactReference,
    snapshot_position: u64,
    still_wanted: &dyn Fn() -> bool,
) -> Option<MaterialOutcome> {
    if !still_wanted() {
        return None;
    }
    let selection = RuntimeMaterialSelection {
        event,
        artifact_id: artifact.artifact_id,
        snapshot_position,
        sha256: artifact.sha256.clone(),
        byte_count: artifact.byte_count,
        run_id: artifact.run_id,
        frame_id: artifact.frame_id,
        request_id: None,
        correlation_id: artifact.correlation_id,
    };
    let result = client.read_material_complete(
        selection,
        MAX_FRAME_BYTES as usize,
        Instant::now() + acui_model::tuning::get().frame_read(),
        still_wanted,
    );
    // A fatal client error latched the material connection this clone shares;
    // the next handle the session gives out connects anew (see `Rebuilding`).
    // Marked even for a read no longer wanted.
    let fatal = match &result {
        RuntimeMaterialCompleteResult::NotProvided { error: Some(error), .. }
        | RuntimeMaterialCompleteResult::Failed { error, .. } => error.is_fatal(),
        _ => false,
    };
    if fatal {
        latched.store(true, Ordering::SeqCst);
    }
    if !still_wanted() {
        return None;
    }
    Some(match result {
        RuntimeMaterialCompleteResult::Verified { bytes, .. } => MaterialOutcome {
            bytes: Some(bytes),
            state: RuntimeMaterialReadState::Verified,
            limit: None,
            eviction: None,
            failure: None,
        },
        RuntimeMaterialCompleteResult::NotProvided { source, limit, failure, error } => {
            MaterialOutcome {
                bytes: None,
                state: RuntimeMaterialReadState::NotProvided,
                limit: Some(limit),
                eviction: source.and_then(|source| source.eviction),
                failure: match (failure, error) {
                    (Some(failure), Some(error)) => Some(format!("{} · {error}", failure.code)),
                    (Some(failure), None) => Some(failure.code),
                    (None, error) => error.map(|error| error.to_string()),
                },
            }
        }
        RuntimeMaterialCompleteResult::Failed { source, state, failure, error } => {
            MaterialOutcome {
                bytes: None,
                state,
                limit: None,
                eviction: source.and_then(|source| source.eviction),
                failure: Some(match failure {
                    Some(failure) => format!("{} · {error}", failure.code),
                    None => error.to_string(),
                }),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use actingcommand_contract::codes::ReceiptCode;
    use actingcommand_contract::outcome::{Code, Outcome};

    use super::{
        resume_cause, resume_taken, resumed_device, PauseMode, PauseStage, ResumeCause,
        ResumedDevice,
    };

    /// A code of the host's, which this crate does not use, by its spelling in the catalog the
    /// pinned contract crate embeds.
    fn host(spelling: &'static str) -> Code {
        Code::relayed(spelling).unwrap_or_else(|| panic!("the pinned catalog has no {spelling}"))
    }

    /// A completed resume's receipt outcome as the Runtime gives it
    /// (`RuntimeReceipt::scheduling_resumed`): the success code, caused by `cause` when there is
    /// one.
    fn completed(cause: Option<Outcome>) -> Outcome {
        let success = Outcome::new(ReceiptCode::ResumeSchedulingCompleted);
        match cause {
            Some(cause) => success.caused_by(cause),
            None => success,
        }
    }

    /// The highest revision a build manifest declares of an interface, or why not.
    #[test]
    fn a_manifest_declares_the_second_number_of_its_range() {
        let manifest = br#"{"interfaces": {"speaks": {"actingd-config": [5, 58], "ledger": 3}}}"#;
        assert_eq!(super::declared_max(manifest, "actingd-config"), Ok(58));
        let marked = [b"\xef\xbb\xbf".as_slice(), manifest.as_slice()].concat();
        assert_eq!(super::declared_max(&marked, "actingd-config"), Ok(58));
        // No range, no such interface, no declaration at all, and no manifest.
        for (bytes, interface) in [
            (manifest.as_slice(), "ledger"),
            (manifest.as_slice(), "runtime-client"),
            (b"{}".as_slice(), "actingd-config"),
            (b"".as_slice(), "actingd-config"),
        ] {
            assert!(super::declared_max(bytes, interface).is_err(), "{interface}");
        }
    }

    #[test]
    fn a_resume_without_a_cause_has_none() {
        assert_eq!(resume_cause(&completed(None)), None);
    }

    #[test]
    fn a_resume_that_ran_no_reconnect_says_why() {
        let unquiet = Outcome::new(host("scheduling_resume_without_reconnect"));
        assert_eq!(resume_cause(&completed(Some(unquiet))), Some(ResumeCause::WithoutReconnect));
        let ios = Outcome::new(host("scheduling_resume_without_backend"));
        assert_eq!(resume_cause(&completed(Some(ios))), Some(ResumeCause::WithoutBackend));
        // As the Runtime answers it (0.12.164), with its three values; a value this console does
        // not read changes nothing.
        let deferred: Outcome = serde_json::from_value(serde_json::json!({
            "code": "request_resume_scheduling_completed",
            "category": "success",
            "values": {},
            "causes": [{
                "code": "scheduling_resume_reconnect_deferred",
                "category": "info",
                "relation": "caused_by",
                "values": {"holder_kind": "routine", "timeout_ms": 3000, "request_id": "request-a"},
            }],
        }))
        .expect("a receipt outcome's form");
        assert_eq!(resume_cause(&deferred), Some(ResumeCause::ReconnectDeferred));
        assert_eq!(ResumeCause::ReconnectDeferred.as_str(), "scheduling_resume_reconnect_deferred");
    }

    #[test]
    fn a_cause_this_console_does_not_read_is_kept_by_its_code() {
        let other = Outcome::new(host("scheduling_pause_settled"));
        assert_eq!(
            resume_cause(&completed(Some(other))),
            Some(ResumeCause::Other("scheduling_pause_settled".to_owned()))
        );
        // As a newer Runtime might answer it: a code the pinned catalog lacks.
        let outcome: Outcome = serde_json::from_value(serde_json::json!({
            "code": "request_resume_scheduling_completed",
            "category": "success",
            "values": {},
            "causes": [{
                "code": "scheduling_resume_new_word",
                "category": "info",
                "relation": "caused_by",
                "values": {},
            }],
        }))
        .expect("a receipt outcome's form");
        let cause = resume_cause(&outcome);
        assert_eq!(cause, Some(ResumeCause::Other("scheduling_resume_new_word".to_owned())));
        assert_eq!(cause.as_ref().map(ResumeCause::as_str), Some("scheduling_resume_new_word"));
    }

    #[test]
    fn a_cause_says_why_nothing_reconnected_whatever_the_self_check_names() {
        // Both sides `ok: false` and no code: the shape of no reconnect, not a failure.
        let unquiet = ResumeCause::WithoutReconnect;
        assert_eq!(resumed_device(Some(&unquiet), None), ResumedDevice::WithoutReconnect);
        let ios = ResumeCause::WithoutBackend;
        assert_eq!(resumed_device(Some(&ios), None), ResumedDevice::WithoutBackend);
        assert_eq!(
            resumed_device(Some(&ios), Some("input_backend_open_failed")),
            ResumedDevice::WithoutBackend
        );
        let deferred = ResumeCause::ReconnectDeferred;
        assert_eq!(resumed_device(Some(&deferred), None), ResumedDevice::ReconnectDeferred);
    }

    #[test]
    fn a_cause_this_console_does_not_read_leaves_the_self_check_to_say() {
        let other = ResumeCause::Other("scheduling_resume_new_word".to_owned());
        assert_eq!(resumed_device(Some(&other), None), ResumedDevice::Fine);
        assert_eq!(
            resumed_device(Some(&other), Some("player_hold_active")),
            ResumedDevice::PlayerHolds
        );
    }

    #[test]
    fn a_resume_with_no_code_is_fine() {
        assert_eq!(resumed_device(None, None), ResumedDevice::Fine);
    }

    #[test]
    fn a_first_start_pause_held_again_and_a_player_hold_are_no_reconnect_failures() {
        assert_eq!(
            resumed_device(None, Some("dispatch_paused_instance")),
            ResumedDevice::HeldAgain
        );
        assert_eq!(resumed_device(None, Some("player_hold_active")), ResumedDevice::PlayerHolds);
    }

    #[test]
    fn an_emulator_not_running_is_no_reconnect_failure() {
        assert_eq!(
            resumed_device(None, Some("instance_not_running")),
            ResumedDevice::EmulatorNotRunning
        );
        // A cause that says why nothing reconnected still says it first.
        let unquiet = ResumeCause::WithoutReconnect;
        assert_eq!(
            resumed_device(Some(&unquiet), Some("instance_not_running")),
            ResumedDevice::WithoutReconnect
        );
    }

    #[test]
    fn any_other_code_is_a_reconnect_that_failed() {
        for code in ["input_backend_open_failed", "capture_backend_open_failed", "dispatch_paused"] {
            assert_eq!(
                resumed_device(None, Some(code)),
                ResumedDevice::ReconnectFailed(code),
                "{code}"
            );
        }
    }

    /// Every mode the status may answer, none included.
    const MODES: [Option<PauseMode>; 3] =
        [None, Some(PauseMode::Stand), Some(PauseMode::QuietOrLift)];

    #[test]
    fn the_global_pause_and_one_handed_back_are_resumed_in_either_mode() {
        for mode in MODES {
            assert_eq!(resume_taken(None, mode), Some(true), "{mode:?}");
            assert_eq!(resume_taken(Some(PauseStage::Released), mode), Some(true), "{mode:?}");
        }
    }

    #[test]
    fn a_persons_pause_is_resumed_in_every_stage_and_a_tools_hold_only_once_released() {
        for stage in [PauseStage::Draining, PauseStage::Paused] {
            assert_eq!(resume_taken(Some(stage), Some(PauseMode::Stand)), Some(true), "{stage:?}");
            assert_eq!(
                resume_taken(Some(stage), Some(PauseMode::QuietOrLift)),
                Some(false),
                "{stage:?}"
            );
        }
    }

    #[test]
    fn a_pause_on_its_way_with_no_mode_answered_says_nothing() {
        for stage in [PauseStage::Draining, PauseStage::Paused] {
            assert_eq!(resume_taken(Some(stage), None), None, "{stage:?}");
        }
    }

    /// Workflow #515 NAMED-TAP (`ledger` 18, Runtime 981220b8): an input intent whose provenance
    /// names the application a plain tap was for, as the Runtime's own test records it
    /// (runtime-host `src/tests/gate_515_named_tap.rs:334-390`, t2: the plain tap (4, 3) naming
    /// `com.example.dialog`, whose window held the focus for the Android user 10), its audit
    /// empty, tagged as the contract tags it (`event/payload.rs:12533, 12886`).
    fn named_tap_intent() -> serde_json::Value {
        let tap = actingcommand_contract::InputAction::Tap { x: 4, y: 3 };
        serde_json::json!({
            "family": "input",
            "payload": {
                "kind": "intent",
                "data": {
                    "action": tap.event_action(),
                    "provenance": {
                        "input_action": tap,
                        "named_application": {
                            "application_id": "com.example.dialog",
                            "focus_user": 10,
                        },
                    },
                    "audit": {},
                },
            },
        })
    }

    #[test]
    fn an_input_intent_naming_its_application_reads_offline_and_online_and_is_shown() {
        use actingcommand_contract::{
            EventActor, EventLinks, EventOrigin, EventPayload, EventSeverity, EventSource,
            EventType, InputNamedApplication, InputPayload, OriginModule, ProjectedEvent,
            ProjectionPayload, GLOBAL_EVENT_SCHEMA_VERSION,
        };

        // Offline, the pinned reader decodes each stored record whole under the contract's closed
        // types and validates it (ledger `global/sqlite.rs:4215-4243`): one that reads `ledger` 17
        // only refuses this record (`corrupt_ledger_record`), this one reads it.
        let recorded: EventPayload =
            serde_json::from_value(named_tap_intent()).expect("a ledger 18 input intent decodes");
        recorded.validate().expect("and validates");
        let EventPayload::Input(InputPayload::Intent(intent)) = &recorded else {
            panic!("an input intent: {recorded:?}");
        };
        assert_eq!(
            intent.provenance().and_then(|provenance| provenance.named_application.clone()),
            Some(InputNamedApplication {
                application_id: "com.example.dialog".to_owned(),
                focus_user: Some(10),
            })
        );
        // Every other intent is written without the member, and reads as before.
        let mut plain = named_tap_intent();
        plain["payload"]["data"]["provenance"]
            .as_object_mut()
            .expect("the provenance")
            .remove("named_application");
        let plain: EventPayload = serde_json::from_value(plain).expect("a ledger 17 input intent");
        plain.validate().expect("and validates");
        let EventPayload::Input(InputPayload::Intent(plain)) = &plain else {
            panic!("an input intent: {plain:?}");
        };
        assert_eq!(plain.provenance().map(|provenance| &provenance.named_application), Some(&None));

        // The window's page, offline and online, is the public projection
        // (ledger `global/projection.rs:493-496`), which carries no provenance; online the Runtime
        // projects the record and this console decodes the page's event under the same types.
        let event = ProjectedEvent {
            schema_version: GLOBAL_EVENT_SCHEMA_VERSION.to_owned(),
            sequence: 42,
            event_id: serde_json::from_value(serde_json::json!(
                "evt_0123456789abcdef0123456789abcdef"
            ))
            .expect("an event id"),
            timestamp_unix_ms: 1_766_000_000_000,
            event_type: recorded.event_type(),
            severity: EventSeverity::Info,
            sensitivity: recorded.sensitivity(),
            origin: EventOrigin::new(
                EventSource::Device,
                OriginModule::DeviceProxy,
                EventActor::Runtime,
            ),
            links: EventLinks::default(),
            payload_schema: recorded.schema().to_owned(),
            payload: ProjectionPayload::Public(Box::new(recorded.public_projection())),
            artifacts: Vec::new(),
            artifact_evictions: Vec::new(),
            views: Vec::new(),
        };
        let wire = serde_json::to_string(&event).expect("the page's event");
        let read: ProjectedEvent = serde_json::from_str(&wire).expect("the console decodes it");
        assert_eq!(read, event);
        assert_eq!(read.event_type, EventType::InputIntent);
        assert!(!wire.contains("named_application"), "{wire}");
        assert!(!wire.contains("com.example.dialog"), "{wire}");

        // Shown as every input intent is: its name in the list, its payload in the detail pane.
        assert_eq!(
            acui_rows::event_type_names(&acui_rows::code(&read.event_type)),
            Some(("输入意图", "Input Intent"))
        );
        assert_eq!(acui_rows::payload_value(&read)["payload"]["family"], "input");
    }
}
