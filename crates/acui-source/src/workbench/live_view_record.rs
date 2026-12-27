// SPDX-License-Identifier: GPL-3.0-only
//! The two records of a live view of a device (the Runtime's live view S5, `ledger` 20; Runtime
//! bcd41c00 `contracts/live-view.md:325-374`, "The two records of a view", and the `ledger` 20 row
//! of `contracts/component-interfaces.md:193`): the open, a `command.received` of the action
//! `runtime.live_view` that names the view (`view_id`); and the end, a `runtime.lifecycle_observed`
//! of the same action whose payload is `live_view_ended`: the view, the word of its end, the
//! channel its open came on, the frames it wrote and those it left out, and two counts of the
//! frames taken for an idle view, which no Runtime writes yet. Both carry the links of the request
//! that opened the view, and pair by its `request_id`: a `view_id` starts at 1 again with each
//! start of the Runtime (`live-view.md:338-341`).
//!
//! The ledger window reads its pages, online and offline, in the public projection
//! (`ProjectionProfile::Ui`), which says of either record its event type and its action and
//! nothing else (`live-view.md:369-374`; contract `event/gate_live_view_s5.rs:222-235`): which of
//! the two a row is, and no view, no word and no count. A page that carries a record whole
//! (`ProjectionPayload::Full`, the `forensic` profile) gives the rest, read here too; none of the
//! console's reads asks for one now.

use acui_rows::code;
use actingcommand_contract::{
    CommandPayload, EventAction, EventPayload, EventType, ProjectedEvent, ProjectionPayload,
    PublicEventPayload, RuntimePayload,
};

/// Which of a view's two records a row is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveViewRecord {
    /// A view of the device opened. `view_id`: the view, when the page carries the record whole.
    Opened { view_id: Option<u64> },
    /// A view ended; how, when the page carries the record whole.
    Ended(Option<ViewEnd>),
}

/// The end of a view, as its record says it whole (`live_view_ended`, contract
/// `event/payload/live_view_ended.rs:34-88` at bcd41c00).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewEnd {
    pub view_id: u64,
    /// The word of the end as the wire spells it (`LiveViewEnd`, contract `runtime/live_view.rs:
    /// 235-272`): `closed`, `expired`, `connection_closed`, `instance_removed`, `runtime_stopping`,
    /// `stream_failed` (reserved: nothing ends a view so yet), `geometry_outgrew` or
    /// `internal_failure`. The list grows only with a new `ledger` revision and a new
    /// `runtime-client` one (`live-view.md:306-309`), so a word the console has no name for, after
    /// a pin that brings one, is shown as it is.
    pub end: String,
    /// The channel the view's open came on (`ui`, `lab`, `cli`, `mcp`), and on `lab` the counter
    /// that handed it over (`mcp` or `ui`), as the wire spells them.
    pub channel: Option<String>,
    pub via: Option<String>,
    /// The frames the view wrote and those it left out, as `CloseLiveView` answers them.
    pub frames_delivered: u64,
    pub frames_dropped: u64,
    /// The tries, while no work held the device, to take a frame of it for its views alone, made
    /// while this view was open, and those of them that failed (`live-view.md:346-352`). No
    /// Runtime writes them yet (runtime-host `host/live_view_record.rs:62-88` at bcd41c00): absent,
    /// never 0, while nothing counts them. Read, and shown nowhere for now; the counts of several
    /// views of a device name the same tries and are never added up.
    pub idle_captures: Option<u64>,
    pub captures_failed: Option<u64>,
}

