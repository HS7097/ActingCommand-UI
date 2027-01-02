// SPDX-License-Identifier: GPL-3.0-only
//! The console's live view, its source half (Runtime 0.12.182 on, `runtime-client` 34; Runtime
//! b621056f `contracts/live-view.md` and `contracts/live-view-surface.md`; the coordinator's
//! rulings of 12-20). A view is a device's: it is opened naming any application of the device,
//! and shows the device whichever application's session took the frame.
//!
//! One view lives on a connection of its own (actor `ui`, source `ui`, channel `ui`): the four
//! requests are general reads on the UI list, and only the connection that opened a view may renew
//! or close it; when that connection closes, the view ends (`connection_closed`). Since the
//! Runtime's live view S5 (`ledger` 20; Runtime bcd41c00 `contracts/live-view.md:325-341`) the
//! Runtime records that a view opened and that it ended, once each and with the word of its end,
//! however it ended; the renewals, the status reads and the frames record nothing. The ledger
//! window reads those two records (`workbench::live_view_record`). The pixels never come through
//! the door: the open names a shared memory surface the Runtime writes and this side maps
//! read-only ([`LiveView`], Windows only, as the surface's crate is), the newest frame copied whole
//! under the slot's seqlock or not at all. A separate, explicit window takeover (revision 48)
//! is the only path to input. It consumes one fresh capture per gesture, never a video picture.
//!
//! What follows a view is the caller's: its pace, and what it does with a frame or a status. What
//! this file decides, as plain functions the tests pin, is what a view's words mean to the
//! console: when a lease is due for renewal ([`LeaseClock`]), when a writer has stopped
//! ([`HeartbeatWatch`]), whether a frame is new ([`wants_frame`]), what an end leads to
//! ([`LiveEnd::after`]) and how soon a view is opened again ([`ReopenPace`]).

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use acui_rows::{EventActor, EventSource};
pub use actingcommand_contract::{CaptureFrameTransform, CaptureRotation};
use actingcommand_contract::{
    InstanceId, LiveViewEdge, LiveViewFpsCapReason, LiveViewRequest, LiveViewSource,
};
use actingcommand_runtime_client::{RuntimeChannel, RuntimeClientConfig};

use crate::{runtime_client_revision, runtime_connection, ClientFailure, NoConnection};

/// The first `runtime-client` revision whose Runtime takes the four requests (Runtime b621056f
/// `contracts/live-view.md`, S0). A Runtime that declares less cannot decode them and drops the
/// connection, so none is sent to it (`NotOpened::RuntimeTooOld`).
pub const LIVE_VIEW_REVISION: u64 = 34;
/// The first revision that knows `window_for` (Runtime `contracts/live-view.md`, "Read-only
/// video windows"). An older Runtime drops the connection on that member.
pub const WINDOW_REVISION: u64 = 47;
/// The first revision with the separate `LiveViewControl` instruction.
pub const CONTROL_REVISION: u64 = 48;
/// The first revision whose `LiveViewControl` takes `take_over_video`, `press` and `presence`
/// (Runtime 5ebf5782 `contracts/live-view.md:296-309`, "Control on the live video"). A Runtime that
/// declares less ends the connection at an action it does not know, and the window with it, so none is
/// sent unless the connected Runtime's own manifest declares it (`live-view.md:306-307`).
pub const VIDEO_CONTROL_REVISION: u64 = 57;
// Each of these but the lease is the default of a key of the settings file (`acui_model::tuning`),
// which the console goes by: `live_view_io_seconds`, `live_view_max_edge`, `live_view_max_fps`,
// `live_view_stale_ms`, `live_view_reopen_gap_seconds`, `live_view_reopen_window_seconds` and
// `live_view_reopen_most`.
/// The view's connection's io timeout and connect bound: one request and its receipt.
pub const LIVE_VIEW_IO: Duration = acui_model::tuning::DEFAULT.live_view_io();
/// The pictures' longest edge, the most the contract allows of the scaled tier
/// (`MAX_LIVE_VIEW_MAX_EDGE`), never scaled up; the most frames a second it allows
/// (`MAX_LIVE_VIEW_FPS`), the owner's sixty; the lease, the contract's default
/// (`DEFAULT_LIVE_VIEW_TTL_MS`), renewed every third of it.
pub const MAX_EDGE: u32 = acui_model::tuning::DEFAULT.live_view_max_edge();
pub const MAX_FPS: u32 = acui_model::tuning::DEFAULT.live_view_max_fps();
pub const TTL_MS: u64 = 6_000;
/// How long the surface's heartbeat may stand still before the console takes its writer for
/// stopped: the Runtime moves it about every 250 ms with or without a frame
/// (`contracts/live-view.md`, "Lease and heartbeat"), so eight beats missed.
pub const HEARTBEAT_STALE: Duration = acui_model::tuning::DEFAULT.live_view_stale();
/// How soon after an open a view of the same device is opened again, and how many opens within
/// `REOPEN_WINDOW` the console makes before it keeps to the stored picture.
pub const REOPEN_GAP: Duration = acui_model::tuning::DEFAULT.live_view_reopen_gap();
pub const REOPEN_WINDOW: Duration = acui_model::tuning::DEFAULT.live_view_reopen_window();
pub const REOPEN_MOST: usize = acui_model::tuning::DEFAULT.live_view_reopen_most();

