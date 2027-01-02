// SPDX-License-Identifier: GPL-3.0-only
//! Pure view model over the formal page: tabs, filters, paging, recovery
//! folding, selection. No toolkit here, no classification of its own, and no
//! human-facing wording — every name a person reads is chosen in `acui-app`,
//! which is the only crate that holds the two language tables.
//!
//! The view reads from the latest end: backward windows of positions, newest
//! first on screen. The ledger query has no descending order, but a window of
//! `WINDOW` positions holds at most one page's worth of events, so one query
//! reads it. A window that comes back sparse widens the next, up to
//! `MAX_WIDTH`; a wider one may take more than one page, read by following the
//! cursor, as the reply's byte limit may split any window.

/// The agent harness: the settings file's `agent_harness` key, with the developer declaration the
/// gate of how to use the Lab directly, with no words.
pub mod agent_harness;
/// The developer declaration: the settings file's `developer` key, a gate with no words.
pub mod developer;
/// A pointer gesture on the image of a device window, in surface pixels.
pub mod window_gesture;
/// The live video frame a device window has drawn, and a press on it in that frame's pixels.
pub mod shown_frame;
/// The capture a device window acts on under control: whether a press on it is sent, when the
/// window renews it by itself, and the arithmetic of the Runtime's deadlines.
pub mod window_capture;
/// Control on a device window's live video (Runtime 0.12.206): what a press is, what a refusal leads
/// to, the grant's time and presence, the waits after a turn, and a video that may hang.
pub mod video_press;
/// A device row's "resume the whole instance" (#524 509x): its members one after another, and the
/// lines of those it did not resume, with no words of its own.
pub mod device_resume;
mod effect_points;
mod frame_group;
mod overlay;
/// The flat skin's colour scheme (#524 509o): a pure choice of the settings file and the boxes,
/// with no words.
pub mod scheme;
mod tabs;
/// The numbers a person feels that the settings file may change (the owner's rule of 01-02): their
/// keys, the one reader of them, and the values this run took, with no words.
pub mod tuning;

pub use effect_points::{drawn_boxes, drawn_input, DrawnBox, DrawnInput, InEffect, RunMaps};
pub use frame_group::frame_group;
pub use frame_group::{BasisVia, FrameGroup, Mark, MarkConversion, TargetBox};
pub use overlay::{extract_frame_size, extract_overlays, Overlay};
use overlay::extract_overlays_outside;
pub use tabs::{tab_from_name, tab_name, ALL_TABS};

use acui_rows::outcome::CONSOLE_ROUTINE_PERFORMANCE_TYPE_UNKNOWN;
use acui_rows::{
    code, page_source_complete, payload_value, ArtifactEvictionObservation, ArtifactKind,
    EventQuery, EventSeverity, EventType, InputSamplingEvidence, InstanceId, LedgerCount,
    LedgerEventPosition,
    LedgerRecoveryGap, LedgerRecoveryState, LedgerRunRecovery, LedgerView, OpenReport,
    OriginModule, PolicyExecutionOutcome, PortBindings, PortEntry, ProjectedArtifactReference,
    ProjectedEvent, ProjectionPayload, PublicEventPayload, RuntimeErrorCode,
    RuntimeEventQueryPage, TaskSemanticFact, WriterFacts, MAX_RUNTIME_EVENT_QUERY_EVENTS,
};

/// Positions one backward window spans: never more events than one page's
/// event limit.
pub const WINDOW: u64 = MAX_RUNTIME_EVENT_QUERY_EVENTS as u64;
/// The widest a backward window grows while the windows come back sparse.
pub const MAX_WIDTH: u64 = WINDOW * 16;
/// The performance monitor's event types that are `Info` from every writer,
/// as the ledger names them: the ledger itself leaves them out while the view
/// hides routine performance events. `perf.summary` is not among them: the
/// capacity monitor writes it as a warning or an error under disk pressure.
const ROUTINE_PERFORMANCE: [&str; 2] = ["perf.pressure_ended", "perf.monitor_recovered"];
/// Rows one fill aims to add, and the most windows it ever reads to get them;
/// the console also stops a fill at a time budget, since every query is served
/// on the Runtime's ledger writer. The windows are `ledger_fill_windows` of the
/// settings file (`tuning`); this is its default.
pub const FILL_ROWS: usize = MAX_RUNTIME_EVENT_QUERY_EVENTS as usize;
pub const FILL_WINDOWS: usize = tuning::DEFAULT.ledger_fill_windows();
/// The fewest alike rows in a row that fold into one burst (#524, Workflow #509
/// section 3.6): two stay as they are. `ledger_burst_min` of the settings file
/// (`tuning`); this is its default.
pub const BURST_MIN: usize = tuning::DEFAULT.ledger_burst_min();
/// How far apart in time two neighbouring rows of a burst may be, at most:
/// `ledger_burst_gap_seconds` of the settings file (`tuning`); this is its default.
pub const BURST_GAP_MS: u64 = tuning::DEFAULT.ledger_burst_gap_ms();
use std::collections::BTreeSet;
use std::ops::Range;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Why this view has no rows to show: the filters as written, or the read itself.
#[derive(Debug, Clone)]
pub enum QueryError {
    /// The id box holds something that is not a whole canonical id.
    IdNotCanonical,
    /// A port (offline) or an instance (online) is picked and an `instance_`
    /// id is typed: the ledger takes one instance filter, and the console
    /// gives neither precedence.
    InstanceFilterConflict,
    /// The ledger refused the assembled query; carries the ledger's own code,
    /// or the console's own `CONSOLE_ROUTINE_PERFORMANCE_TYPE_UNKNOWN` when its
    /// routine performance types do not parse.
    Rejected(String),
    /// The read face could not answer: its own words, verbatim, and the
    /// outcome code the error carries, if any — the console's own, or the
    /// Runtime's code of a page it did not answer. Nothing here is in a
    /// language: the console puts the code into words when it paints.
    ReadFailed { text: String, code: Option<&'static str> },
}

/// Filter state, turned into one `EventQuery` and re-run against the ledger.
/// Nothing here filters rows the console already holds, with one exception
/// the view states: the performance monitor's routine events are hidden —
/// the two types that are always `Info` left out by the ledger, its other
/// events below Warning dropped from each window read and counted — unless
/// shown here, picked as the module, or on the Health tab, which is made of
/// them. Its warnings and errors always show.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub show_performance: bool,
    pub minimum_severity: Option<EventSeverity>,
    pub maximum_severity: Option<EventSeverity>,
    pub origin_module: Option<OriginModule>,
    /// One canonical `correlation_` / `request_` / `run_` / `task_` /
    /// `instance_` id.
    pub id_text: String,
    /// Offline, every instance id ever bound to the picked port: one
    /// instance, queried as the whole set or not at all. Online, the one id
    /// of the instance picked among those the status read reports.
    pub instance_ids: Vec<InstanceId>,
    /// The port that set stands for, offline only; display only, the query
    /// carries the set.
    pub port: Option<u16>,
    /// Workflow #512: the task the instance picked online is narrowed to, by
    /// its policy task id: the query's `policy_task_prefix`, which keeps the
    /// records of the scheduled runs whose task id starts with it (Runtime
    /// 0bd80623 `crates/actingcommand-contract/src/event.rs:846-856`). The
    /// ledger refuses it without an instance condition (`event.rs:935-946`):
    /// whatever takes the instance pick away clears it too.
    pub policy_task: Option<String>,
}

