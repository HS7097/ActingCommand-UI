// SPDX-License-Identifier: GPL-3.0-only
//! One open view on Windows: its own connection, the surface mapped read-only by name
//! (`actingcommand-live-view-surface`, Runtime b621056f `crates/live-view-surface/src/surface.rs`,
//! `SurfaceReader`), its lease and the watch on its heartbeat.

use std::path::Path;
use std::time::Instant;

use acui_rows::code;
use actingcommand_live_view_surface::{
    EndWord, FpsCapReason, FrameRead, FrameSource, HeaderRead, PauseWord, SurfaceName,
    SurfaceReader, ViewState, ViewStatus,
};
use actingcommand_runtime_client::RuntimeClient;

use super::{
    connect, request, runtime_takes_views, state_read, Beat, CapReason, HeartbeatWatch, LeaseClock,
    LiveEnd, LiveFrameRead, LivePause, LiveSource, LiveState, LiveStatus, NotOpened, Opened, TTL_MS,
};
use crate::reads_45::Reads45;
use crate::{runtime_client_revision, ClientFailure};

/// One view the console opened and follows: dropped, its connection closes and the Runtime ends
/// the view (`connection_closed`); [`LiveView::close`] ends it first.
pub struct LiveView {
    client: RuntimeClient,
    reader: SurfaceReader,
    opened: Opened,
    lease: LeaseClock,
    heartbeat: HeartbeatWatch,
    shown: Option<u64>,
    /// Runtime 0.12.198: the Runtime of this view's owner epoch declares `runtime-client` 45, so
    /// the run a frame is of and the deadline of the run the view follows are read.
    reads_45: bool,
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
        let opened = client
            .open_live_view(alias, request())
            .map_err(|error| NotOpened::Refused(ClientFailure::from(error)))?;
        let name = SurfaceName::parse(&opened.surface.name)
            .map_err(|error| NotOpened::Surface(format!("name: {error:?}")))?;
        let reader = match SurfaceReader::open(&name) {
            Ok(reader) => reader,
            Err(error) => {
                // The view stays the Runtime's until its connection closes: close it now, and say
                // so when even that fails (the connection's end ends it then).
                let closed = match client.close_live_view(opened.view_id) {
                    Ok(_) => String::from("closed"),
                    Err(close) => format!("not closed: {:?}", ClientFailure::from(close)),
                };
                return Err(NotOpened::Surface(format!("open: {error:?}; the view {closed}")));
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
            lease: LeaseClock::new(TTL_MS, now),
            heartbeat: HeartbeatWatch::new(now),
            shown: None,
            reads_45,
        })
    }

    /// The view as its open answered it.
    pub fn opened(&self) -> &Opened {
        &self.opened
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
            Ok(HeaderRead::NotRead) => return Ok(Tick::NotRead),
            Err(error) => return Err(NotOpened::Surface(format!("header: {error:?}"))),
        };
        let mut status =
            status_of(&header.status, header.frames_delivered, header.frames_dropped);
        status.state = state_read(status.state, self.reads_45);
        let beat = self.heartbeat.see(header.heartbeat_unix_ms, now);
        let mut frame = None;
        if super::wants_frame(header.latest_frame_seq, self.shown) {
            match self.reader.read_latest() {
                Ok(FrameRead::Frame(read)) => {
                    self.shown = Some(read.frame_seq);
                    frame = Some(LiveFrameRead {
                        frame_seq: read.frame_seq,
                        geometry_seq: read.geometry_seq,
                        width: read.meta.image.width(),
                        height: read.meta.image.height(),
                        captured_at_unix_ms: read.meta.captured_at_unix_ms,
                        device_width: read.meta.device.width(),
                        device_height: read.meta.device.height(),
                        session_alias: read.meta.session_alias.clone(),
                        from_stream: read.meta.source == FrameSource::Stream,
                        run_id: read.meta.run_id.filter(|_| self.reads_45).map(|run| run.text()),
                        pixels: read.pixels,
                    });
                }
                Ok(FrameRead::NoFrameYet | FrameRead::NotRead(_)) => {}
                Err(error) => return Err(NotOpened::Surface(format!("frame: {error:?}"))),
            }
        }
        Ok(Tick::Read { status, beat, frame })
    }

    /// Ends the view: the Runtime's count of the frames it wrote and left out, or why the close
    /// failed (the view ends all the same when the connection drops with this).
    pub fn close(self) -> Result<(u64, u64), ClientFailure> {
        let closed =
            self.client.close_live_view(self.opened.view_id).map_err(ClientFailure::from)?;
        Ok((closed.frames_delivered, closed.frames_dropped))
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
