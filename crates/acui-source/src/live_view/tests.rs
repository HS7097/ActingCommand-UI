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