impl Filters {
    /// The query these filters form. It never carries a time condition, on
    /// either face: the time cursor is a position the view reads down from
    /// (`ViewModel::cursor`), not a filter (#429 T3).
    pub fn query(&self, view: LedgerView) -> Result<EventQuery, QueryError> {
        let mut query = EventQuery {
            view: Some(view),
            minimum_severity: self.minimum_severity,
            maximum_severity: self.maximum_severity,
            origin_module: self.origin_module,
            ..EventQuery::default()
        };
        let text = self.id_text.trim();
        if !text.is_empty() {
            let assigned = if text.starts_with("correlation_") {
                parse_id(text).map(|id| query.correlation_id = Some(id))
            } else if text.starts_with("request_") {
                parse_id(text).map(|id| query.request_id = Some(id))
            } else if text.starts_with("run_") {
                parse_id(text).map(|id| query.run_id = Some(id))
            } else if text.starts_with("task_") {
                parse_id(text).map(|id| query.task_id = Some(id))
            } else if text.starts_with("instance_") {
                parse_id(text).map(|id| query.instance_id = Some(id))
            } else {
                None
            };
            if assigned.is_none() {
                return Err(QueryError::IdNotCanonical);
            }
        }
        if query.instance_id.is_some() && !self.instance_ids.is_empty() {
            return Err(QueryError::InstanceFilterConflict);
        }
        query.instance_ids = self.instance_ids.clone();
        query.policy_task_prefix = self.policy_task.clone();
        query
            .validate()
            .map_err(|error| QueryError::Rejected(error.code().to_string()))?;
        Ok(query)
    }
}

fn parse_id<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_value(Value::String(text.to_string())).ok()
}

/// A run whose failures the ledger itself resolved at this snapshot. Merged
/// across pages by run id: a later page adds evidence, it never takes any away.
#[derive(Debug, Clone)]
pub struct RecoveryGroup {
    pub run_id: String,
    pub state: LedgerRecoveryState,
    /// `(failure position, the success the ledger says answered it)`.
    pub evidence: Vec<(u64, Option<u64>)>,
    pub gaps: Vec<LedgerRecoveryGap>,
}

impl RecoveryGroup {
    /// The failures this group folds: every failure the ledger answered.
    pub fn folded(&self) -> Vec<u64> {
        self.evidence
            .iter()
            .filter_map(|(failure, success)| success.map(|_| *failure))
            .collect()
    }

    /// Takes in what a later page states about the same run. Positions already
    /// held are kept, and a folded row is never unfolded: a failure that this
    /// group already answered keeps its success.
    fn absorb(&mut self, group: &LedgerRunRecovery) {
        // How resolved a state is; a page that states less never pulls the
        // group back, so a run folded by an earlier page stays folded.
        const fn rank(state: LedgerRecoveryState) -> u8 {
            match state {
                LedgerRecoveryState::Unknown => 0,
                LedgerRecoveryState::Unresolved => 1,
                LedgerRecoveryState::Recovered => 2,
            }
        }
        if rank(group.state) > rank(self.state) {
            self.state = group.state;
        }
        for item in &group.evidence {
            let success = item.success.as_ref().map(|success| success.sequence);
            match self
                .evidence
                .iter_mut()
                .find(|(failure, _)| *failure == item.failure.sequence)
            {
                Some((_, held)) => *held = held.or(success),
                None => self.evidence.push((item.failure.sequence, success)),
            }
        }
        self.evidence.sort_by_key(|(failure, _)| *failure);
        for gap in &group.gaps {
            if !self.gaps.contains(gap) {
                self.gaps.push(*gap);
            }
        }
    }
}

/// One line of the middle list: a run's recovery header, an event, or a burst
/// of alike events shown as one line.
pub enum DisplayRow<'a> {
    Recovery(&'a RecoveryGroup),
    Event { event: &'a ProjectedEvent, fold: Fold },
    /// Consecutive alike events ([`burst_runs`]), newest first; while `open`,
    /// each of them follows as its own row.
    Burst { members: Vec<&'a ProjectedEvent>, open: bool },
}

impl DisplayRow<'_> {
    /// Whether this line is where `sequence` shows: its event's row, or a
    /// closed burst holding it. An open burst shows it in its own row below.
    pub fn shows(&self, sequence: u64) -> bool {
        match self {
            DisplayRow::Event { event, .. } => event.sequence == sequence,
            DisplayRow::Burst { members, open: false } => {
                members.iter().any(|member| member.sequence == sequence)
            }
            DisplayRow::Burst { open: true, .. } | DisplayRow::Recovery(_) => false,
        }
    }
}

/// What an event's row is shown under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    /// Nothing: a row of its own.
    Not,
    /// A run's recovery header: a failure the ledger resolved.
    Recovered,
    /// An open burst's line.
    Burst,
}