/// The view the console asks for: pictures of at most `live_view_max_edge` on their longest edge,
/// at most `live_view_max_fps` a second (`MAX_EDGE` and `MAX_FPS` unless the settings file says
/// otherwise), leased `TTL_MS`.
pub fn request() -> LiveViewRequest {
    let tuned = acui_model::tuning::get();
    LiveViewRequest {
        edge: LiveViewEdge::Scaled { max_edge: tuned.live_view_max_edge() },
        max_fps: tuned.live_view_max_fps(),
        ttl_ms: TTL_MS,
        window_for: None,
        // Runtime 0.12.205 (`runtime-client` 54): an iPhone's window is not asked for; without the
        // member such a window stays `live_view_unsupported`, as before.
        ios_window: false,
    }
}

/// Only a control-capable window needs time for the first emulator identity
/// check (up to 22 s). The grant and the input frame keep separate deadlines.
#[cfg_attr(not(windows), allow(dead_code))]
fn window_request(
    instance: InstanceId,
    revision: Result<u64, String>,
) -> Result<(LiveViewRequest, bool), NotOpened> {
    let revision = revision.map_err(NotOpened::RevisionUnread)?;
    if revision < WINDOW_REVISION {
        return Err(NotOpened::RuntimeTooOld(revision));
    }
    let control = revision >= CONTROL_REVISION;
    let mut view = request();
    view.window_for = Some(instance);
    if control {
        view.ttl_ms = actingcommand_contract::MAX_LIVE_VIEW_TTL_MS;
    }
    Ok((view, control))
}

/// Whether a device window acts on its live video (Runtime 5ebf5782 `contracts/live-view.md:306-309`):
/// the settings file turns it on (`switch`, `device_window_video_press`), the connected Runtime's own
/// build manifest declares `runtime-client` 57 (`speaks_57`), the window may be controlled at all
/// (`control`, revision 48), and its open answered `source: stream`. An iPhone's window answers
/// `work` and keeps to captures; so does every window with the switch off.
pub fn video_control(switch: bool, speaks_57: bool, control: bool, source: LiveSource) -> bool {
    switch && speaks_57 && control && source == LiveSource::Stream
}

/// Where a view's frames come from as it opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveSource {
    /// Frames the device's work takes, handed to the view as well.
    Work,
    /// The newest picture of the backend's continuous stream.
    Stream,
    /// Frames taken for the view while no work holds the device.
    Idle,
}

impl LiveSource {
    pub(crate) fn of(source: LiveViewSource) -> Self {
        match source {
            LiveViewSource::Work => Self::Work,
            LiveViewSource::Stream => Self::Stream,
            LiveViewSource::Idle => Self::Idle,
        }
    }
}

/// Why a view is held to fewer frames a second than asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapReason {
    Requested,
    Backend,
    PerformanceLevel,
    WorkCadence,
}

