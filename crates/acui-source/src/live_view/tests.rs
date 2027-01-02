// SPDX-License-Identifier: GPL-3.0-only
//! What the console makes of a view's words, on every platform.

use std::time::{Duration, Instant};

use actingcommand_contract::{
    LiveViewEdge, LiveViewFpsCapReason, LiveViewSource, DEFAULT_LIVE_VIEW_TTL_MS, MAX_LIVE_VIEW_FPS,
    MAX_LIVE_VIEW_MAX_EDGE,
};

use super::*;

#[test]
fn the_request_is_the_largest_scaled_view_at_sixty_frames_and_the_default_lease() {
    let asked = request();
    assert_eq!(asked.edge, LiveViewEdge::Scaled { max_edge: MAX_LIVE_VIEW_MAX_EDGE });
    assert_eq!(asked.max_fps, MAX_LIVE_VIEW_FPS);
    assert_eq!(asked.ttl_ms, DEFAULT_LIVE_VIEW_TTL_MS);
    assert_eq!(asked.validate(), Ok(()));
}

#[test]
fn only_a_video_window_sends_the_selected_instance() {
    let id = serde_json::json!("instance_0123456789abcdef0123456789abcdef");
    let instance = serde_json::from_value(id.clone()).expect("instance id");
    assert!(matches!(window_request(instance, Ok(46)), Err(NotOpened::RuntimeTooOld(46))));
    assert!(matches!(window_request(instance, Err("unknown".into())), Err(NotOpened::RevisionUnread(_))));
    let (window, control) = window_request(instance, Ok(47)).expect("video");
    assert!(!control);
    assert_eq!(window.validate(), Ok(()));
    let preview = serde_json::to_value(request()).expect("preview request");
    assert!(preview.get("window_for").is_none());
    let mut sent = serde_json::to_value(window).expect("video window request");
    assert_eq!(sent.as_object_mut().expect("object").remove("window_for"), Some(id));
    assert_eq!(sent, preview);
    let (window, control) = window_request(instance, Ok(48)).expect("control capable");
    assert!(control);
    assert_eq!(window.window_for, Some(instance));
    assert_eq!(window.validate(), Ok(()));
    let now = Instant::now();
    let lease = LeaseClock::new(window.ttl_ms, now);
    assert!(!lease.due(now + Duration::from_millis(9_999)));
    assert!(lease.due(now + Duration::from_secs(10)));
}

#[test]
fn a_lease_is_renewed_every_third_of_it() {
    let opened = Instant::now();
    let mut lease = LeaseClock::new(6_000, opened);
    assert!(!lease.due(opened));
    assert!(!lease.due(opened + Duration::from_millis(1_999)));
    assert!(lease.due(opened + Duration::from_millis(2_000)));
    lease.renewed(opened + Duration::from_millis(2_100));
    assert!(!lease.due(opened + Duration::from_millis(4_000)));
    assert!(lease.due(opened + Duration::from_millis(4_100)));
}

#[test]
fn a_heartbeat_that_moves_is_a_writer_at_work_and_one_still_past_two_seconds_is_not() {
    let start = Instant::now();
    let mut watch = HeartbeatWatch::new(start);
    assert_eq!(watch.see(1_000, start), Beat::Moving);
    // A still picture: no frame, the heartbeat moves.
    assert_eq!(watch.see(1_250, start + Duration::from_millis(250)), Beat::Moving);
    assert_eq!(watch.see(1_250, start + Duration::from_millis(2_000)), Beat::Moving);
    assert_eq!(watch.see(1_250, start + Duration::from_millis(2_250)), Beat::Stopped);
    // It moves again: at work again.
    assert_eq!(watch.see(1_500, start + Duration::from_millis(2_300)), Beat::Moving);
}

