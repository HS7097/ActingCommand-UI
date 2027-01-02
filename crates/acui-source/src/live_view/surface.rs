// SPDX-License-Identifier: GPL-3.0-only
//! One open view on Windows: its own connection, the surface mapped read-only by name
//! (`actingcommand-live-view-surface`, Runtime b621056f `crates/live-view-surface/src/surface.rs`,
//! `SurfaceReader`), its lease and the watch on its heartbeat.

use std::path::Path;
use std::sync::{Arc, Weak};
use std::time::Instant;

use acui_rows::code;
use acui_rows::outcome::CONSOLE_RUNTIME_OWNER_CHANGED;
use actingcommand_contract::{LiveViewOpened, LiveViewRequest};
use actingcommand_live_view_surface::{
    EndWord, FpsCapReason, FrameRead, FrameSource, HeaderRead, LiveFrame, PauseWord, SurfaceName,
    SurfaceReader, ViewState, ViewStatus,
};
use actingcommand_runtime_client::RuntimeClient;

use super::{
    connect, connect_as, request, runtime_takes_views, state_read, video_control, window_request, Beat,
    CapReason, EmptyPreview, HeartbeatWatch, LeaseClock, LiveEnd, LiveFrameRead, LivePause, LiveSource,
    LiveState, LiveStatus, MapFailure, NotOpened, Opened, WindowFailure, VIDEO_CONTROL_REVISION,
};
use crate::reads_45::Reads45;
use crate::workbench::InstanceKey;
use crate::{runtime_client_revision, ClientFailure};

mod control;
use control::Window;

/// One view the console opened and follows: dropped, its connection closes and the Runtime ends
/// the view (`connection_closed`); [`LiveView::close`] ends it first.
pub struct LiveView {
    client: RuntimeClient,
    reader: SurfaceReader,
    opened: Opened,
    lease: LeaseClock,
    heartbeat: HeartbeatWatch,
    empty: Option<Arc<EmptyPreview>>,
    shown: Option<u64>,
    /// Runtime 0.12.198: the Runtime of this view's owner epoch declares `runtime-client` 45, so
    /// the run a frame is of and the deadline of the run the view follows are read.
    reads_45: bool,
    /// Only stream pictures go through the video path of a separate window.
    video_only: bool,
    /// Present only for a window opened on a Runtime that advertises control.
    control: Option<Window>,
    /// The window acts on its live video (`super::video_control`): its takeover is `take_over_video`,
    /// and while held its video goes on.
    video: bool,
}

/// What one beat of a view found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tick {
    /// The header was read: its status, whether its writer still beats, and the newest frame
    /// when it is one not shown yet and was read whole.
    Read { status: LiveStatus, beat: Beat, frame: Option<LiveFrameRead> },
    /// The writer was changing the status or the slot: nothing this beat.
    NotRead,
}

impl LiveView {
    /// Opens a view of the device of the application `alias` and maps its surface. Nothing is
    /// sent to a Runtime that does not take views (`runtime_takes_views`). Whether the values of
    /// `runtime-client` 45 are read is judged by `reads_45`, once per owner epoch.
    pub fn open(
        root: &Path,
        alias: &str,
        now: Instant,
        reads_45: &mut Reads45,
    ) -> Result<Self, NotOpened> {
        runtime_takes_views()?;
        let client = connect(root)?;
        let epoch = code(&client.runtime_info().owner_epoch());
        let reads_45 = reads_45.asks(&epoch, runtime_client_revision);
        let request = request();
        let opened = client.open_live_view(alias, request)
            .map_err(|error| NotOpened::Refused(ClientFailure::from(error)))?;
        Self::map_view(client, opened, request, now, reads_45, None, false).map_err(|failure| {
            let closed = match failure.closed {
                Ok(()) => String::from("closed"),
                Err(close) => format!("close unconfirmed: {close:?}"),
            };
            NotOpened::Surface(format!("{}; the view {closed}", failure.reason))
        })
    }

