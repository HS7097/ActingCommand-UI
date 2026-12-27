// SPDX-License-Identifier: GPL-3.0-only
//! The records the ledger writes of its own background check (`ledger` 21, Runtime 0.12.196;
//! Runtime de06eeaf `contracts/ledger-observer.md:1727-1805`, the codes at `:2002-2005`, and the
//! `ledger` 21 row of `contracts/component-interfaces.md:199`). Each is a `ledger.health_observed`
//! record of the action `ledger.probe`, which since `ledger` 21 may be an info beside a warning or
//! an error (contract `event/payload/observer.rs:272-286`):
//!
//! - `ledger_check_progress` (info): how far the check is, at most once in
//!   `ledger_observer.scrub_progress_interval_ms`, at the end of a pass and when the whole-file
//!   check after it starts;
//! - `ledger_check_round_ended` (info): a round ended, every record read and the whole database
//!   file checked, and the ledger is sound;
//! - `ledger_whole_file_check_stopped` (info): a check of the whole file was cut off, a record
//!   since `ledger` 21 (a line of the daemon's log alone before);
//! - `ledger_check_overdue` (warning): no round has ended for `ledger_observer.scrub_overdue_days`,
//!   said once a day until one ends.
//!
//! Each carries `check_position` and `check_phase` (`rows`, `whole_file`, `waiting`), exactly one
//! of `checked_at_unix_ms` and `unchecked_since_unix_ms`, and may carry `rows_checked_at_unix_ms`,
//! `check_tail_only`, `overdue_said_unix_ms`, and `interrupted_at_unix_ms` with `interrupted_by`
//! (`log_over_limit`, `runtime_ended`); the overdue warning carries `check_missing` (`rows`,
//! `whole_file`) too (contract `outcome/keys.rs:1164-1180`). An absent member is none, never null.
//!
//! The ledger window reads its pages, online and offline, in the public projection
//! (`ProjectionProfile::Ui`), whose outcome keeps only the values that are registered names
//! (contract `outcome.rs:933-939, 1278-1306`): of these the three words `check_phase`,
//! `interrupted_by` and `check_missing`; the position, the times and `check_tail_only` it drops. A
//! page that carries a record whole (`ProjectionPayload::Full`) gives the rest, read here too; none
//! of the console's reads asks for one now. The words stay open: one this console has no name
//! for is kept as the wire spells it.

use actingcommand_contract::outcome::Outcome;
use actingcommand_contract::{
    EventAction, EventType, ProjectedEvent, ProjectionPayload, PublicEventPayload,
};

/// The four codes, as the Runtime's ledger spells them (ledger `codes.rs:116-122, 194` at
/// de06eeaf).
const CHECK_PROGRESS: &str = "ledger_check_progress";
const CHECK_ROUND_ENDED: &str = "ledger_check_round_ended";
const WHOLE_FILE_CHECK_STOPPED: &str = "ledger_whole_file_check_stopped";
const CHECK_OVERDUE: &str = "ledger_check_overdue";

/// Which of the check's records a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerCheckKind {
    /// `ledger_check_progress` (info).
    Progress,
    /// `ledger_check_round_ended` (info).
    RoundEnded,
    /// `ledger_whole_file_check_stopped` (info).
    WholeFileStopped,
    /// `ledger_check_overdue` (warning).
    Overdue,
}

impl LedgerCheckKind {
    /// The record's code, as the wire spells it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Progress => CHECK_PROGRESS,
            Self::RoundEnded => CHECK_ROUND_ENDED,
            Self::WholeFileStopped => WHOLE_FILE_CHECK_STOPPED,
            Self::Overdue => CHECK_OVERDUE,
        }
    }

    fn of_code(code: &str) -> Option<Self> {
        Some(match code {
            CHECK_PROGRESS => Self::Progress,
            CHECK_ROUND_ENDED => Self::RoundEnded,
            WHOLE_FILE_CHECK_STOPPED => Self::WholeFileStopped,
            CHECK_OVERDUE => Self::Overdue,
            _ => return None,
        })
    }
}