/// The owner's everyday console opens from acui.toml with a standard pair: an empty preview
/// offers its view-only window there as in root mode, on the basis the status read asks by. A
/// pair that is no standard root's, or a run whose connections are not checked, offers none.
#[test]
fn an_empty_preview_offers_its_window_in_root_mode_and_for_a_standard_pair_only() {
    use crate::place::{checked_root, PathsFrom};
    use std::path::{Path, PathBuf};
    let root = if cfg!(windows) { PathBuf::from(r"X:\Installs\Ours") } else { PathBuf::from("/installs/Ours") };
    let config = root.join("actingd.config.json");
    let exe = root.join("runtime").join("actingcommand-actingd.exe");
    let same = |one: &Path, other: &Path| one == other;
    let rooted = checked_root(PathsFrom::Root(root.as_path()), &same);
    let paired = checked_root(PathsFrom::Legacy { config: Some(config.as_path()), exe: Some(exe.as_path()) }, &same);
    for checked in [&rooted, &paired] {
        assert!(empty_window_basis(checked.as_deref(), true), "{checked:?}");
        assert!(!empty_window_basis(checked.as_deref(), false), "{checked:?} without the connection check");
    }
    let tools = root.join("tools").join("actingcommand-actingd.exe");
    let other_config = root.join("other.config.json");
    for (named, program) in [
        (Some(config.as_path()), Some(tools.as_path())),
        (Some(other_config.as_path()), Some(exe.as_path())),
        (None, Some(exe.as_path())),
    ] {
        let checked = checked_root(PathsFrom::Legacy { config: named, exe: program }, &same);
        assert_eq!(checked, None, "{named:?} {program:?}");
        assert!(!empty_window_basis(checked.as_deref(), true), "{named:?} {program:?}");
    }
}

#[test]
fn an_idle_preview_needs_the_connected_owner_and_a_continuously_moving_writer() {
    use crate::workbench::backends::DeviceKind;
    assert!(window_device(DeviceKind::Emulator, true, true));
    assert!(window_device(DeviceKind::Handset, true, false));
    assert!(!window_device(DeviceKind::IosHandset, true, false));
    assert!(!window_device(DeviceKind::Emulator, false, true));
    assert!(!window_device(DeviceKind::Emulator, true, false));

    let owner = crate::RuntimeFacts { pid: 7, owner_epoch: "owner".into() };
    assert!(EmptyPreview::new(owner.clone(), 46).is_none());
    assert!(EmptyPreview::new(crate::RuntimeFacts { pid: 0, ..owner.clone() }, 48).is_none());
    let start = Instant::now();
    let later = start + Duration::from_millis(250);
    let status = LiveStatus {
        state: LiveState::Paused { pause: LivePause::SessionClosed, until_unix_ms: None },
        fps_cap: 30,
        cap_reason: CapReason::Requested,
        frames_delivered: 0,
        frames_dropped: 0,
    };
    let preview = EmptyPreview::new(owner, 47).expect("window support");
    let offer = |now| preview.idle_since(7, "owner", status, now);
    preview.observe(Some((status, 1)), start);
    preview.observe(Some((status, 1)), later);
    assert_eq!(offer(later), None);
    preview.observe(Some((status, 2)), later);
    assert_eq!(offer(later), Some(start));
    assert_eq!(preview.idle_since(8, "owner", status, later), None);
    assert_eq!(preview.idle_since(7, "other", status, later), None);
    let stale = later + HEARTBEAT_STALE;
    assert_eq!(offer(stale), None);
    preview.observe(Some((status, 3)), stale);
    assert_eq!(offer(stale), None);
    preview.observe(Some((status, 4)), stale + Duration::from_millis(250));
    assert_eq!(offer(stale + Duration::from_millis(250)), Some(stale));
}

#[test]
fn a_view_only_click_cannot_cross_a_fault_a_frame_or_an_interrupted_preview() {
    use acui_model::window_gesture::mouse_edge;

    let owner = crate::RuntimeFacts { pid: 7, owner_epoch: "owner".into() };
    let preview = EmptyPreview::new(owner, 48).expect("window support");
    let paused = |pause| LiveState::Paused { pause, until_unix_ms: None };
    let idle = LiveStatus {
        state: paused(LivePause::BackendNotStreaming),
        fps_cap: 30,
        cap_reason: CapReason::Requested,
        frames_delivered: 0,
        frames_dropped: 0,
    };
    let start = Instant::now();
    let at = |step: u64| start + Duration::from_millis(step * 100);
    let key = |step| preview.idle_since(7, "owner", idle, at(step));
    let mut pending = None;
    preview.observe(Some((idle, 1)), at(0));
    preview.observe(Some((idle, 2)), at(1));
    assert_eq!(mouse_edge(&mut pending, 0, true, true, key(1), ()), None);
    assert_eq!(mouse_edge(&mut pending, 0, true, false, key(1), ()), Some((start, ())));
    assert_eq!(mouse_edge(&mut pending, 0, true, false, key(1), ()), None);
    for (finger, left) in [(1, true), (0, false)] {
        assert_eq!(mouse_edge(&mut pending, finger, left, true, key(1), ()), None);
        assert_eq!(mouse_edge(&mut pending, 0, true, false, key(1), ()), None);
    }
    for state in [
        LiveState::Live,
        LiveState::FollowingWork { until_unix_ms: None },
        paused(LivePause::HostBusy),
        paused(LivePause::DeviceLent),
        paused(LivePause::InstanceFenced),
        paused(LivePause::CaptureFailed),
        LiveState::Ended { end: LiveEnd::Expired },
    ] {
        assert!(!LiveStatus { state, ..idle }.idle_without_frames());
    }
    assert!(!LiveStatus { fps_cap: 0, ..idle }.idle_without_frames());
    assert!(!LiveStatus { frames_dropped: 1, ..idle }.idle_without_frames());
    assert_eq!(mouse_edge(&mut pending, 0, true, true, key(1), ()), None);
    preview.observe(None, at(2));
    assert_eq!(key(2), None);
    preview.observe(Some((idle, 3)), at(3));
    preview.observe(Some((idle, 4)), at(4));
    assert_eq!(key(4), Some(at(3)));
    assert_eq!(mouse_edge(&mut pending, 0, true, false, key(4), ()), None);
    assert_eq!(mouse_edge(&mut pending, 0, true, true, key(4), ()), None);
    preview.observe(Some((LiveStatus { frames_delivered: 1, ..idle }, 5)), at(5));
    assert_eq!(key(5), None);
    assert_eq!(mouse_edge(&mut pending, 0, true, false, key(5), ()), None);
}