    /// A video window starts in watch mode on a fresh connection, bound to the application
    /// selected in Status. If the window closed during verification, request no video.
    pub fn open_window(
        root: &Path,
        alias: &str,
        key: InstanceKey,
        epoch: &str,
        still_open: impl FnOnce() -> bool,
    ) -> Result<Option<Self>, WindowFailure> {
        // With control on the live video turned on, the window's receipts are of full detail, so that
        // a refusal says its milliseconds; with it off the window asks as it always did.
        let switch = acui_model::tuning::get().device_window_video_press();
        let client = connect_as(root, switch).map_err(WindowFailure::NotSent)?;
        if epoch.is_empty() || code(&client.runtime_info().owner_epoch()) != epoch {
            return Err(WindowFailure::NotSent(NotOpened::NoConnection(
                CONSOLE_RUNTIME_OWNER_CHANGED.to_owned(),
            )));
        }
        // A legacy state root can point somewhere other than the configured
        // executable. Never probe that Runtime with a newer window request.
        let id = key.instance_id();
        let build = crate::connected_build::ConnectedBuild::verify(&client, None);
        let speaks_57 = build.as_ref().is_ok_and(|build| build.includes_client(VIDEO_CONTROL_REVISION));
        let revision = build.map(|build| build.client);
        let (request, supports_control) = window_request(id, revision).map_err(WindowFailure::NotSent)?;
        let control = supports_control.then(|| Window::new(alias, id));
        if !still_open() {
            return Ok(None);
        }
        let now = Instant::now();
        let opened = client.open_live_view(alias, request).map_err(|error| {
            let receipt = error.received_receipt();
            let request_id = receipt.map(|r| r.request_id())
                .or_else(|| error.receipt_header_io()?.request_id().copied());
            // Keep the original header failure when the client wraps it. The code
            // is diagnostic only; only the matched receipt can establish denial.
            let related = error.outcome().causes().first()
                .map(|link| link.outcome().code().as_str().to_owned());
            WindowFailure::submitted(
                receipt, request_id.as_ref().map(code), ClientFailure::from(error.clone()), related,
            )
        })?;
        let video = video_control(switch, speaks_57, control.is_some(), LiveSource::of(opened.source));
        Self::map_view(client, opened, request, now, true, control, video)
            .map(Some)
            .map_err(WindowFailure::Mapping)
    }

    fn map_view(
        client: RuntimeClient,
        opened: LiveViewOpened,
        request: LiveViewRequest,
        now: Instant,
        reads_45: bool,
        control: Option<Window>,
        video: bool,
    ) -> Result<Self, MapFailure> {
        let video_only = request.window_for.is_some();
        let reader = match SurfaceName::parse(&opened.surface.name)
            .map_err(|error| format!("name: {error:?}"))
            .and_then(|name| SurfaceReader::open(&name).map_err(|error| format!("open: {error:?}")))
        {
            Ok(reader) => reader,
            Err(error) => {
                // The view stays the Runtime's until its connection closes: close it now, and say
                // so when even that fails (the connection's end ends it then).
                let closed = close_view(&client, opened.view_id, video_only).map(|_| ());
                return Err(MapFailure { view_id: opened.view_id, reason: error, closed });
            }
        };
        let opened = Opened {
            view_id: opened.view_id,
            source: LiveSource::of(opened.source),
            capture_backend: backend_word(&opened.capture_backend),
            fps_cap: opened.fps_cap,
            cap_reason: CapReason::of(opened.fps_cap_reason),
            surface_bytes: opened.surface.bytes,
        };
        Ok(Self {
            client,
            reader,
            opened,
            lease: LeaseClock::new(request.ttl_ms, now),
            heartbeat: HeartbeatWatch::new(now),
            empty: None,
            shown: None,
            reads_45,
            video_only,
            control,
            video,
        })
    }

    /// Whether this window acts on its live video (`super::video_control`), as it opened.
    pub fn video_control(&self) -> bool {
        self.video && self.control.is_some()
    }

    /// The view as its open answered it.
    pub fn opened(&self) -> &Opened {
        &self.opened
    }