impl CapReason {
    pub(crate) fn of(reason: LiveViewFpsCapReason) -> Self {
        match reason {
            LiveViewFpsCapReason::Requested => Self::Requested,
            LiveViewFpsCapReason::Backend => Self::Backend,
            LiveViewFpsCapReason::PerformanceLevel => Self::PerformanceLevel,
            LiveViewFpsCapReason::WorkCadence => Self::WorkCadence,
        }
    }
}

/// Why a view's own source gives no frame now; a frame another reader takes of the device
/// meanwhile is still shown, but under `HostBusy`, whose cap is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivePause {
    HostBusy,
    InstanceFenced,
    DeviceLent,
    SessionClosed,
    BackendNotStreaming,
    CaptureFailed,
}

/// Why a view is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveEnd {
    Closed,
    Expired,
    ConnectionClosed,
    InstanceRemoved,
    RuntimeStopping,
    StreamFailed,
    GeometryOutgrew,
    InternalFailure,
}

/// What an end leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterEnd {
    /// Open a new view of the device: the old one lapsed, lost its connection, or its frames
    /// grew past its surface (`geometry_outgrew`: "open a new view").
    Reopen,
    /// Keep to the stored picture: the view was closed, its application removed, the Runtime is
    /// stopping, or the view failed.
    FallBack,
}

impl LiveEnd {
    pub fn after(self) -> AfterEnd {
        match self {
            Self::Expired | Self::ConnectionClosed | Self::GeometryOutgrew => AfterEnd::Reopen,
            Self::Closed
            | Self::InstanceRemoved
            | Self::RuntimeStopping
            | Self::StreamFailed
            | Self::InternalFailure => AfterEnd::FallBack,
        }
    }
}

/// A view's state with what it carries, as its surface's header says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveState {
    /// Frames come at the cap.
    Live,
    /// Work holds the device and its backend gives no second reader: frames come only when the
    /// work takes one. `until_unix_ms`: the work's host deadline, an upper bound, never an
    /// estimate of when it ends; since Runtime 0.12.198 (`runtime-client` 45) written while a run
    /// holds the device too, and read only of a Runtime whose manifest declares 45
    /// ([`crate::reads_45`]). The run may end a little after it: it is no hard deadline.
    FollowingWork { until_unix_ms: Option<u64> },
    /// `until_unix_ms`: for `CaptureFailed`, the next try.
    Paused { pause: LivePause, until_unix_ms: Option<u64> },
    Ended { end: LiveEnd },
}

/// What one read of the header found besides the frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveStatus {
    pub state: LiveState,
    /// Frames a second the view is held to now, 0 to 60.
    pub fps_cap: u32,
    pub cap_reason: CapReason,
    pub frames_delivered: u64,
    pub frames_dropped: u64,
}

impl LiveStatus {
    fn idle_without_frames(self) -> bool {
        self.frames_delivered == 0
            && self.frames_dropped == 0
            && self.fps_cap > 0
            && matches!(
                self.state,
                LiveState::Paused {
                    pause: LivePause::SessionClosed | LivePause::BackendNotStreaming,
                    until_unix_ms: None,
                }
            )
    }
}

/// Both real emulators and handsets have physical provenance. A fixture does not.
/// The Runtime still decides whether the binding can supply a window stream.
pub fn window_device(
    kind: crate::workbench::backends::DeviceKind, physical: bool, emulator_on: bool,
) -> bool {
    use crate::workbench::backends::DeviceKind;
    physical && match kind {
        DeviceKind::Handset => true,
        DeviceKind::Emulator => emulator_on,
        DeviceKind::IosHandset => false,
    }
}

/// Whether the view-only window may be offered from an empty preview at all: only while this run
/// checks its Runtime against an installation folder (`place::checked_root`: in root mode the
/// root, from acui.toml the root of a standard pair) and every connection passes that check, the
/// same basis the status read asks its later revisions on (`connected_build::vouching_folder`).
/// The preview's own evidence (`LiveView::watch_empty`) and the window's own connection
/// (`LiveView::open_window`) are still verified against the running build, as before.
pub fn offers_empty_window(checked_root: Option<&Path>) -> bool {
    empty_window_basis(checked_root, crate::CONNECTION_GUARD.get().is_some())
}