/// One record of the ledger's background check, as its page carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerCheckRecord {
    pub kind: LedgerCheckKind,
    /// `check_phase`, what comes next: `rows`, `whole_file` or `waiting` as the wire spells it.
    pub phase: Option<String>,
    /// `interrupted_by`, what cut the latest unfinished whole-file check off: `log_over_limit` or
    /// `runtime_ended`. None when no check was cut off.
    pub interrupted_by: Option<String>,
    /// `check_missing`, of the overdue warning alone: `rows` or `whole_file`.
    pub missing: Option<String>,
    /// The members the public projection drops, when the page carries the record whole.
    pub whole: Option<CheckWhole>,
}

/// What only a whole record says. Each member is none when the record does not carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CheckWhole {
    /// `check_position`: the last record the pass authenticated; 0 before its first.
    pub position: Option<u64>,
    /// `checked_at_unix_ms`: the end of the latest round.
    pub checked_at_unix_ms: Option<u64>,
    /// `unchecked_since_unix_ms`: while no round has ended, since when they are counted.
    pub unchecked_since_unix_ms: Option<u64>,
    /// `rows_checked_at_unix_ms`: the end of the latest pass over every record, whatever became of
    /// the whole-file check after it.
    pub rows_checked_at_unix_ms: Option<u64>,
    /// `check_tail_only`: the pass under way is that one, and reads only what was written since.
    pub tail_only: bool,
    /// `overdue_said_unix_ms`: when the missing round was last said.
    pub overdue_said_unix_ms: Option<u64>,
    /// `interrupted_at_unix_ms`: when the latest unfinished whole-file check was cut off.
    pub interrupted_at_unix_ms: Option<u64>,
}

/// The record of the check `event` is, if it is one: a `ledger.health_observed` of the action
/// `ledger.probe` whose outcome has one of the four codes on top. Any other record is none, the
/// ledger's other findings among them, and shows as before.
pub fn ledger_check_record(event: &ProjectedEvent) -> Option<LedgerCheckRecord> {
    if event.event_type != EventType::LedgerHealthObserved {
        return None;
    }
    let (outcome, whole) = match &event.payload {
        ProjectionPayload::Public(payload) => {
            let PublicEventPayload::Ledger(payload) = &**payload else {
                return None;
            };
            if payload.action() != EventAction::LedgerProbe {
                return None;
            }
            (payload.outcome()?, false)
        }
        ProjectionPayload::Full(payload) => {
            if payload.action() != EventAction::LedgerProbe {
                return None;
            }
            (payload.outcome()?, true)
        }
        ProjectionPayload::Omitted => return None,
    };
    record_of(outcome, whole)
}