    /// Only on a change to idle in an ordinary preview. Verify its actual connection
    /// locally; opening a window still checks its own, independent connection.
    pub fn watch_empty(&mut self, status: LiveStatus) -> Result<Option<Weak<EmptyPreview>>, String> {
        if self.video_only || self.shown.is_some() || !status.idle_without_frames()
            || crate::CONNECTION_GUARD.get().is_none()
        {
            return Ok(None);
        }
        if self.empty.is_none() {
            let build = crate::connected_build::ConnectedBuild::verify(&self.client, None)?;
            let owner = crate::RuntimeFacts::of(self.client.runtime_info());
            self.empty = EmptyPreview::new(owner, build.client).map(Arc::new);
        }
        Ok(self.empty.as_ref().map(Arc::downgrade))
    }

    /// Renews the lease when a third of it has passed: the Runtime's refusal (a view it no longer
    /// knows on this connection) is the caller's to end the view on.
    pub fn renew_if_due(&mut self, now: Instant) -> Result<bool, ClientFailure> {
        if !self.lease.due(now) {
            return Ok(false);
        }
        self.client.renew_live_view(self.opened.view_id).map_err(ClientFailure::from)?;
        self.lease.renewed(now);
        Ok(true)
    }

    /// One beat: the header, and the newest frame when it is one not shown yet. A frame read is
    /// counted shown: the caller shows it or lets it go.
    pub fn tick(&mut self, now: Instant) -> Result<Tick, NotOpened> {
        let header = match self.reader.read_header() {
            Ok(HeaderRead::Read(header)) => header,
            Ok(HeaderRead::NotRead) => {
                if let Some(empty) = &self.empty {
                    empty.observe(None, now);
                }
                return Ok(Tick::NotRead);
            }
            Err(error) => return Err(NotOpened::Surface(format!("header: {error:?}"))),
        };
        let mut status =
            status_of(&header.status, header.frames_delivered, header.frames_dropped);
        status.state = state_read(status.state, self.reads_45);
        let beat = self.heartbeat.see(header.heartbeat_unix_ms, now);
        if let Some(empty) = &self.empty {
            let vacant = beat == Beat::Moving && header.latest_frame_seq.is_none() && self.shown.is_none();
            empty.observe(vacant.then_some((status, header.heartbeat_unix_ms)), now);
        }
        // A grant on captures switches this window alone to explicit captures. Only refresh_control
        // can deliver one for input. Watching and waiting still accept only video pictures, and so
        // does a grant on the live video, whose video goes on (`contracts/live-view.md:315-316`).
        if self.control.as_ref().is_some_and(Window::on_captures) {
            if matches!(
                status.state,
                LiveState::FollowingWork { until_unix_ms: None } | LiveState::Ended { .. }
            ) {
                return Ok(Tick::Read { status, beat, frame: None });
            }
            return Err(NotOpened::Surface("window no longer holds control".to_owned()));
        }
        if self.video_only && matches!(status.state, LiveState::FollowingWork { .. }) {
            return Err(NotOpened::Surface("video window reported following_work".to_owned()));
        }
        let mut frame = None;
        if super::wants_frame(header.latest_frame_seq, self.shown) {
            match self.reader.read_latest() {
                Ok(FrameRead::Frame(read)) => {
                    if self.video_only && read.meta.source != FrameSource::Stream {
                        return Err(NotOpened::Surface("non-stream frame in video window".to_owned()));
                    }
                    self.shown = Some(read.frame_seq);
                    frame = Some(frame_of(*read, self.reads_45));
                }
                Ok(FrameRead::NoFrameYet | FrameRead::NotRead(_)) => {}
                Err(error) => return Err(NotOpened::Surface(format!("frame: {error:?}"))),
            }
        }
        Ok(Tick::Read { status, beat, frame })
    }

    /// Ends the view and any grant in a single request (Runtime `host/requests.rs`,
    /// `CloseLiveView`). Connection teardown owns cleanup even on a lost receipt.
    pub fn close(self) -> Result<(u64, u64), ClientFailure> {
        close_view(&self.client, self.opened.view_id, self.video_only)
    }
}