/// `offers_empty_window` with the connection check's presence (`guarded`) given.
fn empty_window_basis(checked_root: Option<&Path>, guarded: bool) -> bool {
    crate::connected_build::vouching_folder(checked_root, guarded).is_some()
}

/// Evidence from the ordinary preview, not a grant to open or control a device.
/// The workbench holds only a weak reference: queued UI updates cannot outlive the view.
#[derive(Debug)]
pub struct EmptyPreview {
    owner: crate::RuntimeFacts,
    idle: Mutex<Option<Idle>>,
}

#[derive(Debug)]
struct Idle {
    status: LiveStatus,
    since: Instant,
    moved: Instant,
    heartbeat: u64,
}

impl EmptyPreview {
    #[cfg_attr(not(windows), allow(dead_code))]
    fn new(owner: crate::RuntimeFacts, revision: u64) -> Option<Self> {
        (revision >= WINDOW_REVISION && owner.pid != 0 && !owner.owner_epoch.is_empty())
            .then(|| Self { owner, idle: Mutex::new(None) })
    }

    // A repeated read is not a fresh heartbeat. A gap, even between two identical
    // statuses, ends the interval against which a mouse press was armed.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn observe(&self, sample: Option<(LiveStatus, u64)>, now: Instant) {
        let mut idle = self.idle.lock().expect("preview observation");
        let Some((status, heartbeat)) =
            sample.filter(|(status, beat)| status.idle_without_frames() && *beat != 0)
        else {
            *idle = None;
            return;
        };
        if let Some(span) = idle.as_mut().filter(|span| {
            span.status == status && heartbeat >= span.heartbeat
                && now.saturating_duration_since(span.moved) < acui_model::tuning::get().live_view_stale()
        }) {
            if heartbeat > span.heartbeat {
                span.heartbeat = heartbeat;
                span.moved = now;
            }
        } else {
            *idle = Some(Idle { status, since: now, moved: now, heartbeat });
        }
    }

    /// A continuous idle interval with a moving writer and the same connected owner.
    pub fn idle_since(
        &self, pid: u32, epoch: &str, status: LiveStatus, now: Instant,
    ) -> Option<Instant> {
        if self.owner.pid != pid || self.owner.owner_epoch != epoch {
            return None;
        }
        let idle = self.idle.lock().expect("preview observation");
        let span = idle.as_ref()?;
        (span.status == status && span.moved > span.since
            && now.saturating_duration_since(span.moved) < acui_model::tuning::get().live_view_stale())
            .then_some(span.since)
    }
}

/// A view as its open answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub view_id: u64,
    pub source: LiveSource,
    /// The capture backend the named application's session uses, as the wire spells it.
    pub capture_backend: String,
    pub fps_cap: u32,
    pub cap_reason: CapReason,
    /// The bytes the surface maps.
    pub surface_bytes: u64,
}

/// One frame read whole off the surface: its picture RGBA8, top row first, `width × 4` bytes a
/// row, the same byte order the console's pictures take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFrameRead {
    /// The surface's own number of the frame, from 1.
    pub frame_seq: u64,
    /// One more whenever the sizes, scale or geometry differ from the frame before.
    pub geometry_seq: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub captured_at_unix_ms: u64,
    /// The frame the backend gave, device pixels.
    pub device_width: u32,
    pub device_height: u32,
    /// The logical display in the frame's geometry, in display pixels, when reported.
    pub logical_display: Option<(u32, u32)>,
    /// The frame's own rotation, if reported. No orientation is inferred from the image size.
    pub rotation: Option<CaptureRotation>,
    /// How the captured frame sits on that display. Missing is not identity.
    pub transform: Option<CaptureFrameTransform>,
    /// The ledger identity, for linking a capture. The right to use it stays in the view.
    pub frame_id: Option<String>,
    /// The application whose session took the frame, when the surface names it: any
    /// application of the device may have.
    pub session_alias: Option<String>,
    pub from_stream: bool,
    /// Runtime 0.12.198 (`runtime-client` 45; 75bcaa34 live-view-surface `layout.rs:178-184`): the
    /// run that took the frame, the text of its identifier as the ledger's records spell it, read
    /// out of the slot's bytes 404 to 439 (all zero for none: a frame no run took, a stream's, one
    /// of a Runtime before 0.12.198). Read only of a Runtime whose manifest declares 45.
    pub run_id: Option<String>,
}