/// What makes two rows alike enough to fold: the instance they link (or none),
/// their type and level, the code on top of their outcome (a notice's or a
/// pause's moment), and whether they record a stop. The ledger's spelling of
/// each; no wording of the console's.
#[derive(PartialEq)]
struct Likeness<'a> {
    instance: Option<&'a InstanceId>,
    event_type: EventType,
    severity: EventSeverity,
    top_code: Option<&'a str>,
    stopped: bool,
}

fn likeness(event: &ProjectedEvent) -> Likeness<'_> {
    let top_code = match &event.payload {
        ProjectionPayload::Public(payload) => match payload.as_ref() {
            PublicEventPayload::Task(payload)
            | PublicEventPayload::Runtime(payload)
            | PublicEventPayload::Policy(payload) => {
                payload.outcome().map(|outcome| outcome.code().as_str())
            }
            _ => None,
        },
        _ => None,
    };
    Likeness {
        instance: event.links.instance_id(),
        event_type: event.event_type,
        severity: event.severity,
        top_code,
        stopped: stop_marked(event),
    }
}

/// The runs of `rows` that fold, as index ranges: each run of at least
/// [`BURST_MIN`] consecutive rows that are alike, each at most
/// [`BURST_GAP_MS`] from the row before it, or what the settings file says of
/// them (`tuning`). A row given as `None` never folds and ends a run.
fn burst_runs<K: PartialEq>(rows: &[Option<(K, u64)>]) -> Vec<Range<usize>> {
    let (burst_min, burst_gap_ms) = (tuning::get().ledger_burst_min(), tuning::get().ledger_burst_gap_ms());
    let mut runs = Vec::new();
    let mut start = 0;
    for end in 1..=rows.len() {
        let joins = end < rows.len()
            && match (&rows[end - 1], &rows[end]) {
                (Some((before, before_ms)), Some((this, this_ms))) => {
                    before == this && before_ms.abs_diff(*this_ms) <= burst_gap_ms
                }
                _ => false,
            };
        if joins {
            continue;
        }
        if end - start >= burst_min && rows[start].is_some() {
            runs.push(start..end);
        }
        start = end;
    }
    runs
}

/// Whether a burst of `members` is shown open: a person opened it at one of
/// them, so a burst that grew since stays open.
fn burst_open(opened: &BTreeSet<u64>, members: &[u64]) -> bool {
    members.iter().any(|member| opened.contains(member))
}

/// A person clicked a burst of `members`, newest first: an open one closes, a
/// closed one opens at its newest.
fn toggle_burst(opened: &mut BTreeSet<u64>, members: &[u64]) {
    if burst_open(opened, members) {
        for member in members {
            opened.remove(member);
        }
    } else if let Some(newest) = members.first() {
        opened.insert(*newest);
    }
}

/// The positions the loaded windows cover, lowest to highest, and whether
/// every window's page said it read its range completely; and how they were
/// read: the windows and their pages, the pages the Runtime's read budget cut
/// short (`read_budget`: their cursor read the rest), the pages stating a run
/// whose recovery context the budget cut (`context_limit`), and the point
/// reads that located the time cursor before this view started. Counted,
/// never dropped: a window the budget cut is read on through its cursor, and
/// a run whose context was cut shows its gap.
pub struct ReadScope {
    pub range: Option<(u64, u64)>,
    pub read_complete: bool,
    pub windows: usize,
    pub pages: usize,
    pub budget_pages: usize,
    pub context_pages: usize,
    pub point_reads: usize,
}

impl ReadScope {
    fn empty() -> Self {
        Self {
            range: None,
            read_complete: true,
            windows: 0,
            pages: 0,
            budget_pages: 0,
            context_pages: 0,
            point_reads: 0,
        }
    }

    /// One window more, as `take_window` tallied it.
    fn add(&mut self, range: (u64, u64), tally: &WindowTally) {
        self.range = Some(range);
        self.read_complete &= tally.complete;
        self.windows += 1;
        self.pages += tally.pages;
        self.budget_pages += tally.budget_pages;
        self.context_pages += tally.context_pages;
    }
}

/// What one window's pages said: whether each read its range completely, how
/// many events the ledger returned, and the pages, budget-cut pages and
/// context-cut pages among them.
struct WindowTally {
    complete: bool,
    read: u64,
    pages: usize,
    budget_pages: usize,
    context_pages: usize,
}

/// The ledger facts about the open source, plus the counts of the loaded rows.
#[derive(Debug, Clone)]
pub struct InstanceCard {
    pub state_root: String,
    pub backend: String,
    pub latest_sequence: u64,
    pub event_count: LedgerCount,
    /// As the read face last reported it: `None` online until a page at the
    /// pin came back.
    pub read_complete: Option<bool>,
    pub corrupt_tail: Option<String>,
    pub repair_count: LedgerCount,
    pub writer: WriterFacts,
    /// Rows this view has loaded so far, hidden performance-monitor events not
    /// among them.
    pub loaded_count: usize,
    /// The committed span of the whole snapshot, not of the loaded rows.
    pub first_timestamp_unix_ms: Option<u64>,
    pub last_timestamp_unix_ms: Option<u64>,
    pub severity_counts: Vec<(EventSeverity, usize)>,
    pub modules: Vec<OriginModule>,
    /// The picked port's set and latest binding facts; `None` while every
    /// instance is shown.
    pub port: Option<PortEntry>,
}