fn close_view(
    client: &RuntimeClient,
    view_id: u64,
    device_window: bool,
) -> Result<(u64, u64), ClientFailure> {
    // Only the preview may use the legacy compatibility path. A window's original
    // connection is dropped by the caller even when handback was not confirmed.
    let closed = if device_window {
        // This API requires a Completed close receipt for this exact view id.
        client.close_device_window(view_id)
    } else {
        client.close_live_view(view_id)
    }
    .map_err(ClientFailure::from)?;
    Ok((closed.frames_delivered, closed.frames_dropped))
}

fn frame_of(read: LiveFrame, reads_45: bool) -> LiveFrameRead {
    let meta = read.meta;
    LiveFrameRead {
        frame_seq: read.frame_seq,
        geometry_seq: read.geometry_seq,
        width: meta.image.width(),
        height: meta.image.height(),
        captured_at_unix_ms: meta.captured_at_unix_ms,
        device_width: meta.device.width(),
        device_height: meta.device.height(),
        logical_display: meta.geometry.map(|g| (g.logical_display.width(), g.logical_display.height())),
        rotation: meta.geometry.and_then(|g| g.rotation),
        transform: meta.geometry.and_then(|g| g.transform),
        frame_id: meta.frame_id.filter(|_| reads_45).map(|id| id.text()),
        session_alias: meta.session_alias,
        from_stream: meta.source == FrameSource::Stream,
        run_id: meta.run_id.filter(|_| reads_45).map(|id| id.text()),
        pixels: read.pixels,
    }
}

/// The capture backend's word, as the wire spells it.
fn backend_word(backend: &actingcommand_contract::RuntimeCaptureBackend) -> String {
    match serde_json::to_value(backend) {
        Ok(serde_json::Value::String(word)) => word,
        _ => format!("{backend:?}"),
    }
}

fn status_of(status: &ViewStatus, delivered: u64, dropped: u64) -> LiveStatus {
    let state = match status.state {
        ViewState::Live => LiveState::Live,
        ViewState::FollowingWork { until_unix_ms } => LiveState::FollowingWork { until_unix_ms },
        ViewState::Paused { pause, until_unix_ms } => {
            LiveState::Paused { pause: pause_of(pause), until_unix_ms }
        }
        ViewState::Ended { end } => LiveState::Ended { end: end_of(end) },
    };
    LiveStatus {
        state,
        fps_cap: status.fps_cap,
        cap_reason: cap_of(status.fps_cap_reason),
        frames_delivered: delivered,
        frames_dropped: dropped,
    }
}

fn pause_of(pause: PauseWord) -> LivePause {
    match pause {
        PauseWord::HostBusy => LivePause::HostBusy,
        PauseWord::InstanceFenced => LivePause::InstanceFenced,
        PauseWord::DeviceLent => LivePause::DeviceLent,
        PauseWord::SessionClosed => LivePause::SessionClosed,
        PauseWord::BackendNotStreaming => LivePause::BackendNotStreaming,
        PauseWord::CaptureFailed => LivePause::CaptureFailed,
    }
}

fn end_of(end: EndWord) -> LiveEnd {
    match end {
        EndWord::Closed => LiveEnd::Closed,
        EndWord::Expired => LiveEnd::Expired,
        EndWord::ConnectionClosed => LiveEnd::ConnectionClosed,
        EndWord::InstanceRemoved => LiveEnd::InstanceRemoved,
        EndWord::RuntimeStopping => LiveEnd::RuntimeStopping,
        EndWord::StreamFailed => LiveEnd::StreamFailed,
        EndWord::GeometryOutgrew => LiveEnd::GeometryOutgrew,
        EndWord::InternalFailure => LiveEnd::InternalFailure,
    }
}

fn cap_of(reason: FpsCapReason) -> CapReason {
    match reason {
        FpsCapReason::Requested => CapReason::Requested,
        FpsCapReason::Backend => CapReason::Backend,
        FpsCapReason::PerformanceLevel => CapReason::PerformanceLevel,
        FpsCapReason::WorkCadence => CapReason::WorkCadence,
    }
}