/// What the Runtime proved for this grant, not a guess from the video source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub tap: bool,
    pub long_tap: bool,
    pub swipe: bool,
    pub back: bool,
}

/// The queue and the device grant have their own deadlines. Renewing the view extends neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlState {
    Waiting { expires_at_unix_ms: u64 },
    Held { expires_at_unix_ms: u64, capabilities: Capabilities },
}

/// A capture verified against the refresh receipt. Its deadline is for this one frame.
pub struct ControlFrame {
    pub frame: LiveFrameRead,
    pub expires_at_unix_ms: u64,
}

/// Coordinates in the refreshed RGBA picture, after undoing the window's fit and padding.
/// Only the Runtime maps these pixels to the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap { x: u32, y: u32 },
    LongTap { x: u32, y: u32, duration_ms: u64 },
    Swipe { from_x: u32, from_y: u32, to_x: u32, to_y: u32, duration_ms: u64 },
    Back,
}

/// An unknown result locks the window against further input. Never replay the operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlError {
    pub unknown: bool,
    /// The Runtime's receipt was `failed`, not `denied`. On the live video that handed the device
    /// back (Runtime 5ebf5782 `crates/runtime-host/src/host/live_control.rs:1013-1033`), and only a
    /// press's effect is then unknown.
    pub failed: bool,
    pub code: String,
    pub detail: String,
    /// What the refusal's outcome says beside its code, when the receipt carried it.
    pub said: Said,
}

/// The values of a refusal of control on the live video (Runtime 5ebf5782 `contracts/live-view.md:
/// 413-432`): the word beside its code (`live_view_geometry_part`, `live_view_late_cause` or
/// `live_view_video_problem`), which every receipt keeps, and the milliseconds, which only a receipt
/// of full detail does (the coordinator's notes of 01-03, §九 2; a window on the live video asks for
/// it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub part: Option<String>,
    pub limit_ms: Option<u64>,
    pub elapsed_ms: Option<u64>,
    pub required_ms: Option<u64>,
}

/// A press the Runtime made (`pressed`): the grant's end after it, and whether a picture of the
/// frame pressed on is being stored (`picture` `bound`), for the log alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub expires_at_unix_ms: u64,
    pub pictured: bool,
}

/// What `presence` answered (`present`): the grant's end, and whether this call moved it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Present {
    pub expires_at_unix_ms: u64,
    pub renewed: bool,
}

/// What the caller does with each beat of a window's surface read while a request on its live
/// video waits for its answer on the window's one connection, which takes no other request
/// meanwhile: false once it wants no more beats (the window closes, or the surface said it ended).
pub type Watch<'a> = &'a mut dyn FnMut(Result<Tick, NotOpened>) -> bool;

/// Runtime 0.12.198: of a view's state as its surface says it, what the console takes of the Runtime
/// of its owner epoch: the deadline of the run a view follows only where that Runtime declares
/// `runtime-client` 45 (`reads_45`), as every value of that revision; every other state as it is.
pub fn state_read(state: LiveState, reads_45: bool) -> LiveState {
    match state {
        LiveState::FollowingWork { until_unix_ms } => {
            LiveState::FollowingWork { until_unix_ms: until_unix_ms.filter(|_| reads_45) }
        }
        other => other,
    }
}

/// Runtime 0.12.198: when the run a view follows is due to end, by its host's deadline, where the
/// state says one: a time to say "about", never a hard end.
pub fn following_until(state: LiveState) -> Option<u64> {
    match state {
        LiveState::FollowingWork { until_unix_ms } => until_unix_ms,
        LiveState::Live | LiveState::Paused { .. } | LiveState::Ended { .. } => None,
    }
}