pub struct DetailView<'a> {
    pub event: &'a ProjectedEvent,
    pub pretty_payload_json: String,
    pub overlays: Vec<Overlay>,
    /// The frame size the event states: its formal extent, else a
    /// `frame_width`/`frame_height` pair in the payload.
    pub frame_size: Option<(f32, f32)>,
}

/// The time cursor (#429 T3): a position the view reads down from, never a
/// time condition. `time` is the time a person picked on the slider,
/// interpolated over the committed span; `located`, once the reader located
/// it, is where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeCursor {
    pub time: u64,
    pub located: Option<Located>,
}

/// Where the reader located a time cursor: at the pin `pin`, the position
/// whose event's time was nearest the cursor's among those it read, and that
/// event's own time. Approximate: a record's time does not always follow its
/// position (#411 A24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
    pub pin: u64,
    pub position: u64,
    pub time: u64,
}

impl TimeCursor {
    /// Where it was located at `pin`; `None` when it was not located yet, or
    /// at another pin.
    pub fn at(&self, pin: u64) -> Option<Located> {
        self.located.filter(|located| located.pin == pin)
    }
}

/// What the frame pane should read, and what the ledger already says about it.
pub struct FrameTarget {
    pub event: LedgerEventPosition,
    pub artifact: ProjectedArtifactReference,
    pub eviction: Option<ArtifactEvictionObservation>,
}

pub struct ViewModel {
    pub tab: LedgerView,
    pub filters: Filters,
    pub selected_sequence: Option<u64>,
    /// Where a person opened a burst ([`burst_open`]); none when the view starts over.
    opened: BTreeSet<u64>,
    pub query_error: Option<QueryError>,
    /// What the last follow tick failed at, shown beside `query_error`. Only a
    /// follow tick sets or clears it, so following never wipes a failure of
    /// another read.
    pub follow_error: Option<QueryError>,
    /// Why the committed span could not be read, which leaves the time cursor
    /// without a range; stays until a span read succeeds.
    pub span_error: Option<QueryError>,
    /// Loaded rows in ledger order, oldest first; shown newest first.
    rows: Vec<ProjectedEvent>,
    recovery: Vec<RecoveryGroup>,
    /// The time cursor, while one is set: the view's upper bound is then the
    /// position it was located at, not the pin.
    cursor: Option<TimeCursor>,
    /// The position this view reads down from, and the lowest one read so far.
    upper: u64,
    lowest_read: Option<u64>,
    /// The span of the next backward window: `WINDOW`, widened while sparse.
    width: u64,
    hidden_performance: usize,
    scope: ReadScope,
    snapshot_position: u64,
    open: OpenReport,
    state_root: String,
    span: Option<(u64, u64)>,
}

impl ViewModel {
    pub fn new(
        open: OpenReport,
        snapshot_position: u64,
        state_root: String,
        span: Option<(u64, u64)>,
    ) -> Self {
        Self {
            tab: LedgerView::Events,
            filters: Filters::default(),
            selected_sequence: None,
            opened: BTreeSet::new(),
            query_error: None,
            follow_error: None,
            span_error: None,
            rows: Vec::new(),
            recovery: Vec::new(),
            cursor: None,
            upper: snapshot_position,
            lowest_read: None,
            width: WINDOW,
            hidden_performance: 0,
            scope: ReadScope::empty(),
            snapshot_position,
            open,
            state_root,
            span,
        }
    }

    /// The whole committed time span, for the time-range cursor.
    pub fn span(&self) -> Option<(u64, u64)> {
        self.span
    }

    /// The time cursor, while one is set.
    pub fn cursor(&self) -> Option<TimeCursor> {
        self.cursor
    }

    /// A person put the time cursor at `time`. The same time keeps where it
    /// was located; another must be located again.
    pub fn set_cursor(&mut self, time: u64) {
        if self.cursor.is_some_and(|cursor| cursor.time == time) {
            return;
        }
        self.cursor = Some(TimeCursor { time, located: None });
    }

    /// The time cursor is back at the top: the view reads down from the pin.
    pub fn clear_cursor(&mut self) {
        self.cursor = None;
    }

    /// Where the reader located the cursor of `time`: kept only while the
    /// cursor still holds that time, so a locate that a newer drag overtook
    /// leaves nothing.
    pub fn locate_cursor(&mut self, time: u64, located: Located) {
        if let Some(cursor) = self.cursor.as_mut().filter(|cursor| cursor.time == time) {
            cursor.located = Some(located);
        }
    }

    /// The filters' query, the routine performance types left out by the
    /// ledger while they are hidden.
    pub fn query(&self) -> Result<EventQuery, QueryError> {
        let mut query = self.filters.query(self.tab)?;
        if self.hides_performance() {
            query.exclude_event_types = ROUTINE_PERFORMANCE
                .iter()
                .map(|name| parse_id(name))
                .collect::<Option<_>>()
                .ok_or_else(|| {
                    QueryError::Rejected(CONSOLE_ROUTINE_PERFORMANCE_TYPE_UNKNOWN.into())
                })?;
            query
                .validate()
                .map_err(|error| QueryError::Rejected(error.code().to_string()))?;
        }
        Ok(query)
    }

    /// Starts the view over, reading down from `upper`: the pinned position,
    /// or the one the time cursor was located at. The point reads that
    /// located it are counted after (`add_point_reads`).
    pub fn begin(&mut self, upper: u64) {
        self.rows.clear();
        self.recovery.clear();
        self.selected_sequence = None;
        self.opened.clear();
        self.upper = upper;
        self.lowest_read = None;
        self.width = WINDOW;
        self.hidden_performance = 0;
        self.scope = ReadScope::empty();
    }

    /// The point reads that located the time cursor this view starts from,
    /// into its read scope: none when it was located before, at this pin.
    pub fn add_point_reads(&mut self, reads: usize) {
        self.scope.point_reads += reads;
    }