/// The record of a view `event` is, if it is one: a `command.received` or a
/// `runtime.lifecycle_observed` whose action is `runtime.live_view`. Any other record is none, a
/// `command.received` of another action among them, and shows as before.
pub fn live_view_record(event: &ProjectedEvent) -> Option<LiveViewRecord> {
    let opened = match event.event_type {
        EventType::CommandReceived => true,
        EventType::RuntimeLifecycleObserved => false,
        _ => return None,
    };
    match &event.payload {
        ProjectionPayload::Public(payload) => {
            let payload = match (opened, &**payload) {
                (true, PublicEventPayload::Command(payload))
                | (false, PublicEventPayload::Runtime(payload)) => payload,
                _ => return None,
            };
            if payload.action() != EventAction::RuntimeLiveView {
                return None;
            }
            Some(if opened {
                LiveViewRecord::Opened { view_id: None }
            } else {
                LiveViewRecord::Ended(None)
            })
        }
        ProjectionPayload::Full(payload) => {
            if payload.action() != EventAction::RuntimeLiveView {
                return None;
            }
            match &**payload {
                EventPayload::Command(CommandPayload::Received(received)) if opened => {
                    Some(LiveViewRecord::Opened { view_id: received.view_id() })
                }
                EventPayload::Runtime(RuntimePayload::LiveViewEnded(ended)) if !opened => {
                    Some(LiveViewRecord::Ended(Some(ViewEnd {
                        view_id: ended.view_id(),
                        end: code(&ended.end()),
                        channel: ended.channel().map(|channel| code(&channel)),
                        via: ended.via().map(|via| code(&via)),
                        frames_delivered: ended.frames_delivered(),
                        frames_dropped: ended.frames_dropped(),
                        idle_captures: ended.idle_captures(),
                        captures_failed: ended.captures_failed(),
                    })))
                }
                _ => None,
            }
        }
        ProjectionPayload::Omitted => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actingcommand_contract::{
        EventActor, EventLinks, EventOrigin, EventSeverity, EventSource, LiveViewEnd,
        OriginModule, GLOBAL_EVENT_SCHEMA_VERSION,
    };
    use serde_json::{json, Value};

    /// The two records of a view and a command record of another action, as the Runtime's own
    /// test writes them (contract `event/gate_live_view_s5.rs:24-29` at bcd41c00); the numbers
    /// are made up.
    const OPENED: &str = r#"{"family":"command","payload":{"kind":"received","data":{"action":"runtime.live_view","channel":"ui","view_id":7,"audit":{}}}}"#;
    const ENDED: &str = r#"{"family":"runtime","payload":{"kind":"live_view_ended","data":{"view_id":7,"end":"closed","channel":"ui","frames_delivered":540,"frames_dropped":12,"audit":{}}}}"#;
    const OBSERVED: &str = r#"{"family":"command","payload":{"kind":"received","data":{"action":"runtime.readonly_observe","channel":"lab","via":"mcp","audit":{}}}}"#;

    /// The record `stored` decodes and validates, as the pinned reader takes it.
    fn recorded(stored: Value) -> EventPayload {
        let payload: EventPayload =
            serde_json::from_value(stored).expect("a ledger 20 record decodes");
        payload.validate().expect("and validates");
        payload
    }

    fn stored(record: &str) -> Value {
        serde_json::from_str(record).expect("a JSON record")
    }

    /// `recorded` on a page, as `payload` projects it, through the wire as the console decodes a
    /// page's event.
    fn on_a_page(recorded: &EventPayload, payload: ProjectionPayload) -> ProjectedEvent {
        let event = ProjectedEvent {
            schema_version: GLOBAL_EVENT_SCHEMA_VERSION.to_owned(),
            sequence: 42,
            event_id: serde_json::from_value(json!("evt_0123456789abcdef0123456789abcdef"))
                .expect("an event id"),
            timestamp_unix_ms: 1_766_000_000_000,
            event_type: recorded.event_type(),
            severity: EventSeverity::Info,
            sensitivity: recorded.sensitivity(),
            origin: EventOrigin::new(EventSource::Runtime, OriginModule::Runtime, EventActor::Runtime),
            links: EventLinks::default(),
            payload_schema: recorded.schema().to_owned(),
            payload,
            artifacts: Vec::new(),
            artifact_evictions: Vec::new(),
            views: Vec::new(),
        };
        let wire = serde_json::to_string(&event).expect("the page's event");
        serde_json::from_str(&wire).expect("the console decodes it")
    }

    fn public(recorded: &EventPayload) -> ProjectedEvent {
        on_a_page(recorded, ProjectionPayload::Public(Box::new(recorded.public_projection())))
    }

    fn whole(recorded: &EventPayload) -> ProjectedEvent {
        on_a_page(recorded, ProjectionPayload::Full(Box::new(recorded.clone())))
    }

    /// The window's pages, online and offline, are the public projection: it tells the open from
    /// the end, and carries no view, no word and no count of either.
    #[test]
    fn a_ui_page_tells_the_open_from_the_end_and_nothing_more() {
        let opened = public(&recorded(stored(OPENED)));
        assert_eq!(opened.event_type, EventType::CommandReceived);
        assert_eq!(live_view_record(&opened), Some(LiveViewRecord::Opened { view_id: None }));
        let ended = public(&recorded(stored(ENDED)));
        assert_eq!(ended.event_type, EventType::RuntimeLifecycleObserved);
        assert_eq!(live_view_record(&ended), Some(LiveViewRecord::Ended(None)));
        for event in [&opened, &ended] {
            let shown = acui_rows::payload_value(event).to_string();
            assert!(!shown.contains("view_id") && !shown.contains("frames_"), "{shown}");
        }
    }

    /// A page that carries the records whole gives the view, the end's word, the channel and the
    /// counts; the two counts no Runtime writes yet are absent, and read when a record has them.
    #[test]
    fn a_whole_record_gives_the_view_its_end_and_its_counts() {
        let opened = whole(&recorded(stored(OPENED)));
        assert_eq!(live_view_record(&opened), Some(LiveViewRecord::Opened { view_id: Some(7) }));
        let ended = whole(&recorded(stored(ENDED)));
        let end = ViewEnd {
            view_id: 7,
            end: "closed".to_owned(),
            channel: Some("ui".to_owned()),
            via: None,
            frames_delivered: 540,
            frames_dropped: 12,
            idle_captures: None,
            captures_failed: None,
        };
        assert_eq!(live_view_record(&ended), Some(LiveViewRecord::Ended(Some(end.clone()))));

        // The members kept for the frames taken for an idle view: 0 is a count, not an absence.
        let mut counted = stored(ENDED);
        counted["payload"]["data"]["idle_captures"] = json!(3);
        counted["payload"]["data"]["captures_failed"] = json!(0);
        let ended = whole(&recorded(counted));
        let counted = ViewEnd { idle_captures: Some(3), captures_failed: Some(0), ..end };
        assert_eq!(live_view_record(&ended), Some(LiveViewRecord::Ended(Some(counted))));

        // An end of a view the Lab's MCP server opened names its counter too.
        let mut lab = stored(ENDED);
        lab["payload"]["data"]["channel"] = json!("lab");
        lab["payload"]["data"]["via"] = json!("mcp");
        let Some(LiveViewRecord::Ended(Some(end))) = live_view_record(&whole(&recorded(lab))) else {
            panic!("an end");
        };
        assert_eq!((end.channel.as_deref(), end.via.as_deref()), (Some("lab"), Some("mcp")));
    }

    /// Every word of the end reads as the wire spells it, in the contract's order: the words the
    /// console has names for are these.
    #[test]
    fn every_end_word_reads_as_the_wire_spells_it() {
        let words: Vec<String> = LiveViewEnd::ALL
            .into_iter()
            .map(|word| {
                let mut ended = stored(ENDED);
                ended["payload"]["data"]["end"] = serde_json::to_value(word).expect("a word");
                match live_view_record(&whole(&recorded(ended))) {
                    Some(LiveViewRecord::Ended(Some(end))) => end.end,
                    other => panic!("{word:?}: {other:?}"),
                }
            })
            .collect();
        assert_eq!(
            words,
            [
                "closed",
                "expired",
                "connection_closed",
                "instance_removed",
                "runtime_stopping",
                "stream_failed",
                "geometry_outgrew",
                "internal_failure",
            ]
        );
    }

    /// A command record of another action is no view's, on either page; nor is a record with no
    /// payload on its page.
    #[test]
    fn a_command_of_another_action_is_no_view() {
        let observed = recorded(stored(OBSERVED));
        assert_eq!(live_view_record(&public(&observed)), None);
        assert_eq!(live_view_record(&whole(&observed)), None);
        assert_eq!(live_view_record(&on_a_page(&observed, ProjectionPayload::Omitted)), None);
        let ended = recorded(stored(ENDED));
        assert_eq!(live_view_record(&on_a_page(&ended, ProjectionPayload::Omitted)), None);
    }
}