/// Why no view was opened, or why an open view stopped: the console keeps to its stored picture
/// and says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotOpened {
    /// The revision is below `LIVE_VIEW_REVISION` (preview) or `WINDOW_REVISION` (window).
    RuntimeTooOld(u64),
    /// The Runtime's declared revision could not be read: nothing sent.
    RevisionUnread(String),
    /// No connection: none was made, or the guard kept it.
    NoConnection(String),
    /// The Runtime answered a request with a refusal, or the request failed.
    Refused(ClientFailure),
    /// The surface could not be opened or read: the step and the system's words.
    Surface(String),
    /// This console's platform maps no surface (the surface's crate is Windows only).
    Platform,
}

impl NotOpened {
    /// The Runtime's refusal code, when there is one.
    pub fn runtime_code(&self) -> Option<&str> {
        match self {
            Self::Refused(failure) => failure.runtime_code.as_deref(),
            _ => None,
        }
    }
}

/// A device window has no automatic retry. Retain the point of failure even
/// if its panel has already been dismissed when the reader finishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowFailure {
    NotSent(NotOpened),
    Denied { code: String, failure: ClientFailure },
    OpenUnknown { request: Option<String>, failure: ClientFailure, related: Option<String> },
    Mapping(MapFailure),
}

/// Opening succeeded. The original mapping error and the result of the one
/// close on that connection are independent facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapFailure {
    pub view_id: u64,
    pub reason: String,
    pub closed: Result<(), ClientFailure>,
}

impl WindowFailure {
    // RuntimeClient validates the receipt and matches its request and correlation.
    // No error code alone proves denial, including Unsupported after a lost header.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn submitted(
        receipt: Option<&actingcommand_contract::RuntimeReceipt>,
        request: Option<String>,
        failure: ClientFailure,
        related: Option<String>,
    ) -> Self {
        use actingcommand_contract::RuntimeReceiptState;
        match receipt {
            Some(r) if r.state() == RuntimeReceiptState::Denied && r.result().is_none() => {
                Self::Denied { code: r.outcome().code().as_str().to_owned(), failure }
            }
            _ => Self::OpenUnknown { request, failure, related },
        }
    }

    pub fn unconfirmed(&self) -> bool {
        matches!(self, Self::OpenUnknown { .. } | Self::Mapping(MapFailure { closed: Err(_), .. }))
    }
}

/// Whether the Runtime may be asked for a view, by its declared `runtime-client` revision.
pub fn runtime_takes_views() -> Result<(), NotOpened> {
    require_revision(LIVE_VIEW_REVISION).map(|_| ())
}

fn require_revision(minimum: u64) -> Result<u64, NotOpened> {
    match runtime_client_revision() {
        Ok(revision) if revision >= minimum => Ok(revision),
        Ok(revision) => Err(NotOpened::RuntimeTooOld(revision)),
        Err(why) => Err(NotOpened::RevisionUnread(why)),
    }
}

/// The view's own connection (actor `ui`, source `ui`, channel `ui`), through the console's one
/// way to connect (`runtime_connection`), so a console in root mode connects only to its root's
/// Runtime. Only Windows maps a surface, so only it opens a view.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn connect(
    root: &Path,
) -> Result<actingcommand_runtime_client::RuntimeClient, NotOpened> {
    connect_as(root, false)
}

/// [`connect`], its receipts of full detail when `full`: a device window's with control on the
/// live video turned on, whose refusals say their milliseconds only so (Runtime 5ebf5782
/// `crates/actingcommand-contract/src/runtime.rs:6204-6214`: codes only for `source: ui` unless the
/// request asks).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn connect_as(
    root: &Path,
    full: bool,
) -> Result<actingcommand_runtime_client::RuntimeClient, NotOpened> {
    let config = RuntimeClientConfig::new(root, RuntimeChannel::Ui, EventActor::Ui, EventSource::Ui)
        .with_io_timeout(acui_model::tuning::get().live_view_io());
    let config = if full { config.with_detail(actingcommand_contract::outcome::Detail::Full) } else { config };
    runtime_connection(config).map_err(|failure| match failure {
        NoConnection::Failed(error) => NotOpened::Refused(ClientFailure::from(error)),
        other => NotOpened::NoConnection(other.console_code().unwrap_or("no_connection").to_owned()),
    })
}