    /// The next window down, `(from, to)`, or `None` once position 1 is read.
    pub fn next_window(&self) -> Option<(u64, u64)> {
        let to = self.lowest_read.map_or(self.upper, |lowest| lowest - 1);
        (to > 0).then(|| (to.saturating_sub(self.width - 1).max(1), to))
    }

    pub fn has_earlier(&self) -> bool {
        self.next_window().is_some()
    }

    /// The filters' query bounded to one window.
    pub fn window_query(&self, (from, to): (u64, u64)) -> Result<EventQuery, QueryError> {
        let mut query = self.query()?;
        query.from_sequence = Some(from);
        query.to_sequence = Some(to);
        query
            .validate()
            .map_err(|error| QueryError::Rejected(error.code().to_string()))?;
        Ok(query)
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Routine performance-monitor events the ledger did return, dropped from
    /// the windows read so far; the types it leaves out are not counted.
    pub fn hidden_performance(&self) -> usize {
        self.hidden_performance
    }

    /// Whether the performance monitor's routine events are hidden: not asked
    /// for, not the module picked, not the Health tab.
    pub fn hides_performance(&self) -> bool {
        !self.filters.show_performance
            && self.filters.origin_module != Some(OriginModule::PerformanceMonitor)
            && self.tab != LedgerView::Health
    }

    /// One window read whole — its pages in order — put below the rows already
    /// loaded. The performance monitor's routine events are dropped and counted
    /// when hidden. A window that brought back fewer than a quarter page of
    /// events doubles the next one's span, up to `MAX_WIDTH`; one that brought
    /// half a page or more puts it back to `WINDOW`.
    pub fn apply_window(&mut self, (from, to): (u64, u64), pages: &[RuntimeEventQueryPage]) {
        let (mut events, tally) = self.take_window(pages);
        let read = tally.read;
        self.width = if read < WINDOW / 4 {
            (self.width * 2).min(MAX_WIDTH)
        } else if read >= WINDOW / 2 {
            WINDOW
        } else {
            self.width
        };
        events.append(&mut self.rows);
        self.rows = events;
        self.lowest_read = Some(from);
        let high = self.scope.range.map_or(to, |(_, high)| high);
        self.scope.add((from, high), &tally);
    }

    /// The pin moved: what the source now states about itself. Rows already
    /// read stay; the newer windows read what came after them.
    pub fn set_pin(&mut self, open: OpenReport, snapshot_position: u64) {
        self.open = open;
        self.snapshot_position = snapshot_position;
    }

    /// What the source states about itself after it read pages at the same
    /// pin: online, whether those pages read their source whole.
    pub fn set_open(&mut self, open: OpenReport) {
        self.open = open;
    }

    /// The committed span the time cursor runs over, read again.
    pub fn set_span(&mut self, span: Option<(u64, u64)>) {
        self.span = span;
    }

    /// The next window above what is loaded, up to the pin; `None` once the
    /// view reaches the pin, and always while the time cursor is set, where the
    /// view reads down from the position it was located at, not from the pin.
    pub fn next_newer_window(&self) -> Option<(u64, u64)> {
        let from = self.upper + 1;
        (self.cursor.is_none() && from <= self.snapshot_position)
            .then(|| (from, (from + WINDOW - 1).min(self.snapshot_position)))
    }

    /// One newer window read whole, put above the rows already loaded. When
    /// no window below was read yet — the reload's first one failed — the
    /// view's lowest read position becomes this window's, so "read earlier"
    /// reads what lies below it, once.
    pub fn apply_newer_window(&mut self, (from, to): (u64, u64), pages: &[RuntimeEventQueryPage]) {
        let (mut events, tally) = self.take_window(pages);
        self.rows.append(&mut events);
        self.upper = to;
        self.lowest_read.get_or_insert(from);
        let low = self.scope.range.map_or(from, |(low, _)| low);
        self.scope.add((low, to), &tally);
    }

    /// A window's events in ledger order, performance-monitor ones dropped and
    /// counted when hidden, its recovery statements merged; and its tally:
    /// whether every page read its range completely, how many events the
    /// ledger returned, and how many pages the read budget or a run's context
    /// limit cut.
    fn take_window(&mut self, pages: &[RuntimeEventQueryPage]) -> (Vec<ProjectedEvent>, WindowTally) {
        let hide = self.hides_performance();
        let mut events = Vec::new();
        let mut tally =
            WindowTally { complete: true, read: 0, pages: 0, budget_pages: 0, context_pages: 0 };
        for page in pages {
            tally.pages += 1;
            tally.read += page.events().len() as u64;
            for event in page.events() {
                let routine = matches!(event.severity, EventSeverity::Debug | EventSeverity::Info);
                if hide && routine && event.origin.module() == OriginModule::PerformanceMonitor {
                    self.hidden_performance += 1;
                } else {
                    events.push(event.clone());
                }
            }
            tally.complete &= page_source_complete(page);
            if page.read_budget_stopped() {
                tally.budget_pages += 1;
            }
            if page
                .run_recovery()
                .iter()
                .any(|group| group.gaps.contains(&LedgerRecoveryGap::ContextLimit))
            {
                tally.context_pages += 1;
            }
            for group in page.run_recovery() {
                self.absorb_recovery(group);
            }
        }
        (events, tally)
    }

    fn absorb_recovery(&mut self, group: &LedgerRunRecovery) {
        let run_id = code(&group.run_id);
        match self.recovery.iter_mut().find(|existing| existing.run_id == run_id) {
            Some(existing) => existing.absorb(group),
            None => {
                let mut fresh = RecoveryGroup {
                    run_id,
                    state: group.state,
                    evidence: Vec::new(),
                    gaps: Vec::new(),
                };
                fresh.absorb(group);
                self.recovery.push(fresh);
            }
        }
    }

    pub fn read_scope(&self) -> &ReadScope {
        &self.scope
    }

    /// The modules of the loaded rows, and the performance monitor while any
    /// of its events are hidden, so it can still be picked.
    pub fn modules(&self) -> Vec<OriginModule> {
        let mut modules: Vec<OriginModule> =
            self.rows.iter().map(|event| event.origin.module()).collect();
        if self.hidden_performance > 0 {
            modules.push(OriginModule::PerformanceMonitor);
        }
        modules.sort();
        modules.dedup();
        modules
    }

    /// Rows newest first. Each run the pages carry a recovery statement for
    /// gets a header at its newest row, and every failure the ledger resolved
    /// is folded under it. Of the rows left on their own, each run of alike
    /// rows close in time ([`burst_runs`]) is one burst's line, its rows below
    /// it while a person has it open.
    pub fn display_rows(&self) -> Vec<DisplayRow<'_>> {
        let lines = self.recovery_rows();
        let keys: Vec<Option<(Likeness<'_>, u64)>> = lines
            .iter()
            .map(|line| match line {
                DisplayRow::Event { event, fold: Fold::Not } => {
                    Some((likeness(*event), event.timestamp_unix_ms))
                }
                _ => None,
            })
            .collect();
        let runs = burst_runs(&keys);
        let mut display = Vec::with_capacity(lines.len());
        let mut runs = runs.into_iter().peekable();
        let mut lines = lines.into_iter().enumerate();
        while let Some((index, line)) = lines.next() {
            let Some(run) = runs.next_if(|run| run.start == index) else {
                display.push(line);
                continue;
            };
            let mut members = Vec::with_capacity(run.len());
            if let DisplayRow::Event { event, .. } = line {
                members.push(event);
            }
            for _ in 1..run.len() {
                if let Some((_, DisplayRow::Event { event, .. })) = lines.next() {
                    members.push(event);
                }
            }
            let sequences: Vec<u64> = members.iter().map(|event| event.sequence).collect();
            let open = burst_open(&self.opened, &sequences);
            display.push(DisplayRow::Burst { members: members.clone(), open });
            if open {
                display.extend(
                    members.into_iter().map(|event| DisplayRow::Event { event, fold: Fold::Burst }),
                );
            }
        }
        display
    }

    /// A person clicked line `index` of [`Self::display_rows`]: an event's row
    /// is selected, a burst's line opens or closes, a recovery header does nothing.
    pub fn click_row(&mut self, index: usize) {
        let (selected, burst) = match self.display_rows().get(index) {
            Some(DisplayRow::Event { event, .. }) => (Some(event.sequence), None),
            Some(DisplayRow::Burst { members, .. }) => {
                (None, Some(members.iter().map(|event| event.sequence).collect::<Vec<_>>()))
            }
            Some(DisplayRow::Recovery(_)) | None => (None, None),
        };
        if selected.is_some() {
            self.selected_sequence = selected;
        }
        if let Some(members) = burst {
            toggle_burst(&mut self.opened, &members);
        }
    }

    /// The line of `display` the selected event shows at ([`DisplayRow::shows`]).
    pub fn selected_line(&self, display: &[DisplayRow<'_>]) -> Option<usize> {
        let sequence = self.selected_sequence?;
        display.iter().position(|line| line.shows(sequence))
    }

    /// The rows with each recovery group folded under its header.
    fn recovery_rows(&self) -> Vec<DisplayRow<'_>> {
        let folded: Vec<Vec<u64>> = self.recovery.iter().map(RecoveryGroup::folded).collect();
        let mut header_shown = vec![false; self.recovery.len()];
        let mut emitted: Vec<u64> = Vec::new();
        let mut display = Vec::new();
        for event in self.rows.iter().rev() {
            if emitted.contains(&event.sequence) {
                continue;
            }
            let run = event.links.run_id().map(code);
            let anchor = self.recovery.iter().enumerate().position(|(index, group)| {
                !header_shown[index]
                    && (folded[index].contains(&event.sequence)
                        || run.as_deref() == Some(group.run_id.as_str()))
            });
            if let Some(index) = anchor {
                header_shown[index] = true;
                display.push(DisplayRow::Recovery(&self.recovery[index]));
                for sequence in folded[index].iter().rev() {
                    if let Some(member) = self.rows.iter().find(|row| row.sequence == *sequence) {
                        emitted.push(*sequence);
                        display.push(DisplayRow::Event { event: member, fold: Fold::Recovered });
                    }
                }
            }
            if !emitted.contains(&event.sequence) {
                display.push(DisplayRow::Event { event, fold: Fold::Not });
            }
        }
        display
    }

    pub fn selected(&self) -> Option<&ProjectedEvent> {
        let sequence = self.selected_sequence?;
        self.rows.iter().find(|event| event.sequence == sequence)
    }

    /// The selected event's detail. An effect intent's `action` is in base
    /// pixels and its frame is the device's (Runtime 945727d4
    /// `contracts/display-adapter.md:458-464`): no geometry of it is drawn as it
    /// is, only its mark, put on the device frame (UI-PT1); the payload's JSON
    /// keeps it as recorded. So are its `sampling` regions, the boxes its points
    /// were drawn in, also base pixels: they are drawn with its mark, where the
    /// product placed them (Workflow #522 S4c, `Mark::boxes`).
    pub fn detail(&self) -> Option<DetailView<'_>> {
        let event = self.selected()?;
        let payload = payload_value(event);
        let overlays = if frame_group::is_effect_intent(event) {
            extract_overlays_outside(&payload, &["action", "sampling"])
        } else {
            extract_overlays(&payload)
        };
        Some(DetailView {
            event,
            pretty_payload_json: serde_json::to_string_pretty(&payload)
                .unwrap_or_else(|_| payload.to_string()),
            overlays,
            frame_size: frame_extent(event).or_else(|| extract_frame_size(&payload)),
        })
    }