#[test]
fn only_a_frame_newer_than_the_one_shown_is_read() {
    assert!(!wants_frame(None, None));
    assert!(wants_frame(Some(1), None));
    assert!(!wants_frame(Some(4), Some(4)));
    assert!(wants_frame(Some(5), Some(4)));
    // A new view counts from 1 again: the caller starts its count anew with it.
    assert!(!wants_frame(Some(1), Some(4)));
}

#[test]
fn an_end_reopens_only_what_lapsed_lost_its_connection_or_outgrew_its_surface() {
    for end in [LiveEnd::Expired, LiveEnd::ConnectionClosed, LiveEnd::GeometryOutgrew] {
        assert_eq!(end.after(), AfterEnd::Reopen, "{end:?}");
    }
    for end in [
        LiveEnd::Closed,
        LiveEnd::InstanceRemoved,
        LiveEnd::RuntimeStopping,
        LiveEnd::StreamFailed,
        LiveEnd::InternalFailure,
    ] {
        assert_eq!(end.after(), AfterEnd::FallBack, "{end:?}");
    }
}

#[test]
fn a_view_is_opened_again_after_a_gap_and_not_a_fourth_time_in_a_minute() {
    let start = Instant::now();
    let mut pace = ReopenPace::default();
    assert_eq!(pace.allows(start), Reopen::Now);
    pace.opened(start);
    assert_eq!(pace.allows(start + Duration::from_secs(2)), Reopen::After(Duration::from_secs(3)));
    let second = start + REOPEN_GAP;
    assert_eq!(pace.allows(second), Reopen::Now);
    pace.opened(second);
    let third = second + REOPEN_GAP;
    pace.opened(third);
    assert_eq!(pace.allows(third + REOPEN_GAP), Reopen::GiveUp);
    // Past the window the oldest open no longer counts.
    assert_eq!(pace.allows(start + REOPEN_WINDOW), Reopen::Now);
    // A view that showed frames a whole window forgives the opens before.
    pace.settled();
    assert_eq!(pace.allows(third + REOPEN_GAP), Reopen::Now);
}

#[test]
fn the_open_answers_words_map_one_to_one() {
    assert_eq!(LiveSource::of(LiveViewSource::Work), LiveSource::Work);
    assert_eq!(LiveSource::of(LiveViewSource::Stream), LiveSource::Stream);
    assert_eq!(LiveSource::of(LiveViewSource::Idle), LiveSource::Idle);
    assert_eq!(LiveViewSource::ALL.len(), 3);
    assert_eq!(CapReason::of(LiveViewFpsCapReason::Requested), CapReason::Requested);
    assert_eq!(CapReason::of(LiveViewFpsCapReason::Backend), CapReason::Backend);
    assert_eq!(
        CapReason::of(LiveViewFpsCapReason::PerformanceLevel),
        CapReason::PerformanceLevel
    );
    assert_eq!(CapReason::of(LiveViewFpsCapReason::WorkCadence), CapReason::WorkCadence);
    assert_eq!(LiveViewFpsCapReason::ALL.len(), 4);
}