/// What `outcome` says of the check, by its top code; the members only a whole record has when
/// `whole`.
fn record_of(outcome: &Outcome, whole: bool) -> Option<LedgerCheckRecord> {
    let kind = LedgerCheckKind::of_code(outcome.code().as_str())?;
    let word = |key: &str| outcome.value(key).and_then(|value| value.as_str()).map(str::to_owned);
    let time = |key: &str| outcome.value(key).and_then(|value| value.as_u64());
    Some(LedgerCheckRecord {
        kind,
        phase: word("check_phase"),
        interrupted_by: word("interrupted_by"),
        missing: word("check_missing"),
        whole: whole.then(|| CheckWhole {
            position: time("check_position"),
            checked_at_unix_ms: time("checked_at_unix_ms"),
            unchecked_since_unix_ms: time("unchecked_since_unix_ms"),
            rows_checked_at_unix_ms: time("rows_checked_at_unix_ms"),
            tail_only: outcome
                .value("check_tail_only")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            overdue_said_unix_ms: time("overdue_said_unix_ms"),
            interrupted_at_unix_ms: time("interrupted_at_unix_ms"),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use actingcommand_contract::{
        record_severity, EventActor, EventLinks, EventOrigin, EventPayload, EventSeverity,
        EventSource, LedgerView, OriginModule, GLOBAL_EVENT_SCHEMA_VERSION,
    };
    use serde_json::{json, Value};

    const AT: u64 = 1_766_000_000_000;

    /// A record of the check as the ledger stores it (the shape of contract
    /// `event/sh1_tests.rs:294-334` at de06eeaf, the values `scrub/progress.rs` `Kept::stamp`
    /// writes); the numbers are made up.
    fn stored(code: &str, category: &str, values: Value) -> Value {
        json!({"family": "ledger", "payload": {"kind": "health_observed", "data": {
            "action": "ledger.probe",
            "outcome": {"code": code, "category": category, "values": values},
            "audit": {},
        }}})
    }

    /// The record `stored` decodes and validates, as the pinned reader takes it offline.
    fn recorded(stored: Value) -> EventPayload {
        let payload: EventPayload =
            serde_json::from_value(stored).expect("a ledger 21 record decodes");
        payload.validate().expect("and validates");
        payload
    }

    /// `recorded` on a page, as `payload` projects it, at its own level and in the views the
    /// contract puts it in, through the wire as the console decodes a page's event.
    fn on_a_page(recorded: &EventPayload, payload: ProjectionPayload) -> ProjectedEvent {
        let severity = record_severity(EventSeverity::Info, recorded);
        let event = ProjectedEvent {
            schema_version: GLOBAL_EVENT_SCHEMA_VERSION.to_owned(),
            sequence: 42,
            event_id: serde_json::from_value(json!("evt_0123456789abcdef0123456789abcdef"))
                .expect("an event id"),
            timestamp_unix_ms: AT,
            event_type: recorded.event_type(),
            severity,
            sensitivity: recorded.sensitivity(),
            origin: EventOrigin::new(EventSource::Runtime, OriginModule::Runtime, EventActor::Runtime),
            links: EventLinks::default(),
            payload_schema: recorded.schema().to_owned(),
            payload,
            artifacts: Vec::new(),
            artifact_evictions: Vec::new(),
            views: LedgerView::memberships(
                recorded.event_type(),
                severity,
                EventSource::Runtime,
                false,
            ),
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

    fn progress() -> Value {
        stored(
            CHECK_PROGRESS,
            "info",
            json!({
                "operation": "ledger_scrub",
                "check_position": 1_200,
                "check_phase": "rows",
                "unchecked_since_unix_ms": AT - 3_600_000,
            }),
        )
    }

    /// An info health record of `ledger` 21 decodes and validates in the pinned reader, so no page
    /// that holds one is refused, online or offline; it stays an info, in the Event Stream and the
    /// Health views and out of the Errors view.
    #[test]
    fn an_info_health_record_reads_and_stays_out_of_the_errors_view() {
        let progress_record = recorded(progress());
        assert_eq!(progress_record.event_type(), EventType::LedgerHealthObserved);
        for event in [public(&progress_record), whole(&progress_record)] {
            assert_eq!(event.severity, EventSeverity::Info);
            assert!(event.views.contains(&LedgerView::Health), "{:?}", event.views);
            assert!(event.views.contains(&LedgerView::Events), "{:?}", event.views);
            assert!(!event.views.contains(&LedgerView::Errors), "{:?}", event.views);
        }
        // The overdue warning is a warning, and so in the Errors view.
        let overdue = recorded(stored(
            CHECK_OVERDUE,
            "warning",
            json!({
                "operation": "ledger_scrub",
                "check_position": 0,
                "check_phase": "waiting",
                "checked_at_unix_ms": AT - 8 * 86_400_000,
                "check_missing": "rows",
                "elapsed_ms": 8 * 86_400_000_u64,
                "limit_ms": 7 * 86_400_000_u64,
            }),
        ));
        let event = public(&overdue);
        assert_eq!(event.severity, EventSeverity::Warning);
        assert!(event.views.contains(&LedgerView::Errors), "{:?}", event.views);
    }

    /// The window's pages are the public projection: the three words, and no position, no time and
    /// no tail flag.
    #[test]
    fn a_ui_page_carries_the_words_and_nothing_more() {
        let mut values = progress();
        let outcome = &mut values["payload"]["data"]["outcome"]["values"];
        outcome["check_phase"] = json!("whole_file");
        outcome["rows_checked_at_unix_ms"] = json!(AT - 60_000);
        outcome["check_tail_only"] = json!(true);
        outcome["interrupted_at_unix_ms"] = json!(AT - 120_000);
        outcome["interrupted_by"] = json!("log_over_limit");
        let event = public(&recorded(values));
        assert_eq!(
            ledger_check_record(&event),
            Some(LedgerCheckRecord {
                kind: LedgerCheckKind::Progress,
                phase: Some("whole_file".to_owned()),
                interrupted_by: Some("log_over_limit".to_owned()),
                missing: None,
                whole: None,
            })
        );
        let shown = acui_rows::payload_value(&event).to_string();
        for dropped in ["check_position", "unchecked_since", "rows_checked_at", "check_tail_only"] {
            assert!(!shown.contains(dropped), "{dropped}: {shown}");
        }
    }

    /// A page that carries the record whole gives every member; an absent one is none.
    #[test]
    fn a_whole_record_gives_every_member() {
        let event = whole(&recorded(progress()));
        assert_eq!(
            ledger_check_record(&event),
            Some(LedgerCheckRecord {
                kind: LedgerCheckKind::Progress,
                phase: Some("rows".to_owned()),
                interrupted_by: None,
                missing: None,
                whole: Some(CheckWhole {
                    position: Some(1_200),
                    unchecked_since_unix_ms: Some(AT - 3_600_000),
                    ..CheckWhole::default()
                }),
            })
        );

        let ended = recorded(stored(
            CHECK_ROUND_ENDED,
            "info",
            json!({
                "operation": "ledger_scrub",
                "check_position": 0,
                "check_phase": "waiting",
                "checked_at_unix_ms": AT,
                "rows_checked_at_unix_ms": AT - 600_000,
                "overdue_said_unix_ms": AT - 86_400_000,
                "interrupted_at_unix_ms": AT - 7_200_000,
                "interrupted_by": "runtime_ended",
                "elapsed_ms": 1_800_000,
            }),
        ));
        let record = ledger_check_record(&whole(&ended)).expect("a record of the check");
        assert_eq!(record.kind, LedgerCheckKind::RoundEnded);
        assert_eq!(record.interrupted_by.as_deref(), Some("runtime_ended"));
        assert_eq!(
            record.whole,
            Some(CheckWhole {
                position: Some(0),
                checked_at_unix_ms: Some(AT),
                unchecked_since_unix_ms: None,
                rows_checked_at_unix_ms: Some(AT - 600_000),
                tail_only: false,
                overdue_said_unix_ms: Some(AT - 86_400_000),
                interrupted_at_unix_ms: Some(AT - 7_200_000),
            })
        );
    }

    /// Each of the four codes is its kind, and a word this console has no name for is kept as the
    /// wire spells it.
    #[test]
    fn every_code_is_its_kind_and_words_stay_open() {
        for (kind, category) in [
            (LedgerCheckKind::Progress, "info"),
            (LedgerCheckKind::RoundEnded, "info"),
            (LedgerCheckKind::WholeFileStopped, "info"),
            (LedgerCheckKind::Overdue, "warning"),
        ] {
            let mut values = json!({
                "operation": "ledger_scrub",
                "check_position": 5,
                "check_phase": "rows",
                "checked_at_unix_ms": AT,
            });
            if kind == LedgerCheckKind::Overdue {
                values["check_missing"] = json!("whole_file");
            }
            let event = public(&recorded(stored(kind.code(), category, values)));
            // Only the warning is in the Errors view; every one is in the Health view.
            let errors = event.views.contains(&LedgerView::Errors);
            assert_eq!(errors, kind == LedgerCheckKind::Overdue, "{kind:?}");
            assert!(event.views.contains(&LedgerView::Health), "{kind:?}");
            let record = ledger_check_record(&event).expect("a record of the check");
            assert_eq!(record.kind, kind);
            let missing = (kind == LedgerCheckKind::Overdue).then(|| "whole_file".to_owned());
            assert_eq!(record.missing, missing);
        }
        // A word of a later revision, as a page decodes it: the outcome's values are not checked
        // against the vocabulary when read.
        let mut later = progress()["payload"]["data"]["outcome"].clone();
        later["values"]["check_phase"] = json!("a_later_word");
        later["values"]["interrupted_by"] = json!("another_later_word");
        let outcome: Outcome = serde_json::from_value(later).expect("an outcome");
        let record = record_of(&outcome, false).expect("a record of the check");
        assert_eq!(record.phase.as_deref(), Some("a_later_word"));
        assert_eq!(record.interrupted_by.as_deref(), Some("another_later_word"));
    }

    /// The ledger's other findings are no record of the check, nor is a record without a payload
    /// on its page.
    #[test]
    fn another_finding_is_no_record_of_the_check() {
        let spilled = recorded(stored(
            "ledger_capture_spilled",
            "warning",
            json!({"segment_edge": "started", "count": 12}),
        ));
        assert_eq!(ledger_check_record(&public(&spilled)), None);
        assert_eq!(ledger_check_record(&whole(&spilled)), None);
        let checked = recorded(progress());
        assert_eq!(ledger_check_record(&on_a_page(&checked, ProjectionPayload::Omitted)), None);
    }
}