    /// The frame the selected event was taken on or acted on, found among the
    /// loaded rows: the event that names it, and how.
    pub fn selected_basis(&self) -> Option<(&ProjectedEvent, BasisVia)> {
        frame_group::basis(self.selected()?, &self.rows)
    }

    /// What the loaded rows and `extra`, events read for it, say about frame
    /// `frame` (its id as `code` writes it), its effect intents' marks put on
    /// the frame by their runs' maps as `runs` know them.
    pub fn frame_group(
        &self,
        frame: &str,
        extra: &[ProjectedEvent],
        runs: &RunMaps,
    ) -> FrameGroup {
        frame_group::frame_group(frame, self.rows.iter().chain(extra), runs)
    }

    /// The selected event's own mark, when it is an effect intent: its input
    /// put on its device frame by its run's map as `runs` know it.
    pub fn selected_mark(&self, runs: &RunMaps) -> Option<Mark> {
        frame_group::effect_mark(self.selected()?, runs)
    }

    /// The effect intents whose marks the frame pane draws for the selected
    /// event: those on frame `frame` (its id as `code` writes it) among the
    /// loaded rows and `extra`, events read for it; with no frame, the selected
    /// event itself when it is one.
    pub fn drawn_effects<'a>(
        &'a self,
        frame: Option<&str>,
        extra: &'a [ProjectedEvent],
    ) -> Vec<&'a ProjectedEvent> {
        match frame {
            Some(frame) => frame_group::frame_effects(frame, self.rows.iter().chain(extra)),
            None => {
                let own = self.selected().filter(|event| frame_group::is_effect_intent(event));
                own.into_iter().collect()
            }
        }
    }

    pub fn frame_target(&self) -> Option<FrameTarget> {
        let event = self.selected()?;
        let artifact = event
            .artifacts
            .iter()
            .find(|artifact| artifact.kind == ArtifactKind::CaptureFrame)?;
        Some(FrameTarget {
            event: LedgerEventPosition { event_id: event.event_id, sequence: event.sequence },
            eviction: event
                .artifact_evictions
                .iter()
                .find(|eviction| eviction.artifact_id == artifact.artifact_id)
                .cloned(),
            artifact: artifact.clone(),
        })
    }

    /// `bindings` is the port map the session read once; the card takes the
    /// picked port's entry from it. Severity and loaded counts come from the
    /// re-queried rows, never from the map.
    pub fn instance_card(&self, bindings: Option<&PortBindings>) -> InstanceCard {
        let mut severity_counts = Vec::new();
        for severity in [
            EventSeverity::Debug,
            EventSeverity::Success,
            EventSeverity::Info,
            EventSeverity::Warning,
            EventSeverity::Error,
            EventSeverity::Fatal,
        ] {
            let count = self
                .rows
                .iter()
                .filter(|event| event.severity == severity)
                .count();
            if count > 0 {
                severity_counts.push((severity, count));
            }
        }
        InstanceCard {
            state_root: self.state_root.clone(),
            backend: self.open.backend.clone(),
            latest_sequence: self.open.latest_sequence,
            event_count: self.open.event_count,
            read_complete: self.open.read_complete,
            corrupt_tail: self.open.corrupt_tail.clone(),
            repair_count: self.open.repair_count,
            writer: self.open.writer.clone(),
            loaded_count: self.rows.len(),
            first_timestamp_unix_ms: self.span.map(|(first, _)| first),
            last_timestamp_unix_ms: self.span.map(|(_, last)| last),
            severity_counts,
            modules: self.modules(),
            port: self.filters.port.and_then(|port| {
                bindings?.ports.iter().find(|entry| entry.port == port).cloned()
            }),
        }
    }

    /// The pin every page reads at; it moves only by `set_pin`.
    pub fn snapshot_position(&self) -> u64 {
        self.snapshot_position
    }
}