/// When a view's lease wants renewing: every third of it, counted from the open and each renewal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaseClock {
    ttl: Duration,
    renewed: Instant,
}

impl LeaseClock {
    pub fn new(ttl_ms: u64, opened: Instant) -> Self {
        Self { ttl: Duration::from_millis(ttl_ms), renewed: opened }
    }

    pub fn due(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.renewed) >= self.ttl / 3
    }

    pub fn renewed(&mut self, now: Instant) {
        self.renewed = now;
    }
}

/// Whether the surface's writer still beats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    Moving,
    /// The heartbeat stood still for `HEARTBEAT_STALE`: the writer is taken for stopped.
    Stopped,
}

/// Watches the surface's heartbeat by this side's own clock: a value that moves is a writer at
/// work, a still picture included; one that stands still past `HEARTBEAT_STALE` is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeartbeatWatch {
    last: Option<u64>,
    since: Instant,
}

impl HeartbeatWatch {
    pub fn new(now: Instant) -> Self {
        Self { last: None, since: now }
    }

    pub fn see(&mut self, heartbeat_unix_ms: u64, now: Instant) -> Beat {
        if self.last != Some(heartbeat_unix_ms) {
            self.last = Some(heartbeat_unix_ms);
            self.since = now;
            return Beat::Moving;
        }
        if now.saturating_duration_since(self.since) >= acui_model::tuning::get().live_view_stale() {
            Beat::Stopped
        } else {
            Beat::Moving
        }
    }
}

/// Whether the surface's newest whole frame (`latest`, its `frame_seq`, none before the first)
/// is one the console has not shown (`shown`).
pub fn wants_frame(latest: Option<u64>, shown: Option<u64>) -> bool {
    match (latest, shown) {
        (Some(latest), Some(shown)) => latest > shown,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// How soon a device's view is opened again after the last open: not within `REOPEN_GAP`, and
/// not again once `REOPEN_MOST` opens fell within `REOPEN_WINDOW`; a view that shows frames for a
/// whole window lets the count go.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReopenPace {
    opens: Vec<Instant>,
}

/// What the pace allows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reopen {
    Now,
    /// Not before this long from now.
    After(Duration),
    /// Too many opens in the window: keep to the stored picture until the device is chosen again.
    GiveUp,
}

impl ReopenPace {
    /// What the pace allows at `now`.
    pub fn allows(&self, now: Instant) -> Reopen {
        let tuned = acui_model::tuning::get();
        let (gap, window) = (tuned.live_view_reopen_gap(), tuned.live_view_reopen_window());
        let recent: Vec<&Instant> = self
            .opens
            .iter()
            .filter(|at| now.saturating_duration_since(**at) < window)
            .collect();
        if recent.len() >= tuned.live_view_reopen_most() {
            return Reopen::GiveUp;
        }
        match recent.last() {
            Some(last) if now.saturating_duration_since(**last) < gap => {
                Reopen::After(gap - now.saturating_duration_since(**last))
            }
            _ => Reopen::Now,
        }
    }

    /// An open was made at `now`.
    pub fn opened(&mut self, now: Instant) {
        let window = acui_model::tuning::get().live_view_reopen_window();
        self.opens.retain(|at| now.saturating_duration_since(*at) < window);
        self.opens.push(now);
    }

    /// The view showed frames for a whole window: the opens before are forgiven.
    pub fn settled(&mut self) {
        self.opens.clear();
    }
}

#[cfg(windows)]
mod surface;
#[cfg(windows)]
pub use surface::{LiveView, Tick};

#[cfg(not(windows))]
mod elsewhere;
#[cfg(not(windows))]
pub use elsewhere::{LiveView, Tick};

#[cfg(test)]
mod tests;