#[test]
fn only_a_denial_or_a_confirmed_close_settles_a_submitted_window_failure() {
    let error = ClientFailure {
        code: "runtime_operation_unsupported",
        operation: "live_view_open",
        runtime_code: None,
        host: None,
    };
    assert!(!WindowFailure::NotSent(NotOpened::RuntimeTooOld(46)).unconfirmed());
    // A disconnect before the reply can be reported as unsupported by the client.
    let dropped = WindowFailure::submitted(
        None, None, error.clone(), Some("runtime_receipt_header_failed".into()),
    );
    assert!(dropped.unconfirmed());
    assert!(matches!(dropped, WindowFailure::OpenUnknown { related: Some(code), .. }
        if code == "runtime_receipt_header_failed"));
    let receipt = |state: &str| {
        let receipt: actingcommand_contract::RuntimeReceipt = serde_json::from_value(serde_json::json!({
            "schema_version": "actingcommand.runtime.receipt.v2",
            "request_id": "request_0000000000000001000000000000002a",
            "correlation_id": "correlation_0000000000000001000000000000002b",
            "state": state,
            "outcome": {
                "schema_version": "actingcommand.outcome.v1",
                "code": "live_view_unsupported", "category": "error",
                "values": {"runtime_code": "invalid_request", "host_halted": false}
            }
        })).expect("typed receipt");
        receipt.validate().expect("valid receipt");
        receipt
    };
    let denial = WindowFailure::submitted(Some(&receipt("denied")), None, error.clone(), None);
    assert!(!denial.unconfirmed());
    assert!(matches!(denial, WindowFailure::Denied { code, .. } if code == "live_view_unsupported"));
    assert!(WindowFailure::submitted(Some(&receipt("failed")), None, error.clone(), None).unconfirmed());

    let mapping = |closed| WindowFailure::Mapping(MapFailure {
        view_id: 3, reason: "could not map".to_owned(), closed,
    });
    assert!(!mapping(Ok(())).unconfirmed());
    let unknown = mapping(Err(ClientFailure {
        code: "runtime_receipt_read_failed", operation: "live_view_close", ..error
    }));
    assert!(unknown.unconfirmed());
    assert!(matches!(unknown, WindowFailure::Mapping(MapFailure { reason, closed: Err(close), .. })
        if reason == "could not map" && close.code == "runtime_receipt_read_failed"));
}

#[test]
fn a_refusal_keeps_the_runtime_s_code() {
    let refused = NotOpened::Refused(ClientFailure {
        code: "runtime_request_rejected",
        operation: "live_view_open",
        runtime_code: Some("live_view_streams_exhausted".to_owned()),
        host: None,
    });
    assert_eq!(refused.runtime_code(), Some("live_view_streams_exhausted"));
    assert_eq!(NotOpened::RuntimeTooOld(31).runtime_code(), None);
    assert_eq!(NotOpened::Platform.runtime_code(), None);
}

/// Runtime 0.12.198 (`runtime-client` 45): the deadline of the run a view follows is read of a
/// Runtime that declares 45 only, and said as "about" that time; no other state has one.
#[test]
fn the_deadline_of_a_followed_run_is_read_of_45_only() {
    let following = LiveState::FollowingWork { until_unix_ms: Some(1_766_000_600_000) };
    assert_eq!(state_read(following, true), following);
    assert_eq!(following_until(state_read(following, true)), Some(1_766_000_600_000));
    assert_eq!(
        state_read(following, false),
        LiveState::FollowingWork { until_unix_ms: None }
    );
    assert_eq!(following_until(state_read(following, false)), None);
    let paused = LiveState::Paused { pause: LivePause::CaptureFailed, until_unix_ms: Some(5) };
    for other in [LiveState::Live, paused, LiveState::Ended { end: LiveEnd::Closed }] {
        assert_eq!(state_read(other, false), other, "{other:?}");
        assert_eq!(following_until(other), None, "{other:?}");
    }
}

/// Runtime 0.12.206 (`runtime-client` 57): a window acts on its live video only with the settings
/// file's switch on, a Runtime whose own manifest declares 57, a window that may be controlled, and
/// an open that answered `source: stream`; any other window takes control on captures as before.
#[test]
fn only_a_stream_window_of_a_runtime_of_57_with_the_switch_on_acts_on_its_video() {
    assert_eq!(VIDEO_CONTROL_REVISION, 57);
    assert!(video_control(true, true, true, LiveSource::Stream));
    for (switch, speaks_57, control, source) in [
        (false, true, true, LiveSource::Stream),
        (true, false, true, LiveSource::Stream),
        (true, true, false, LiveSource::Stream),
        (true, true, true, LiveSource::Work),
        (true, true, true, LiveSource::Idle),
    ] {
        assert!(!video_control(switch, speaks_57, control, source), "{switch} {speaks_57} {control} {source:?}");
    }
}