/// The frame extent the ledger formally states: an effect intent's
/// `frame_extent`, or the frame a geometry observation was made on. The
/// console reads the `Ui` profile, which the ledger projects as `Public`.
fn frame_extent(event: &ProjectedEvent) -> Option<(f32, f32)> {
    let extent = match task_fact(event)? {
        TaskSemanticFact::EffectIntent { frame_extent, .. } => (*frame_extent)?,
        TaskSemanticFact::GeometryObserved { observation } => observation.frame.as_ref()?.extent,
        _ => return None,
    };
    Some((extent.width() as f32, extent.height() as f32))
}

/// The task fact an event states, as the `Ui` profile projects it: `Public`.
fn task_fact(event: &ProjectedEvent) -> Option<&TaskSemanticFact> {
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Task(task) = payload.as_ref() else {
        return None;
    };
    task.task_semantic_fact()
}

/// Workflow #392 (`runtime-client` 22): the input sampling evidence an effect intent's record
/// keeps, on a page asked `with_sampling`; none on any other page or record.
fn effect_sampling(event: &ProjectedEvent) -> Option<&InputSamplingEvidence> {
    let ProjectionPayload::Public(payload) = &event.payload else {
        return None;
    };
    let PublicEventPayload::Task(task) = payload.as_ref() else {
        return None;
    };
    task.sampling()
}

/// The top code of the outcome a stopped scheduled run's records carry: on a scheduled run only a
/// person's `StopInstanceRun` causes it (Runtime 0.12.55, Workflow #429 R-6b).
const CONTAINED_TASK_CANCELLED: &str = RuntimeErrorCode::ContainedTaskCancelled.as_str();

/// Whether `event` records a run a person stopped (UI-3e3), as the `Ui` profile projects it
/// (`Public`, read as `task_fact` reads it): a stopped scheduled run's terminal, a `task.failed`,
/// and the scheduler driver's `runtime.failed` after it, whose outcome's top code is
/// `contained_task_cancelled`; and the policy's record of the run, a `policy.execution_recorded`
/// of the result kind `stopped`, neither a success nor a failure of its task. The ledger window
/// marks these rows as stopped, not in a failure's red; their type and level stay as the Runtime
/// recorded them. A stopped direct run writes `task.cancelled`, none of these.
pub fn stop_marked(event: &ProjectedEvent) -> bool {
    let ProjectionPayload::Public(payload) = &event.payload else {
        return false;
    };
    let payload = match payload.as_ref() {
        PublicEventPayload::Task(payload)
        | PublicEventPayload::Runtime(payload)
        | PublicEventPayload::Policy(payload) => payload,
        _ => return false,
    };
    let top_code = payload.outcome().map(|outcome| outcome.code().as_str());
    let policy_stopped = payload
        .policy_execution_outcome()
        .map(|result| matches!(result, PolicyExecutionOutcome::Stopped { .. }));
    stopped(event.event_type, top_code, policy_stopped)
}

/// `stop_marked` of what a record's projection states: its event type; its outcome's top code,
/// when it carries one; and, of one that states the policy's result of a run, whether that is
/// `stopped`. A policy record goes by its result alone, a terminal by its code alone.
fn stopped(event_type: EventType, top_code: Option<&str>, policy_stopped: Option<bool>) -> bool {
    match event_type {
        EventType::TaskFailed | EventType::RuntimeFailed => {
            top_code == Some(CONTAINED_TASK_CANCELLED)
        }
        EventType::PolicyExecutionRecorded => policy_stopped == Some(true),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Workflow #512: the task picked goes into the query as its policy task prefix beside the
    /// instance picked; without the instance the ledger's own rule refuses the query, by its code.
    #[test]
    fn a_picked_task_narrows_the_picked_instance() {
        let instance: InstanceId =
            parse_id("instance_0123456789abcdef0123456789abcdef").expect("an instance id");
        let mut filters = Filters {
            instance_ids: vec![instance],
            policy_task: Some("neutral.daily.collect".to_owned()),
            ..Filters::default()
        };
        let query = filters.query(LedgerView::Events).expect("a query");
        assert_eq!(query.policy_task_prefix.as_deref(), Some("neutral.daily.collect"));
        assert_eq!(query.instance_ids, vec![instance]);
        filters.instance_ids.clear();
        match filters.query(LedgerView::Events) {
            Err(QueryError::Rejected(code)) => {
                assert_eq!(code, "invalid_event_query_policy_task_prefix_filter")
            }
            other => panic!("not refused by the ledger's rule: {other:?}"),
        }
        filters.policy_task = None;
        let query = filters.query(LedgerView::Events).expect("a query");
        assert_eq!(query.policy_task_prefix, None);
    }

    #[test]
    fn a_failed_terminal_of_a_stop_is_marked() {
        assert!(stopped(EventType::TaskFailed, Some(CONTAINED_TASK_CANCELLED), None));
    }

    #[test]
    fn a_failed_terminal_of_another_code_is_not_marked() {
        let deadline = RuntimeErrorCode::ContainedTaskDeadlineExceeded.as_str();
        assert!(!stopped(EventType::TaskFailed, Some(deadline), None));
    }

    #[test]
    fn a_stopped_policy_result_is_marked() {
        let recorded = EventType::PolicyExecutionRecorded;
        assert!(stopped(recorded, Some(CONTAINED_TASK_CANCELLED), Some(true)));
    }

    #[test]
    fn a_failed_policy_result_is_not_marked() {
        let recorded = EventType::PolicyExecutionRecorded;
        assert!(!stopped(recorded, Some(CONTAINED_TASK_CANCELLED), Some(false)));
    }

    /// Rows newest first, each a likeness and a time in milliseconds.
    fn rows(items: &[(&'static str, u64)]) -> Vec<Option<(&'static str, u64)>> {
        items.iter().map(|item| Some(*item)).collect()
    }

    #[test]
    fn three_alike_rows_close_in_time_fold_and_two_do_not() {
        let three = rows(&[("fact", 30_000), ("fact", 20_000), ("fact", 10_000)]);
        assert_eq!(burst_runs(&three), vec![0..3]);
        let two = rows(&[("fact", 20_000), ("fact", 10_000), ("perf", 5_000)]);
        assert!(burst_runs(&two).is_empty());
    }

    #[test]
    fn a_gap_over_the_bound_or_another_row_ends_a_burst() {
        let gap = BURST_GAP_MS;
        let mut items = rows(&[
            ("fact", 10 * gap),
            ("fact", 9 * gap),
            ("fact", 8 * gap),
            ("fact", 6 * gap + gap / 2),
            ("fact", 6 * gap),
            ("fact", 6 * gap - 1),
            ("perf", 6 * gap - 2),
            ("fact", 6 * gap - 3),
        ]);
        // 10g to 8g: neighbours exactly the bound apart fold; 8g to 6.5g is over it.
        assert_eq!(burst_runs(&items), vec![0..3, 3..6]);
        // A row that never folds, such as one under a recovery header, ends a run.
        items[1] = None;
        assert_eq!(burst_runs(&items), vec![3..6]);
    }

    #[test]
    fn a_run_at_the_end_of_the_rows_folds() {
        let items = rows(&[("perf", 50), ("fact", 40), ("fact", 30), ("fact", 20), ("fact", 10)]);
        assert_eq!(burst_runs(&items), vec![1..5]);
        assert!(burst_runs::<&str>(&[]).is_empty());
    }

    #[test]
    fn a_burst_opens_and_closes_and_stays_open_as_it_grows() {
        let mut opened = BTreeSet::new();
        assert!(!burst_open(&opened, &[12, 11, 10]));
        toggle_burst(&mut opened, &[12, 11, 10]);
        assert!(burst_open(&opened, &[12, 11, 10]));
        // A newer row joined it, and an older one was read.
        assert!(burst_open(&opened, &[13, 12, 11, 10, 9]));
        toggle_burst(&mut opened, &[13, 12, 11, 10, 9]);
        assert!(opened.is_empty());
        assert!(!burst_open(&opened, &[13, 12, 11, 10, 9]));
    }
}
