// SPDX-License-Identifier: GPL-3.0-only
//! The ledger window's paint, and every word of it: the card, the list, the
//! detail, the frame pane, the boxes and the busy line, made from the window's
//! state alone (`LedgerState`) in the language shown at that moment, while the
//! caller holds its lock. Nothing here reads the read face; a new frame read
//! takes the material reader the window's reader published, runs on the
//! window's frame slot and comes back here to be painted (`frame_read`).

use std::sync::Arc;

use acui_model::{
    stop_marked, BasisVia, DisplayRow, Fold, FrameGroup, FrameTarget, InstanceCard, Mark,
    MarkConversion, Overlay, QueryError, RecoveryGroup, ViewModel, ALL_TABS,
};
use acui_rows::outcome::CONSOLE_RUNTIME_OWNER_CHANGED;
use acui_rows::{
    code, event_type_names, format_bytes, format_clock, format_full, links_named, module_names,
    seconds_since, short_id, ArtifactEvictionObservation, EventSeverity, LedgerCount,
    OriginModule, ProjectedEvent, RuntimeMaterialReadLimit, RuntimeMaterialReadState, Sensitivity,
    WriterFacts,
};
use acui_source::workbench::adb_gate::{self, AllowWay, GateRead, RefusedProgram, Whom};
use acui_source::workbench::ledger_check_record::{
    ledger_check_record, LedgerCheckKind, LedgerCheckRecord,
};
use acui_source::workbench::live_view_record::{live_view_record, LiveViewRecord};
use acui_source::workbench::{
    acipb_refusal, client_control, lifecycle_phase, pause_moment, pause_released, runtime_notice,
    AcipbRefusal, LifecyclePhase, PauseMoment, PauseReleased, RuntimeNotice,
};
use acui_source::{
    MaterialOutcome, OfflineFacts, OfflineReason, PauseStage, RuntimeInstance, SourceMode,
    MAX_FRAME_BYTES, UNANSWERED_PAGE_CODES, WRITER_RESPONSE_TIMEOUT,
};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

use crate::ledger::frame::{FrameRequest, FrameSlot};
use crate::ledger::resume;
use crate::ledger::state::{
    box_pick, BusyKind, DroppedPick, FrameLookupError, InstancesSnapshot, LedgerFailure,
    LedgerState, OnlineInstance, Phase, PortChoice, PortMap, RunMapsSlot, SourceFacts,
};
use crate::ledger::LedgerHandle;
use crate::phrase::{phrase, Phrase};
use crate::strings::{fill, outcome_sentence, outcome_short, Labels, Language};
use crate::report;
use crate::ui::Ui;
use crate::workbench::paint::obstacle_text;
use crate::{ArtifactItem, FieldLine, LedgerWindow, OverlayItem, RowItem, Strings, TargetItem};

// How long a request runs before the busy line shows: `ledger_busy_quiet_ms` of the settings file
// (`acui_model::tuning`), a second unless it says otherwise.

/// The port box's items, and what each item after the first one picks: the
/// first means every instance. Offline, one per port, ascending, naming the
/// port and the member its latest binding is for, with ` +n` for the further
/// members of the same port. Online, one per instance the last status read
/// reports, in its order: its alias, with the ADB port the status states for
/// it when it states one (`online_options`). A map with nothing to pick — no
/// binding facts, facts that name no port, a status read that reports no
/// instance or failed, a face still opening or unopened, or a refused read —
/// gives one item that says which, and no choices, so the box is disabled.
/// Made again at every paint and every pick, in the language shown then; the
/// offline map is fixed for the session, the online one is each status read's.
pub fn port_options(
    labels: &Labels,
    port_map: &PortMap,
) -> (Vec<SharedString>, Vec<PortChoice>) {
    let bindings = match port_map {
        PortMap::Read(bindings) if !bindings.ports.is_empty() => bindings,
        PortMap::Read(bindings) if !bindings.unported.is_empty() => {
            return (vec![labels.all_instances.into()], Vec::new())
        }
        PortMap::Read(_) => return (vec![labels.no_binding_records.into()], Vec::new()),
        PortMap::Opening => return (vec![labels.ledger_opening.into()], Vec::new()),
        PortMap::Online { instances: Ok(instances), .. } => {
            return online_options(labels, instances)
        }
        PortMap::Online { instances: Err(_), .. } => {
            return (vec![labels.port_status_unread.into()], Vec::new())
        }
        PortMap::Unopened => return (vec![labels.ledger_unopened.into()], Vec::new()),
        PortMap::Failed(error) => return (vec![error.to_string().into()], Vec::new()),
    };
    let mut options = vec![SharedString::from(labels.all_instances)];
    options.extend(bindings.ports.iter().map(|entry| {
        let mut text = fill(
            labels.port_option,
            &[&entry.port.to_string(), &short_id(&code(&entry.latest_instance_id))],
        );
        if entry.members.len() > 1 {
            text.push_str(&format!(" +{}", entry.members.len() - 1));
        }
        SharedString::from(text)
    }));
    (options, bindings.ports.iter().map(|entry| PortChoice::Port(entry.port)).collect())
}

/// The online items: every instance, then each instance the status read
/// reports, by its alias — unique in one status read — with the ADB port the
/// status states for it, and no port where it states none. A read that
/// reports no instance gives one item that says so, and no choices.
fn online_options(
    labels: &Labels,
    instances: &[OnlineInstance],
) -> (Vec<SharedString>, Vec<PortChoice>) {
    if instances.is_empty() {
        return (vec![labels.instances_none.into()], Vec::new());
    }
    let mut options = vec![SharedString::from(labels.all_instances)];
    options.extend(instances.iter().map(|instance| {
        SharedString::from(match instance.adb_port {
            Some(port) => fill(labels.instance_option, &[&instance.alias, &port.to_string()]),
            None => instance.alias.clone(),
        })
    }));
    let choices = instances.iter().map(|instance| PortChoice::Instance(instance.instance_id));
    (options, choices.collect())
}

/// What the line under the boxes says of a pick a status read took away: the
/// instance, by its alias when the list it was picked from named it, and its
/// id; and whether that read no longer reports it, or failed (`unread`).
fn dropped_text(labels: &Labels, dropped: &DroppedPick, unread: bool) -> String {
    let id = code(&dropped.instance_id);
    let instance = match &dropped.alias {
        Some(alias) => format!("{alias} · {id}"),
        None => id,
    };
    let template =
        if unread { labels.instance_pick_unconfirmed } else { labels.instance_pick_gone };
    fill(template, &[&instance])
}

/// Runtime 0.12.197: what the window knows of the adb gate when it words a program the gate
/// turned away (`adb_gate_program_refused`), whose record does not say who it was: the
/// workbench's newest fact snapshot of the gate (`provider.adb_gate`), if one is at hand, and
/// whether the developer declaration is made, which says where the list of programs let through
/// is. The warning itself is for everyone.
#[derive(Debug, Clone, Default)]
pub struct GateSeen {
    pub read: Option<GateRead>,
    pub developer: bool,
}

/// Paints the ledger window from `state` alone, in the language of `labels`:
/// nothing here reads the read face, and the caller holds the state's lock for
/// the length of the paint. What a paint needs read, the window's reader read
/// before it. A new frame read takes a clone of the material reader the reader
/// published. `runtime_ready` is the launcher's newest probe: a Runtime is up. `gate`: what the
/// workbench read of the adb gate ([`GateSeen`]).
pub fn refresh(
    window: &LedgerWindow,
    ledger: &LedgerHandle,
    state: &LedgerState,
    labels: &Labels,
    runtime_ready: bool,
    gate: &GateSeen,
) {
    let source = match &state.phase {
        Phase::Open(facts) if facts.offline_reason.is_none() => labels.data_source_online,
        Phase::Open(_) | Phase::Unopened { .. } => labels.data_source,
        Phase::Opening { .. } | Phase::OfflineOffered { .. } | Phase::Failed { .. } => {
            labels.data_source_pending
        }
    };
    let auto = ledger.mode() == SourceMode::Auto;
    window.global::<Strings>().set_data_source(source.into());
    window.set_busy_text(busy_text(labels, state).into());
    paint_reopen(window, state, labels, runtime_ready, auto);
    paint_offline_offer(window, state, labels);
    resume::paint(window, ledger, state, labels);
    let (Phase::Open(facts), Some(model)) = (&state.phase, &state.model) else {
        paint_closed(window, ledger, state, labels);
        return;
    };
    let card = model.instance_card(state.port_bindings());

    window.set_unopened_note(SharedString::new());
    window.set_unopened_failed(false);
    window.set_ledger_dir_value(card.state_root.as_str().into());
    window.set_storage_format_value(backend_text(labels, &card.backend).into());
    let scope = model.read_scope();
    window.set_read_up_to_text(
        match scope.range {
            Some((low, high)) => {
                let mut text = fill(labels.read_range, &[&low.to_string(), &high.to_string()]);
                if !scope.read_complete {
                    text.push_str(" · ");
                    text.push_str(labels.source_incomplete);
                }
                text
            }
            // Pin 0: the ledger holds no record, and no page was asked.
            None if model.snapshot_position() == 0 => labels.ledger_empty.to_string(),
            None => labels.read_up_to_unknown.to_string(),
        }
        .into(),
    );
    let mut loaded = fill(labels.loaded_rows_top, &[&card.loaded_count.to_string()]);
    if model.hidden_performance() > 0 {
        let hidden = model.hidden_performance().to_string();
        loaded.push_str(&fill(labels.performance_hidden, &[&hidden]));
    }
    window.set_loaded_rows_text(loaded.into());
    window.set_show_performance(model.filters.show_performance);
    window.set_follow_available(facts.follows);
    window.set_cursor_label(cursor_text(labels, model).into());

    let mut lines = vec![
        // Which face answered, and for an `auto` pick, why: never a silent choice.
        field(
            labels,
            "source",
            source_text(labels, state, auto),
            if state.offline_reason().is_some() { "offline" } else { "online" },
        ),
        field(labels, "latest_sequence", card.latest_sequence.to_string(), "latest_sequence"),
        field(labels, "event_count", count_text(labels, card.event_count), "event_count"),
        field(labels, "loaded_rows", card.loaded_count.to_string(), ""),
        field(labels, "first_event", stamp(labels, card.first_timestamp_unix_ms), ""),
        field(labels, "latest_event", stamp(labels, card.last_timestamp_unix_ms), ""),
        field(
            labels,
            "age",
            card.last_timestamp_unix_ms
                .map(|stamp| age_text(labels, stamp))
                .unwrap_or_else(|| labels.none.to_string()),
            "",
        ),
        field(labels, "integrity", integrity_text(labels, &card), ""),
        // How the loaded windows were read, counted, never dropped: the pages
        // read, with the point reads that located the time cursor this view
        // starts from (#429 T3), then the pages the read budget cut short
        // (their cursor read the rest) and the pages stating a run whose
        // recovery context it cut.
        // Two short lines, since a card line other than the last never wraps
        // and one long line was cut short before its second count.
        field(
            labels,
            "pages_read",
            fill(
                labels.pages_read,
                &[
                    &scope.windows.to_string(),
                    &scope.pages.to_string(),
                    &scope.point_reads.to_string(),
                ],
            ),
            "",
        ),
        field(
            labels,
            "pages_cut",
            fill(
                labels.pages_cut,
                &[&scope.budget_pages.to_string(), &scope.context_pages.to_string()],
            ),
            "read_budget · context_limit",
        ),
        field(labels, "repair_count", count_text(labels, card.repair_count), "repair_count"),
        field(labels, "writer", writer_text(labels, &card.writer), ""),
    ];
    // The port map could not be read: the code, and behind it the read
    // face's own words. The box beside the list carries the same code.
    if let PortMap::Failed(error) = &state.port_map {
        lines.push(field(
            labels,
            "port_bindings",
            fill(labels.read_failed, &[&error.to_string()]),
            error.root_cause().to_string(),
        ));
    }
    lines.extend(instance_lines(labels, facts));
    // The picked port: its latest binding's facts and the size of its set.
    // The counts below still come from the re-queried page.
    if let Some(entry) = &card.port {
        lines.push(field(
            labels,
            "instance_alias",
            entry.latest_alias.clone(),
            code(&entry.latest_instance_id),
        ));
        lines.push(field(labels, "adb_port", entry.port.to_string(), ""));
        lines.push(field(
            labels,
            "provenance",
            labels.provenance(&entry.latest_provenance).to_string(),
            entry.latest_provenance.clone(),
        ));
        lines.push(field(labels, "bound_ids", entry.members.len().to_string(), ""));
        lines.push(field(labels, "latest_binding", entry.latest_sequence.to_string(), ""));
    }
    for (severity, count) in &card.severity_counts {
        lines.push(FieldLine {
            label: labels.levels[severity_index(*severity)].into(),
            value: count.to_string().into(),
            raw: severity.as_str().into(),
            wrap: false,
        });
    }
    // Last line of the card, and the only one that may run to several lines.
    lines.push(FieldLine {
        label: labels.field("modules").into(),
        value: card
            .modules
            .iter()
            .map(|module| module_text(labels, *module))
            .collect::<Vec<_>>()
            .join(" · ")
            .into(),
        raw: SharedString::new(),
        wrap: true,
    });
    window.set_card_lines(models(lines));

    // Only the tab a person is looking at carries a number, and the number is
    // the rows this view has loaded — never a count taken from another view.
    let active = ALL_TABS.iter().position(|tab| *tab == model.tab).unwrap_or(0);
    sync_tab_labels(
        window,
        labels
            .tabs
            .iter()
            .enumerate()
            .map(|(index, name)| {
                if index == active {
                    let badge = fill(labels.loaded_badge, &[&card.loaded_count.to_string()]);
                    SharedString::from(format!("{name} · {badge}"))
                } else {
                    SharedString::from(*name)
                }
            })
            .collect(),
    );
    window.set_active_tab(active as i32);

    sync_modules(window, ledger, labels, &model.filters.origin_module.clone(), card.modules);
    sync_ports(window, state, labels, box_pick(&model.filters));

    let display = model.display_rows();
    let mut errors = Vec::new();
    // The instance the last status read took from the box: never a pick that
    // goes without a word.
    if let PortMap::Online { instances, dropped: Some(dropped) } = &state.port_map {
        errors.push(dropped_text(labels, dropped, instances.is_err()));
    }
    if let Some(error) = &model.query_error {
        // A locate that failed leaves the time cursor unlocated at this pin
        // and the view with no window to read: "read earlier" is not shown,
        // and it would not locate again, so the line says what does.
        let unlocated = model
            .cursor()
            .is_some_and(|cursor| cursor.at(model.snapshot_position()).is_none());
        let again = if unlocated && !model.has_earlier() {
            labels.locate_read_again
        } else {
            labels.page_read_again
        };
        errors.push(query_error_text(labels, Some(error), again));
    }
    // A page following failed at lies above what is loaded, where "read
    // earlier" never reads: its own way to read again.
    if let Some(error) = &model.follow_error {
        let text = query_error_text(labels, Some(error), labels.follow_read_again);
        errors.push(fill(labels.follow_failed, &[&text]));
    }
    if let Some(error) = &model.span_error {
        let text = query_error_text(labels, Some(error), labels.page_read_again);
        errors.push(fill(labels.span_failed, &[&text]));
    }
    window.set_filter_error(errors.join(" · ").into());
    window.set_has_more(model.has_earlier());
    let rows: Vec<RowItem> = display
        .iter()
        .map(|row| match row {
            DisplayRow::Recovery(group) => RowItem {
                recovery: true,
                note: recovery_text(labels, group).into(),
                ..RowItem::default()
            },
            DisplayRow::Event { event, fold } => event_item(labels, state, event, *fold),
            DisplayRow::Burst { members, open } => burst_item(labels, state, members, *open),
        })
        .collect();
    window.set_rows(models(rows));
    window.set_selected_index(
        model.selected_line(&display).map(|index| index as i32).unwrap_or(-1),
    );

    match model.detail() {
        Some(detail) => {
            window.set_detail_lines(models(detail_lines(labels, detail.event, gate)));
            window.set_artifacts(models(
                detail
                    .event
                    .artifacts
                    .iter()
                    .map(|artifact| {
                        let kind = code(&artifact.kind);
                        let media = code(&artifact.media_type);
                        ArtifactItem {
                            artifact_id: code(&artifact.artifact_id).into(),
                            kind: format!(
                                "{} · {} · {}",
                                labels.artifact_kind(&kind),
                                labels.media_type(&media),
                                format_bytes(artifact.byte_count)
                            )
                            .into(),
                            detail: format!("{kind} · {media} · {}", artifact.byte_count).into(),
                            sha256_label: labels.checksum.into(),
                            sha256: artifact.sha256.as_str().into(),
                        }
                    })
                    .collect::<Vec<_>>(),
            ));
            // The frame the event was taken on or acted on, with what the
            // ledger says about it; an event of no frame keeps its own capture,
            // if it has one.
            let mut frame = frame_view(state, model);
            let target = match frame.as_mut() {
                Some(frame) => frame.group.target.take(),
                None => model.frame_target(),
            };
            let none_note = match &frame {
                Some(FrameView { pending: true, .. }) => labels.frame_events_reading.to_string(),
                Some(FrameView { failure: Some(failure), .. }) => {
                    fill(labels.frame_events_failed, &[&frame_failure_text(labels, failure)])
                }
                // The lookup read its window whole and found no capture: it
                // says where it looked, not that the ledger holds none.
                Some(FrameView { searched: Some((from, to)), .. }) => fill(
                    labels.frame_capture_not_in_range,
                    &[&from.to_string(), &to.to_string()],
                ),
                Some(_) => labels.frame_capture_missing.to_string(),
                None if model.selected().is_some_and(is_input) => {
                    labels.frame_basis_missing.to_string()
                }
                None => labels.frame_no_artifact.to_string(),
            };
            let sequence = target.as_ref().map(|target| target.event.sequence);
            let stated_size =
                detail.frame_size.or(frame.as_ref().and_then(|frame| frame.group.extent));
            update_frame(
                window,
                ledger,
                state,
                labels,
                model.snapshot_position(),
                target,
                stated_size,
                none_note,
            );
            // The size the ledger states, else what the verified frame decoded
            // to, else the overlays' own extent.
            let frame_size = stated_size
                .or_else(|| sequence.and_then(|sequence| ledger.frame.decoded_size(sequence)));
            // UI-PT1: an effect intent of no frame draws its own mark, put on its
            // device frame; its `action`, in base pixels (Runtime 945727d4
            // `contracts/display-adapter.md:458-464`), is never drawn as it is
            // (`ViewModel::detail` leaves its geometry out).
            let own = match &frame {
                Some(_) => None,
                None => model.selected_mark(state.run_maps.maps()),
            };
            // The step's own marks replace the event's `action` geometry, which
            // would draw the same input twice.
            let marks = match &frame {
                Some(frame) => frame.group.marks.as_slice(),
                None => own.as_slice(),
            };
            let (canvas_width, canvas_height) = canvas_size(&detail.overlays, marks, frame_size);
            window.set_canvas_width(canvas_width);
            window.set_canvas_height(canvas_height);
            window.set_frame_size_text(frame_size_text(labels, frame_size).into());
            let mut overlays: Vec<OverlayItem> = detail
                .overlays
                .iter()
                .filter(|overlay| marks.is_empty() || !overlay.kind.starts_with("action"))
                .map(|overlay| OverlayItem {
                    kind: overlay.kind.as_str().into(),
                    x: overlay.x,
                    y: overlay.y,
                    width: overlay.width,
                    height: overlay.height,
                    point: overlay.is_point(),
                    mark: false,
                })
                .collect();
            // The boxes each input's points were drawn in, where the product placed them
            // (Workflow #522 S4c: by the anchor a box's region carries), under its points.
            overlays.extend(marks.iter().flat_map(|mark| {
                mark.boxes.iter().map(|&(x, y, width, height)| OverlayItem {
                    kind: "sampling".into(),
                    x,
                    y,
                    width,
                    height,
                    point: false,
                    mark: false,
                })
            }));
            overlays.extend(marks.iter().flat_map(|mark| {
                mark.points.iter().map(|&(x, y)| OverlayItem {
                    kind: mark.kind.as_str().into(),
                    x,
                    y,
                    width: 0.0,
                    height: 0.0,
                    point: true,
                    mark: true,
                })
            }));
            window.set_overlays(models(overlays));
            let boxes = frame.as_ref().map_or(&[][..], |frame| frame.group.boxes.as_slice());
            window.set_targets(models(
                boxes
                    .iter()
                    .map(|target| TargetItem {
                        label: format!("{} · {}", target.target_id, target.role).into(),
                        x: target.x,
                        y: target.y,
                        width: target.width,
                        height: target.height,
                        passed: target.passed,
                    })
                    .collect::<Vec<_>>(),
            ));
            window.set_frame_page(
                frame.as_ref().map(|frame| page_text(labels, &frame.group)).unwrap_or_default().into(),
            );
            let explain = match (&frame, &own) {
                (Some(frame), _) => explain_text(labels, frame, &state.run_maps),
                (None, Some(mark)) => own_mark_text(labels, mark, &state.run_maps),
                (None, None) => String::new(),
            };
            window.set_frame_explain(explain.into());
            window.set_payload_json(detail.pretty_payload_json.into());
        }
        None => clear_detail(window, ledger, labels, labels.no_event_selected.to_string()),
    }
}

/// The detail pane with no event: no lines but "not selected", no material,
/// no geometry, and the frame pane saying `note`.
fn clear_detail(window: &LedgerWindow, ledger: &LedgerHandle, labels: &Labels, note: String) {
    window.set_detail_lines(models(vec![FieldLine {
        label: labels.not_selected.into(),
        value: SharedString::new(),
        raw: SharedString::new(),
        wrap: false,
    }]));
    window.set_artifacts(models(Vec::<ArtifactItem>::new()));
    window.set_overlays(models(Vec::<OverlayItem>::new()));
    window.set_targets(models(Vec::<TargetItem>::new()));
    window.set_frame_page(SharedString::new());
    window.set_frame_explain(SharedString::new());
    window.set_canvas_width(1.0);
    window.set_canvas_height(1.0);
    window.set_frame_size_text(SharedString::new());
    window.set_payload_json(SharedString::new());
    clear_frame(window, &ledger.frame, note);
}

/// The window over a read face that is not open — still opening, unopened,
/// offered and not opened, or failed: nothing is shown as read, so the card
/// has the read-face line only, and the list, the boxes and the frame pane say
/// why instead of standing empty, which would read as an empty ledger. The
/// controls that would query it are off. Whatever an earlier session of the
/// window painted goes.
fn paint_closed(
    window: &LedgerWindow,
    ledger: &LedgerHandle,
    state: &LedgerState,
    labels: &Labels,
) {
    let auto = ledger.mode() == SourceMode::Auto;
    let (top, note, failed) = match &state.phase {
        Phase::Opening { .. } | Phase::Open(_) => {
            (labels.ledger_opening, labels.list_opening.to_owned(), false)
        }
        Phase::Unopened { .. } => (labels.ledger_unopened, labels.list_unopened.to_owned(), true),
        // Red when the state root names a Runtime the client could not
        // connect to; grey when it names none.
        Phase::OfflineOffered { reason, .. } => (
            labels.ledger_unopened,
            labels.list_offline_offered.to_owned(),
            matches!(reason, OfflineReason::ConnectFailed { .. }),
        ),
        Phase::Failed { failure, .. } => (labels.ledger_unopened, failure_text(labels, failure), true),
    };
    let (value, raw) = match &state.phase {
        Phase::Unopened { .. } => (source_text(labels, state, auto), "offline"),
        Phase::OfflineOffered { .. } => (source_text(labels, state, auto), "auto"),
        Phase::Failed { failure, .. } => (failure_text(labels, failure), ""),
        Phase::Opening { .. } | Phase::Open(_) => (labels.ledger_opening.to_owned(), ""),
    };
    window.set_ledger_dir_value(state.state_root().display().to_string().into());
    window.set_storage_format_value(labels.none.into());
    window.set_read_up_to_text(top.into());
    window.set_loaded_rows_text(SharedString::new());
    window.set_follow_available(false);
    window.set_cursor_label(labels.all.into());
    // The card's only line, and so the one that may wrap.
    window.set_card_lines(models(vec![FieldLine {
        label: labels.field("source").into(),
        value: value.into(),
        raw: raw.into(),
        wrap: true,
    }]));
    sync_tab_labels(window, labels.tabs.iter().map(|name| SharedString::from(*name)).collect());
    window.set_active_tab(-1);
    window.set_module_options(models(vec![SharedString::from(top)]));
    window.set_module_index(0);
    sync_ports(window, state, labels, None);
    window.set_filter_error(SharedString::new());
    window.set_has_more(false);
    window.set_rows(models(Vec::<RowItem>::new()));
    window.set_selected_index(-1);
    window.set_unopened_note(note.as_str().into());
    window.set_unopened_failed(failed);
    clear_detail(window, ledger, labels, note);
}

/// Why a session reads nothing more.
fn failure_text(labels: &Labels, failure: &LedgerFailure) -> String {
    match failure {
        LedgerFailure::Open { text, code } => {
            let reason = match (*code).and_then(|code| outcome_sentence(labels, code)) {
                Some(words) => format!("{text} · {words}"),
                None => text.clone(),
            };
            fill(labels.ledger_open_failed, &[&reason])
        }
        LedgerFailure::Panicked(message) => {
            fill(labels.ledger_worker_panicked, &[message.as_deref().unwrap_or(labels.none)])
        }
        LedgerFailure::NoThread(error) => fill(labels.thread_failed, &[error]),
        LedgerFailure::Gone => labels.ledger_worker_gone.to_owned(),
    }
}

/// The reopen offer alone: painted with the rest of the window, and again with
/// the launcher's lines (`LedgerHandle::paint_reopen`), since a Runtime the
/// launcher finds up is worth a new session to a window of `auto` (`auto` is
/// whether the window is one) that reads nothing for want of one, or reads
/// offline.
pub fn paint_reopen(
    window: &LedgerWindow,
    state: &LedgerState,
    labels: &Labels,
    runtime_ready: bool,
    auto: bool,
) {
    let (offered, note, failed) = reopen_offer(labels, state, runtime_ready, auto);
    window.set_reopen_offered(offered);
    window.set_reopen_note(note.into());
    window.set_reopen_failed(failed);
}

/// Whether the window offers a new session, why when the rest of the window
/// does not already say it, and whether that why is a failure: a face that did
/// not open, a reader that stopped, a read that reached a Runtime other than
/// the session's, a window of `auto` that reads nothing because it could not
/// read online, or a Runtime that is up now while such a window reads nothing,
/// or reads offline because a person pressed for it — its reopen reads online
/// (`LedgerHandle::reopen`). A window `--source offline` asked for reads
/// offline as asked, Runtime or not.
fn reopen_offer(
    labels: &Labels,
    state: &LedgerState,
    runtime_ready: bool,
    auto: bool,
) -> (bool, String, bool) {
    let online_now = runtime_ready && auto;
    let started = || (true, labels.ledger_runtime_started.to_owned(), false);
    match &state.phase {
        Phase::Opening { .. } => (false, String::new(), false),
        Phase::Unopened { .. } | Phase::OfflineOffered { .. } if online_now => started(),
        Phase::Unopened { .. } | Phase::OfflineOffered { .. } | Phase::Failed { .. } => {
            (true, String::new(), false)
        }
        Phase::Open(facts) if owner_changed(state, facts) => {
            (true, labels.ledger_owner_changed.to_owned(), true)
        }
        Phase::Open(facts) if online_now && facts.offline_reason.is_some() => started(),
        Phase::Open(_) => (false, String::new(), false),
    }
}

/// The offline face's offer, only while a window of `auto` reads nothing
/// because it could not read online (`Phase::OfflineOffered`): the button says
/// it opens the local ledger read-only, for a copy or a test root, and beside
/// it is the state root whose ledger it would open. Nothing is read until it
/// is pressed (`LedgerHandle::open_offline`).
fn paint_offline_offer(window: &LedgerWindow, state: &LedgerState, labels: &Labels) {
    let offered = matches!(state.phase, Phase::OfflineOffered { .. });
    let note = if offered {
        fill(labels.offline_open_path, &[&state.state_root().display().to_string()])
    } else {
        String::new()
    };
    window.set_offline_offered(offered);
    window.set_offline_note(note.into());
}

/// Whether a read of this session, or its last status read, reached a Runtime
/// of another owner epoch: every later read through that connection fails the
/// same way, and only a new session reads the Runtime that runs now.
fn owner_changed(state: &LedgerState, facts: &SourceFacts) -> bool {
    let changed = |error: &Option<QueryError>| {
        matches!(
            error,
            Some(QueryError::ReadFailed { code: Some(found), .. })
                if *found == CONSOLE_RUNTIME_OWNER_CHANGED
        )
    };
    let read = state.model.as_ref().is_some_and(|model| {
        changed(&model.query_error) || changed(&model.follow_error) || changed(&model.span_error)
    });
    let status = matches!(
        &facts.instances,
        InstancesSnapshot::Online(Err(failure)) if failure.code == CONSOLE_RUNTIME_OWNER_CHANGED
    );
    read || status
}

/// The time cursor's label: every event while it is at the top; the time a
/// person picked, marked as about, until the reader has located it at this
/// pin; then the time of the event at the position it found, which the view
/// reads down from (#429 T3).
fn cursor_text(labels: &Labels, model: &ViewModel) -> String {
    let Some(cursor) = model.cursor() else {
        return labels.all.to_string();
    };
    match cursor.at(model.snapshot_position()) {
        Some(located) => fill(labels.cursor_located, &[&format_full(located.time)]),
        None => fill(labels.cursor_estimated, &[&format_full(cursor.time)]),
    }
}

/// The busy line: what the window's reader is reading, how long it has
/// waited, and about how long a read of that kind may take; empty while it
/// waits for a request, and for a request's first `ledger_busy_quiet_ms`, so a quick one
/// never flashes a line that pushes the window's rows down and back.
pub fn busy_text(labels: &Labels, state: &LedgerState) -> String {
    let Some(busy) = state.busy.as_ref().filter(|busy| busy.started.elapsed() >= acui_model::tuning::get().ledger_busy_quiet())
    else {
        return String::new();
    };
    let what = match busy.kind {
        BusyKind::Opening => labels.ledger_opening.to_owned(),
        BusyKind::Bindings => labels.busy_bindings.to_owned(),
        BusyKind::Span => labels.busy_span.to_owned(),
        BusyKind::Locating { read, of } => {
            fill(labels.busy_locating, &[&read.to_string(), &of.to_string()])
        }
        BusyKind::Reading { read, of } => {
            fill(labels.busy_reading, &[&read.to_string(), &of.to_string()])
        }
        BusyKind::Repinning => labels.busy_repinning.to_owned(),
        BusyKind::Polling => labels.busy_polling.to_owned(),
        BusyKind::Instances => labels.busy_instances.to_owned(),
        BusyKind::FrameEvents => labels.frame_events_reading.to_owned(),
        BusyKind::RunMaps => labels.busy_run_maps.to_owned(),
        BusyKind::Reconnecting => labels.busy_reconnecting.to_owned(),
    };
    let template = if busy.per_page { labels.busy_waited_page } else { labels.busy_waited };
    let waited = busy.since.elapsed().as_secs().to_string();
    fill(template, &[&what, &waited, &busy.bound.to_string()])
}

/// Rebuilds the module option list from the loaded rows and puts the box back
/// on the module it is filtering by, found by name in the list that now exists.
fn sync_modules(
    window: &LedgerWindow,
    ledger: &LedgerHandle,
    labels: &Labels,
    picked: &Option<OriginModule>,
    mut choices: Vec<OriginModule>,
) {
    // A picked module stays on the list even when the loaded rows show none of it,
    // so the box never displays a module the console is not filtering by.
    if let Some(module) = picked {
        if !choices.contains(module) {
            choices.push(*module);
            choices.sort();
        }
    }
    let mut options = vec![SharedString::from(labels.all_modules)];
    options.extend(
        choices
            .iter()
            .map(|module| SharedString::from(module_text(labels, *module))),
    );
    let index = picked
        .and_then(|module| choices.iter().position(|option| *option == module))
        .map(|index| index as i32 + 1)
        .unwrap_or(0);
    *ledger.module_choices.borrow_mut() = choices;
    *ledger.module_options.borrow_mut() = options.clone();
    window.set_module_options(models(options));
    window.set_module_index(index);
}

/// Puts the port box back on the port, or online the instance, the console is
/// filtering by, found in the list the session's map gives in the language
/// shown; the first item when there is none.
fn sync_ports(
    window: &LedgerWindow,
    state: &LedgerState,
    labels: &Labels,
    picked: Option<PortChoice>,
) {
    let (options, choices) = port_options(labels, &state.port_map);
    let index = picked
        .and_then(|picked| choices.iter().position(|choice| *choice == picked))
        .map(|index| index as i32 + 1)
        .unwrap_or(0);
    window.set_port_options(models(options));
    window.set_port_enabled(!choices.is_empty());
    window.set_port_index(index);
}

fn detail_lines(labels: &Labels, event: &ProjectedEvent, gate: &GateSeen) -> Vec<FieldLine> {
    let raw_type = code(&event.event_type);
    let raw_source = code(&event.origin.source());
    let raw_module = event.origin.module().as_str();
    let mut lines = vec![
        field(labels, "sequence", event.sequence.to_string(), ""),
        field(labels, "event_id", code(&event.event_id), ""),
        field(labels, "occurred_at", format_full(event.timestamp_unix_ms), ""),
        field(labels, "event_type", event_text(labels, &raw_type), raw_type.clone()),
        field(
            labels,
            "severity",
            labels.levels[severity_index(event.severity)].to_string(),
            event.severity.as_str(),
        ),
        field(
            labels,
            "sensitivity",
            labels.sensitivities[sensitivity_index(event.sensitivity)].to_string(),
            code(&event.sensitivity),
        ),
        field(
            labels,
            "origin",
            format!(
                "{} · {} · {}",
                labels.source(&raw_source),
                module_text(labels, event.origin.module()),
                code(&event.origin.actor())
            ),
            format!("{raw_source} · {raw_module}"),
        ),
        field(labels, "views", views_text(labels, event), ""),
        field(labels, "payload_schema", event.payload_schema.clone(), ""),
    ];
    if let Some(moment) = pause_moment(event) {
        lines.extend(pause_life_lines(labels, &moment));
    } else if let Some(notice) = runtime_notice(event) {
        lines.extend(notice_lines(labels, &notice));
        // Runtime 0.12.197: a program the adb gate turned away, who it was from the fact, and what
        // lets it through.
        if let RuntimeNotice::GateProgramRefused { refusal, .. } = &notice {
            lines.extend(gate_refused_lines(labels, refusal.as_deref(), event.timestamp_unix_ms, gate));
        }
    } else if let Some(refusal) = acipb_refusal(event) {
        lines.extend(acipb_lines(labels, &refusal));
    } else if let Some(released) = pause_released(event) {
        lines.extend(released_lines(labels, &released));
    } else if let Some(record) = live_view_record(event) {
        lines.extend(live_view_lines(labels, &record));
    } else if let Some(record) = ledger_check_record(event) {
        lines.extend(ledger_check_lines(labels, &record));
    }
    lines.extend(
        links_named(&event.links)
            .into_iter()
            .map(|(key, value)| field(labels, key, value, "")),
    );
    lines
}

/// #524 510b: a lifecycle record's phase in words: its name (a word without one as it is), a
/// shutdown request's decision after it, and that it is a drill's.
fn phase_words(labels: &Labels, phase: &LifecyclePhase<'_>) -> String {
    let mut words = labels.lifecycle_phase(phase.kind).to_owned();
    if let Some(decision) = phase.decision {
        words.push_str(" · ");
        words.push_str(labels.shutdown_decision(decision));
    }
    if phase.drill {
        words.push_str(labels.lifecycle_drill);
    }
    words
}

/// #524 510a: a client action's control in words: the console's own launcher presses by name,
/// any other by its id as recorded.
fn control_words(labels: &Labels, control: &str) -> String {
    match control {
        "request_shutdown" => labels.control_request_shutdown.to_owned(),
        "launcher.start" => labels.control_launcher_start.to_owned(),
        "launcher.start.skipped_running" => labels.control_launcher_start_running.to_owned(),
        other => other.to_owned(),
    }
}

/// A record of a pause's life (`pause_moment`; Runtime 0.12.74, #480 PG-2d), in a few words after
/// its row's event name. Its level is the record's own, its outcome's category, as every row's:
/// a tool's pause lifted before its instance was quiet is a warning, and so in the Errors tab.
fn pause_life_short(labels: &Labels, moment: &PauseMoment) -> &'static str {
    match moment {
        PauseMoment::Standing { .. } => labels.pause_life_standing,
        PauseMoment::Settled => labels.pause_life_settled,
        PauseMoment::ResumedWithoutReconnect => labels.pause_life_resumed_without_reconnect,
        PauseMoment::KeptAtShutdown { .. } => labels.pause_life_kept_at_shutdown,
        PauseMoment::LiftedNotQuiet { .. } => labels.pause_life_lifted_not_quiet,
        PauseMoment::ResumedWithoutBackend => labels.pause_life_resumed_without_backend,
        PauseMoment::ResumedReconnectDeferred => labels.pause_life_resumed_reconnect_deferred,
        PauseMoment::BattleLeft => labels.pause_life_battle_left,
        PauseMoment::BattleLetGo => labels.pause_life_battle_let_go,
        PauseMoment::HandOverAtDeadline { .. } => labels.pause_life_hand_over_at_deadline,
    }
}

/// The detail's lines of a record of a pause's life, the console's own words for what the
/// Runtime recorded: its outcome in a sentence, with its code; where the pause stood and what was
/// in its way, of the codes that carry them; and the code of the failure under it, when there is
/// one (a failed check under a pause still finishing up, what ended a tool's pause), with its
/// short words. Which tool's pause a lifted one was, the record's public projection does not say.
fn pause_life_lines(labels: &Labels, moment: &PauseMoment) -> Vec<FieldLine> {
    let (detail, stage, in_the_way, cause) = match moment {
        PauseMoment::Standing { stage, in_the_way, cause } => (
            labels.pause_life_standing_detail,
            Some(*stage),
            Some(in_the_way.as_deref()),
            cause.as_deref(),
        ),
        PauseMoment::Settled => (labels.pause_life_settled_detail, None, None, None),
        PauseMoment::ResumedWithoutReconnect => {
            (labels.pause_life_resumed_without_reconnect_detail, None, None, None)
        }
        PauseMoment::KeptAtShutdown { stage } => {
            (labels.pause_life_kept_at_shutdown_detail, Some(*stage), None, None)
        }
        PauseMoment::LiftedNotQuiet { in_the_way, cause } => (
            labels.pause_life_lifted_not_quiet_detail,
            None,
            Some(in_the_way.as_deref()),
            cause.as_deref(),
        ),
        PauseMoment::ResumedWithoutBackend => {
            (labels.pause_life_resumed_without_backend_detail, None, None, None)
        }
        PauseMoment::ResumedReconnectDeferred => {
            (labels.pause_life_resumed_reconnect_deferred_detail, None, None, None)
        }
        // Always lifted handed back (`released`), as every pause of its reason stands: the stage
        // says nothing more.
        PauseMoment::BattleLeft => (labels.pause_life_battle_left_detail, None, None, None),
        // Runtime 0.12.197: lifted handed back too; the hand-over at the deadline names the
        // hand-over's warning, of the battle's own application, as its cause.
        PauseMoment::BattleLetGo => (labels.pause_life_battle_let_go_detail, None, None, None),
        PauseMoment::HandOverAtDeadline { cause } => {
            (labels.pause_life_hand_over_at_deadline_detail, None, None, cause.as_deref())
        }
    };
    let mut lines = vec![field(labels, "pause_outcome", detail.to_owned(), moment.code())];
    if let Some(stage) = stage {
        let (value, raw) = match stage {
            Some(PauseStage::Draining) => (labels.pause_draining, "draining"),
            Some(PauseStage::Paused) => (labels.pause_releasing, "paused"),
            // No such record names it: handed back is a pause that finished up.
            Some(PauseStage::Released) => (labels.pause_life_settled, "released"),
            None => (labels.pause_life_unread, ""),
        };
        lines.push(field(labels, "pause_stage", value.to_owned(), raw));
    }
    if let Some(in_the_way) = in_the_way {
        let (value, raw) = match in_the_way {
            None => (labels.pause_life_unread.to_owned(), String::new()),
            Some([]) => (labels.pause_life_nothing_in_the_way.to_owned(), String::new()),
            // The record does not say whose pause it was, so an unconfirmed close's words name no
            // card's button.
            Some(words) => (
                words
                    .iter()
                    .map(|word| obstacle_text(labels, *word, false))
                    .collect::<Vec<_>>()
                    .join(labels.name_list),
                words.iter().map(|word| word.as_str()).collect::<Vec<_>>().join(", "),
            ),
        };
        lines.push(field(labels, "in_the_way", value, raw));
    }
    if let Some(code) = cause {
        // Workflow #515 ACIPB-WIRE: a failure an ACIPB touch's refusal of an input was says so.
        let words = match AcipbRefusal::of_code(code) {
            Some(refusal) => acipb_short(labels, &refusal).to_owned(),
            None => outcome_short(labels, code).unwrap_or_else(|| code.to_owned()),
        };
        lines.push(field(labels, "cause_code", words, code.to_owned()));
    }
    lines
}

/// Workflow #515 ACIPB-WIRE: an input an Android handset's ACIPB touch refused before anything was
/// pressed ([`AcipbRefusal`]; Runtime ed6d713b `contracts/device-binding.md:251-263`), in a few
/// words after its row's event name, which stays the record's own (`command.rejected` or
/// `input.failed`), as its level does.
fn acipb_short(labels: &Labels, refusal: &AcipbRefusal) -> &'static str {
    if refusal.frame_required {
        labels.notice_acipb_frame_required
    } else {
        labels.notice_acipb_unsupported
    }
}

/// The same refusal's detail: what it is and what to do, by its code, then why, its
/// `acipb_problem` (a word this console has no name for as it is).
fn acipb_lines(labels: &Labels, refusal: &AcipbRefusal) -> Vec<FieldLine> {
    let detail = if refusal.frame_required {
        labels.notice_acipb_frame_required_detail
    } else {
        labels.notice_acipb_unsupported_detail
    };
    let mut lines = vec![field(labels, "pause_outcome", detail.to_owned(), refusal.code())];
    if let Some(problem) = &refusal.problem {
        let words = labels.acipb_problem(problem).to_owned();
        lines.push(field(labels, "acipb_problem", words, problem.clone()));
    }
    lines
}

/// A held task a person released (Runtime 0.12.183, [`PauseReleased`]), in a few words after its
/// row's event name, with the word of why. Which task, the public projection drops.
fn released_short(labels: &Labels, released: &PauseReleased) -> String {
    let reason = released.reason.as_deref().map_or(labels.lift_reason_none, |word| labels.lift_reason(word));
    fill(labels.notice_pause_released, &[reason])
}

/// The same record's detail: what it is, why the task had been held, the word of why it was
/// released, and the failure that held it.
fn released_lines(labels: &Labels, released: &PauseReleased) -> Vec<FieldLine> {
    let detail = labels.notice_pause_released_detail.to_owned();
    let mut lines = vec![field(labels, "pause_outcome", detail, "policy_task_pause_released")];
    if let Some(cause) = &released.cause {
        lines.push(field(labels, "pause_cause", labels.pause_cause(cause).to_owned(), cause.clone()));
    }
    if let Some(reason) = &released.reason {
        lines.push(field(labels, "lift_reason", labels.lift_reason(reason).to_owned(), reason.clone()));
    }
    if let Some(code) = &released.failure {
        let words = outcome_short(labels, code).unwrap_or_else(|| code.to_owned());
        lines.push(field(labels, "cause_code", words, code.clone()));
    }
    lines
}

/// One of a live view's two records (`live_view_record`; Runtime live view S5, `ledger` 20), in a
/// few words after its row's event name: that a view of the device opened, or that one ended, and
/// how when the page carries the record whole. Its name and level stay the Runtime's.
fn live_view_short(labels: &Labels, record: &LiveViewRecord) -> String {
    match record {
        LiveViewRecord::Opened { .. } => labels.live_view_opened.to_owned(),
        LiveViewRecord::Ended(None) => labels.live_view_ended.to_owned(),
        LiveViewRecord::Ended(Some(end)) => {
            fill(labels.live_view_ended_as, &[labels.live_view_end(&end.end)])
        }
    }
}

/// The same record's detail: what it is and how it pairs with the other, by the request ID on the
/// lines below. When the page carries the record whole, the view's number and, of an end, how it
/// ended, the channel its open came on and its frame counts; when it does not, as the window's
/// pages never do, that they are not on the page. The two counts kept for the frames taken for an
/// idle view, which no Runtime writes yet, are not shown.
fn live_view_lines(labels: &Labels, record: &LiveViewRecord) -> Vec<FieldLine> {
    let detail = match record {
        LiveViewRecord::Opened { .. } => labels.live_view_opened_detail,
        LiveViewRecord::Ended(_) => labels.live_view_ended_detail,
    };
    let mut lines = vec![field(labels, "pause_outcome", detail.to_owned(), "runtime.live_view")];
    match record {
        LiveViewRecord::Opened { view_id: Some(view_id) } => {
            lines.push(field(labels, "view_id", view_id.to_string(), ""));
        }
        LiveViewRecord::Ended(Some(end)) => {
            lines.push(field(labels, "view_id", end.view_id.to_string(), ""));
            let words = labels.live_view_end(&end.end).to_owned();
            lines.push(field(labels, "live_view_end", words, end.end.clone()));
            if let Some(channel) = &end.channel {
                let (words, raw) = match &end.via {
                    Some(via) => (
                        format!("{} · {}", labels.source(channel), labels.source(via)),
                        format!("{channel} · {via}"),
                    ),
                    None => (labels.source(channel).to_owned(), channel.clone()),
                };
                lines.push(field(labels, "live_view_channel", words, raw));
            }
            lines.push(field(labels, "frames_delivered", end.frames_delivered.to_string(), ""));
            lines.push(field(labels, "frames_dropped", end.frames_dropped.to_string(), ""));
        }
        LiveViewRecord::Opened { view_id: None } | LiveViewRecord::Ended(None) => {
            lines.push(field(labels, "facts_detail", labels.live_view_page_short.to_owned(), ""));
        }
    }
    lines
}

/// A record the ledger writes of its own background check (`ledger_check_record`; Runtime 0.12.196,
/// `ledger` 21), in a few words after its row's event name, which stays `ledger.health_observed`'s.
/// Its level is the record's own: three are infos, listed as any other row and in no Errors tab;
/// the overdue warning is a warning (contract `event/views.rs:111`).
fn ledger_check_short(labels: &Labels, record: &LedgerCheckRecord) -> &'static str {
    match record.kind {
        LedgerCheckKind::Progress => labels.ledger_check_progress,
        LedgerCheckKind::RoundEnded => labels.ledger_check_round_ended,
        LedgerCheckKind::WholeFileStopped => labels.ledger_check_whole_file_stopped,
        LedgerCheckKind::Overdue => labels.ledger_check_overdue,
    }
}

/// The same record's detail: what it is, with its code; then where the check stands
/// (`check_phase`), what cut the latest whole-file check off and when, and of the overdue warning
/// what is missing (`check_missing`), each in words, a word this console has no name for as it is.
/// When the page carries the record whole, the last record checked, the end of the latest round or
/// since when none has ended, the end of the latest pass over every record, whether the pass reads
/// only what was written since, and when the missing round was last said; when it does not, as the
/// window's pages never do, that they are not on the page (Runtime de06eeaf
/// `contracts/ledger-observer.md:1741-1747, 1783-1787`).
fn ledger_check_lines(labels: &Labels, record: &LedgerCheckRecord) -> Vec<FieldLine> {
    let detail = match record.kind {
        LedgerCheckKind::Progress => labels.ledger_check_progress_detail,
        LedgerCheckKind::RoundEnded => labels.ledger_check_round_ended_detail,
        LedgerCheckKind::WholeFileStopped => labels.ledger_check_whole_file_stopped_detail,
        LedgerCheckKind::Overdue => labels.ledger_check_overdue_detail,
    };
    let mut lines = vec![field(labels, "pause_outcome", detail.to_owned(), record.kind.code())];
    if let Some(phase) = &record.phase {
        let words = labels.ledger_check_phase(phase).to_owned();
        lines.push(field(labels, "check_phase", words, phase.clone()));
    }
    if let Some(missing) = &record.missing {
        let words = labels.ledger_check_part(missing).to_owned();
        lines.push(field(labels, "check_missing", words, missing.clone()));
    }
    let Some(whole) = &record.whole else {
        if let Some(by) = &record.interrupted_by {
            let words = labels.ledger_check_interruption(by).to_owned();
            lines.push(field(labels, "check_interrupted", words, by.clone()));
        }
        lines.push(field(labels, "facts_detail", labels.ledger_check_page_short.to_owned(), ""));
        return lines;
    };
    if let Some(position) = whole.position {
        lines.push(field(labels, "check_position", position.to_string(), ""));
    }
    if let Some(at) = whole.checked_at_unix_ms {
        lines.push(field(labels, "checked_at", format_full(at), ""));
    }
    if let Some(at) = whole.unchecked_since_unix_ms {
        lines.push(field(labels, "unchecked_since", format_full(at), ""));
    }
    if let Some(at) = whole.rows_checked_at_unix_ms {
        lines.push(field(labels, "rows_checked_at", format_full(at), ""));
    }
    if whole.tail_only {
        lines.push(field(labels, "check_tail_only", labels.ledger_check_tail_only.to_owned(), ""));
    }
    if let Some(by) = &record.interrupted_by {
        let words = labels.ledger_check_interruption(by);
        let shown = match whole.interrupted_at_unix_ms {
            Some(at) => format!("{} · {words}", format_full(at)),
            None => words.to_owned(),
        };
        lines.push(field(labels, "check_interrupted", shown, by.clone()));
    }
    if let Some(at) = whole.overdue_said_unix_ms {
        lines.push(field(labels, "overdue_said", format_full(at), ""));
    }
    lines
}

/// A record of an unavailable instance's probes, of an instance's facts nearing their bound
/// (`runtime_notice`; Runtime 0.12.76, #489 AVAIL-1 and #498) or of an instance whose runs fail at
/// their entry (Runtime 0.12.77, #490 ENTRY-A; the Runtime's lines are at [`RuntimeNotice`]), in a
/// few words after its row's event name, which stays `runtime.failed`'s. Its level is the record's
/// own, as every row's (contract `event/envelope.rs` 586-594 at f6e2cd26): a passed probe is an
/// info, every other one a warning, and so in the Errors tab (contract `event/views.rs` 111).
fn notice_short(labels: &Labels, notice: &RuntimeNotice) -> &'static str {
    match notice {
        RuntimeNotice::ProbeFailed { .. } => labels.notice_probe_failed,
        RuntimeNotice::ProbePassed { .. } => labels.notice_probe_passed,
        RuntimeNotice::AwaitingPerson { .. } => labels.notice_awaiting_person,
        RuntimeNotice::ProbesStopped => labels.notice_probes_stopped,
        RuntimeNotice::FactShareReached => labels.notice_fact_share_reached,
        RuntimeNotice::EntryAwaitingPerson { .. } => labels.notice_entry_awaiting_person,
        RuntimeNotice::EntryRecoveryFailed { .. } => labels.notice_entry_recovery_failed,
        RuntimeNotice::EntryTaskSetAside { .. } => labels.notice_entry_task_set_aside,
        RuntimeNotice::EntryTaskFailing { .. } => labels.notice_entry_task_failing,
        RuntimeNotice::SwitchFailing { .. } => labels.notice_switch_failing,
        RuntimeNotice::BreachContained { .. } => labels.notice_breach_contained,
        RuntimeNotice::TaskFailureSetAside { .. } => labels.notice_task_failure_set_aside,
        RuntimeNotice::FactsReclaimed => labels.notice_facts_reclaimed,
        RuntimeNotice::CommitShort => labels.notice_commit_short,
        RuntimeNotice::CommitUnknown { .. } => labels.notice_commit_unknown,
        RuntimeNotice::CommitReady => labels.notice_commit_ready,
        RuntimeNotice::ReliefStopped { .. } => labels.notice_relief_stopped,
        RuntimeNotice::ReliefUnavailable => labels.notice_relief_unavailable,
        RuntimeNotice::ReliefEnded => labels.notice_relief_ended,
        RuntimeNotice::RecoveryStartForced { .. } => labels.notice_recovery_start_forced,
        RuntimeNotice::RuleOutcomeUndeclared => labels.notice_rule_outcome_undeclared,
        RuntimeNotice::RuleMaximumNotOptedIn => labels.notice_rule_maximum_not_opted_in,
        RuntimeNotice::PlacementHeld { .. } => labels.notice_placement_held,
        RuntimeNotice::RestWithheld { .. } => labels.notice_rest_withheld,
        RuntimeNotice::ChannelSlow { .. } => labels.notice_channel_slow,
        RuntimeNotice::ChannelSlowAfterRestart { .. } => labels.notice_channel_slow_restart,
        RuntimeNotice::ChannelRecovered { .. } => labels.notice_channel_recovered,
        RuntimeNotice::MemoryShort => labels.notice_memory_short,
        RuntimeNotice::MemoryReady => labels.notice_memory_ready,
        RuntimeNotice::MemoryWaitedOut => labels.notice_memory_waited_out,
        RuntimeNotice::StandbySetAside { .. } => labels.notice_standby_set_aside,
        RuntimeNotice::PauseHeld { .. } => labels.notice_pause_held,
        RuntimeNotice::ReadingUnresolved { .. } => labels.notice_reading_unresolved,
        RuntimeNotice::ReadingRecovered { .. } => labels.notice_reading_recovered,
        RuntimeNotice::RestHereSetAside => labels.notice_rest_here_set_aside,
        RuntimeNotice::RestHereNotBack { .. } => labels.notice_rest_here_not_back,
        RuntimeNotice::RestHereTakenMeanwhile => labels.notice_rest_here_taken,
        RuntimeNotice::AdbCommandRefused { .. } => labels.notice_adb_command_refused,
        RuntimeNotice::AdbServerChanged => labels.notice_adb_server_changed,
        RuntimeNotice::GateProgramRefused { .. } => labels.notice_gate_program_refused,
        RuntimeNotice::GateRefusalsCounted { .. } => labels.notice_gate_refusals_counted,
        RuntimeNotice::GateRefusalsObserved { .. } => labels.notice_gate_refusals_observed,
        RuntimeNotice::GateServerClosed => labels.notice_gate_server_closed,
        RuntimeNotice::GateServerStarted => labels.notice_gate_server_started,
        RuntimeNotice::GateServerTakenOn => labels.notice_gate_server_taken_on,
        RuntimeNotice::GateRelieved => labels.notice_gate_relieved,
        RuntimeNotice::GateNewsLost => labels.notice_gate_news_lost,
        RuntimeNotice::GateNotStanding { .. } => labels.notice_gate_not_standing,
        RuntimeNotice::GateServerUnready { .. } => labels.notice_gate_server_unready,
        RuntimeNotice::GateClosesCounted => labels.notice_gate_closes_counted,
        RuntimeNotice::GateServerLeft { .. } => labels.notice_gate_server_left,
        RuntimeNotice::GateStepUntold { .. } => labels.notice_gate_step_untold,
        RuntimeNotice::CapacityGateClosed { .. } => labels.notice_capacity_closed,
        RuntimeNotice::CapacityGateOpened => labels.notice_capacity_opened,
        RuntimeNotice::DeviceWatchRecovered => labels.notice_watch_recovered,
        RuntimeNotice::DeviceWatchLinesSkipped => labels.notice_watch_lines_skipped,
        RuntimeNotice::CalibrationRefined => labels.notice_calibration_refined,
        RuntimeNotice::CalibrationRefinementRefused { .. } => {
            labels.notice_calibration_refinement_refused
        }
    }
}

/// The detail's lines of such a record, the console's own words for what the Runtime recorded:
/// its outcome in a sentence, with its code; and, when the record names one, the code its
/// `failure_code` names, with its short words: why the instance is or was unavailable, or why a
/// probe did not pass, `panic_caught` for the probes a panic stopped, the failure at the entry an
/// entry block's record names. A record of facts nearing their bound names none. An entry
/// recovery's sentence says how it ended (`entry_recovery_end`), and what comes next by that.
/// Which probe or task, how long and when the next one is due, the record's public projection
/// does not say (contract `outcome.rs` 931-939 and 1278-1308 at 3285143f).
fn notice_lines(labels: &Labels, notice: &RuntimeNotice) -> Vec<FieldLine> {
    let (detail, cause) = match notice {
        RuntimeNotice::ProbeFailed { cause } => {
            (labels.notice_probe_failed_detail, cause.as_deref())
        }
        RuntimeNotice::ProbePassed { cause } => {
            (labels.notice_probe_passed_detail, cause.as_deref())
        }
        RuntimeNotice::AwaitingPerson { cause } => {
            (labels.notice_awaiting_person_detail, cause.as_deref())
        }
        RuntimeNotice::ProbesStopped => (labels.notice_probes_stopped_detail, Some("panic_caught")),
        RuntimeNotice::FactShareReached => (labels.notice_fact_share_reached_detail, None),
        RuntimeNotice::EntryAwaitingPerson { cause } => {
            (labels.notice_entry_awaiting_person_detail, cause.as_deref())
        }
        RuntimeNotice::EntryRecoveryFailed { end, cause } => {
            let detail = match end.as_deref() {
                Some("exhausted") => labels.notice_entry_recovery_exhausted_detail,
                Some("update_dialog") => labels.notice_entry_recovery_update_detail,
                Some("worker_panicked") => labels.notice_entry_recovery_panicked_detail,
                _ => labels.notice_entry_recovery_failed_detail,
            };
            (detail, cause.as_deref())
        }
        RuntimeNotice::EntryTaskSetAside { cause } => {
            (labels.notice_entry_task_set_aside_detail, cause.as_deref())
        }
        RuntimeNotice::EntryTaskFailing { cause } => {
            (labels.notice_entry_task_failing_detail, cause.as_deref())
        }
        RuntimeNotice::SwitchFailing { cause, .. } => {
            (labels.notice_switch_failing_detail, cause.as_deref())
        }
        // Runtime 0.12.150 (`runtime-host.json`, contained_task_breach_contained): also told for a
        // run whose lease was gone when its end began, and for a scheduled run refused before it
        // runs for a scheduling context that does not match it; told apart by the cause code.
        RuntimeNotice::BreachContained { cause } => {
            let detail = match cause.as_deref() {
                Some("lease_missing" | "lease_mismatch") => labels.notice_breach_lease_detail,
                Some(code) if code.starts_with("policy_run_") => {
                    labels.notice_breach_context_detail
                }
                Some("policy_task_request_invalid") => labels.notice_breach_context_detail,
                _ => labels.notice_breach_contained_detail,
            };
            (detail, cause.as_deref())
        }
        RuntimeNotice::TaskFailureSetAside { cause } => {
            (labels.notice_task_failure_set_aside_detail, cause.as_deref())
        }
        RuntimeNotice::FactsReclaimed => (labels.notice_facts_reclaimed_detail, None),
        RuntimeNotice::CommitShort => (labels.notice_commit_short_detail, None),
        RuntimeNotice::CommitUnknown { cause } => {
            (labels.notice_commit_unknown_detail, cause.as_deref())
        }
        RuntimeNotice::CommitReady => (labels.notice_commit_ready_detail, None),
        RuntimeNotice::ReliefStopped { why } => {
            let detail = match why.as_deref() {
                Some("entry_blocked") => labels.notice_relief_stopped_blocked_detail,
                Some("idle") => labels.notice_relief_stopped_idle_detail,
                _ => labels.notice_relief_stopped_detail,
            };
            (detail, None)
        }
        RuntimeNotice::ReliefUnavailable => (labels.notice_relief_unavailable_detail, None),
        RuntimeNotice::ReliefEnded => (labels.notice_relief_ended_detail, None),
        RuntimeNotice::RecoveryStartForced { held_by } => {
            let detail = match held_by.as_deref() {
                Some("recovery_emulator_start_commit_short") => {
                    labels.notice_recovery_start_forced_memory_detail
                }
                Some("recovery_emulator_start_behind_another") => {
                    labels.notice_recovery_start_forced_another_detail
                }
                _ => labels.notice_recovery_start_forced_detail,
            };
            (detail, None)
        }
        RuntimeNotice::RuleOutcomeUndeclared => (labels.notice_rule_outcome_undeclared_detail, None),
        RuntimeNotice::RuleMaximumNotOptedIn => {
            (labels.notice_rule_maximum_not_opted_in_detail, None)
        }
        RuntimeNotice::PlacementHeld { .. } => (labels.notice_placement_held_detail, None),
        RuntimeNotice::RestWithheld { .. } => (labels.notice_rest_withheld_detail, None),
        RuntimeNotice::ChannelSlow { .. } => (labels.notice_channel_slow_detail, None),
        RuntimeNotice::ChannelSlowAfterRestart { .. } => {
            (labels.notice_channel_slow_restart_detail, None)
        }
        RuntimeNotice::ChannelRecovered { .. } => (labels.notice_channel_recovered_detail, None),
        RuntimeNotice::MemoryShort => (labels.notice_memory_short_detail, None),
        RuntimeNotice::MemoryReady => (labels.notice_memory_ready_detail, None),
        RuntimeNotice::MemoryWaitedOut => (labels.notice_memory_waited_out_detail, None),
        RuntimeNotice::StandbySetAside { .. } => (labels.notice_standby_set_aside_detail, None),
        RuntimeNotice::PauseHeld { failure, .. } => {
            (labels.notice_pause_held_detail, failure.as_deref())
        }
        RuntimeNotice::ReadingUnresolved { .. } => (labels.notice_reading_unresolved_detail, None),
        RuntimeNotice::ReadingRecovered { .. } => (labels.notice_reading_recovered_detail, None),
        RuntimeNotice::RestHereSetAside => (labels.notice_rest_here_set_aside_detail, None),
        RuntimeNotice::RestHereNotBack { .. } => (labels.notice_rest_here_not_back_detail, None),
        RuntimeNotice::RestHereTakenMeanwhile => (labels.notice_rest_here_taken_detail, None),
        RuntimeNotice::AdbCommandRefused { .. } => {
            (labels.notice_adb_command_refused_detail, None)
        }
        RuntimeNotice::AdbServerChanged => (labels.notice_adb_server_changed_detail, None),
        RuntimeNotice::GateProgramRefused { .. } => {
            (labels.notice_gate_program_refused_detail, None)
        }
        RuntimeNotice::GateRefusalsCounted { .. } => {
            (labels.notice_gate_refusals_counted_detail, None)
        }
        RuntimeNotice::GateRefusalsObserved { .. } => {
            (labels.notice_gate_refusals_observed_detail, None)
        }
        RuntimeNotice::GateServerClosed => (labels.notice_gate_server_closed_detail, None),
        RuntimeNotice::GateServerStarted => (labels.notice_gate_server_started_detail, None),
        RuntimeNotice::GateServerTakenOn => (labels.notice_gate_server_taken_on_detail, None),
        RuntimeNotice::GateRelieved => (labels.notice_gate_relieved_detail, None),
        RuntimeNotice::GateNewsLost => (labels.notice_gate_news_lost_detail, None),
        RuntimeNotice::GateNotStanding { .. } => (labels.notice_gate_not_standing_detail, None),
        RuntimeNotice::GateServerUnready { .. } => {
            (labels.notice_gate_server_unready_detail, None)
        }
        RuntimeNotice::GateClosesCounted => (labels.notice_gate_closes_counted_detail, None),
        RuntimeNotice::GateServerLeft { trouble } => {
            let detail = match trouble.as_deref() {
                Some("elsewhere_close_refused") => labels.notice_gate_server_left_refused_detail,
                Some("elsewhere_untold") => labels.notice_gate_server_left_untold_detail,
                _ => labels.notice_gate_server_left_detail,
            };
            (detail, None)
        }
        RuntimeNotice::GateStepUntold { trouble } => {
            let detail = match trouble.as_deref() {
                Some("job_unnamed") => labels.notice_gate_step_unnamed_detail,
                Some("job_unseen") => labels.notice_gate_step_unseen_detail,
                _ => labels.notice_gate_step_untold_detail,
            };
            (detail, None)
        }
        RuntimeNotice::CapacityGateClosed { .. } => (labels.notice_capacity_closed_detail, None),
        RuntimeNotice::CapacityGateOpened => (labels.notice_capacity_opened_detail, None),
        RuntimeNotice::DeviceWatchRecovered => (labels.notice_watch_recovered_detail, None),
        RuntimeNotice::DeviceWatchLinesSkipped => {
            (labels.notice_watch_lines_skipped_detail, None)
        }
        RuntimeNotice::CalibrationRefined => (labels.notice_calibration_refined_detail, None),
        RuntimeNotice::CalibrationRefinementRefused { .. } => {
            (labels.notice_calibration_refinement_refused_detail, None)
        }
    };
    let mut lines = vec![field(labels, "pause_outcome", detail.to_owned(), notice.code())];
    // A switch that keeps failing (Runtime 0.12.147) names the step its latest failure was at.
    if let RuntimeNotice::SwitchFailing { step: Some(step), .. } = notice {
        lines.push(field(labels, "switch_step", labels.switch_step(step).to_owned(), step.clone()));
    }
    // A placement of the emulator host program held (Runtime 0.12.155) names what held it.
    if let RuntimeNotice::PlacementHeld { hold: Some(hold) } = notice {
        let words = labels.placement_hold(hold).to_owned();
        lines.push(field(labels, "placement_hold", words, hold.clone()));
    }
    // A rest withheld (Runtime 0.12.181) names what held it; a channel judged slow or back
    // (0.12.181) names which channel.
    if let RuntimeNotice::RestWithheld { hold: Some(hold) } = notice {
        let words = labels.idle_hold(hold).to_owned();
        lines.push(field(labels, "idle_hold", words, hold.clone()));
    }
    if let RuntimeNotice::ChannelSlow { signal: Some(signal) }
    | RuntimeNotice::ChannelSlowAfterRestart { signal: Some(signal) }
    | RuntimeNotice::ChannelRecovered { signal: Some(signal) } = notice
    {
        let words = labels.signal_kind(signal).to_owned();
        lines.push(field(labels, "signal_kind", words, signal.clone()));
    }
    // A standby package set aside (Runtime 0.12.192) names why.
    if let RuntimeNotice::StandbySetAside { problem: Some(problem) } = notice {
        let words = labels.standby_problem(problem).to_owned();
        lines.push(field(labels, "standby_problem", words, problem.clone()));
    }
    // #524 509y: why a task is held paused (Runtime 0.12.163), and what a reading's last miss was
    // (0.12.161).
    if let RuntimeNotice::PauseHeld { cause: Some(cause), .. } = notice {
        let words = labels.pause_cause(cause).to_owned();
        lines.push(field(labels, "pause_cause", words, cause.clone()));
    }
    if let RuntimeNotice::ReadingUnresolved { problem: Some(problem) }
    | RuntimeNotice::ReadingRecovered { problem: Some(problem) } = notice
    {
        let words = labels.reading_problem(problem).to_owned();
        lines.push(field(labels, "reading_problem", words, problem.clone()));
    }
    // A member a failed move stopped and did not get back in front (Runtime 0.12.193) names why
    // its start was not tried, in the words of a rest withheld; commands the adb guard refused
    // (0.12.194) name why.
    if let RuntimeNotice::RestHereNotBack { hold: Some(hold) } = notice {
        let words = labels.idle_hold(hold).to_owned();
        lines.push(field(labels, "rest_here_hold", words, hold.clone()));
    }
    if let RuntimeNotice::AdbCommandRefused { refusal: Some(refusal) } = notice {
        let words = labels.adb_refusal(refusal).to_owned();
        lines.push(field(labels, "adb_refusal", words, refusal.clone()));
    }
    // Runtime 0.12.197: why the adb gate turned a program away, and what it wanted; what keeps the
    // gate from its port, or its server from its own.
    if let RuntimeNotice::GateProgramRefused { refusal: Some(refusal), .. }
    | RuntimeNotice::GateRefusalsCounted { refusal: Some(refusal), .. }
    | RuntimeNotice::GateRefusalsObserved { refusal: Some(refusal), .. } = notice
    {
        let words = labels.gate_refusal(refusal).to_owned();
        lines.push(field(labels, "adb_gate_refusal", words, refusal.clone()));
    }
    // Runtime 0.12.198: of a program an external step started, what it asked beyond the device the
    // step lends it, in the adb guard's words.
    if let RuntimeNotice::GateProgramRefused { beyond_lent: Some(beyond), .. }
    | RuntimeNotice::GateRefusalsCounted { beyond_lent: Some(beyond), .. }
    | RuntimeNotice::GateRefusalsObserved { beyond_lent: Some(beyond), .. } = notice
    {
        let words = labels.adb_refusal(beyond).to_owned();
        lines.push(field(labels, "beyond_lent", words, beyond.clone()));
    }
    if let RuntimeNotice::GateProgramRefused { request: Some(request), .. } = notice {
        let words = labels.gate_request(request).to_owned();
        lines.push(field(labels, "adb_request", words, request.clone()));
    }
    if let RuntimeNotice::GateNotStanding { trouble: Some(trouble) }
    | RuntimeNotice::GateServerUnready { trouble: Some(trouble) }
    | RuntimeNotice::GateServerLeft { trouble: Some(trouble) }
    | RuntimeNotice::GateStepUntold { trouble: Some(trouble) } = notice
    {
        let words = labels.gate_trouble(trouble).to_owned();
        lines.push(field(labels, "adb_gate_trouble", words, trouble.clone()));
    }
    // Runtime 0.12.198: what the volume that closed the disk capacity gate is used for; why a
    // refined factor of a display calibration did not hold, and why the target that kept its page
    // from being recognised did.
    if let RuntimeNotice::CapacityGateClosed { purposes } = notice {
        if !purposes.is_empty() {
            let words: Vec<&str> = purposes.iter().map(|word| labels.capacity_purpose(word)).collect();
            let shown = words.join(labels.tasks_also_join);
            lines.push(field(labels, "capacity_purposes", shown, purposes.join(", ")));
        }
    }
    if let RuntimeNotice::CalibrationRefinementRefused { problem, unmet } = notice {
        if let Some(problem) = problem {
            let words = labels.display_problem(problem).to_owned();
            lines.push(field(labels, "display_problem", words, problem.clone()));
        }
        if let Some(unmet) = unmet {
            let words = labels.unmet_target_problem(unmet).to_owned();
            lines.push(field(labels, "unmet_target_problem", words, unmet.clone()));
        }
    }
    if let Some(code) = cause {
        let words = outcome_short(labels, code).unwrap_or_else(|| code.to_owned());
        lines.push(field(labels, "cause_code", words, code.to_owned()));
    }
    lines
}

/// Runtime 0.12.197: the two lines of a program the adb gate turned away for the first time that its
/// record cannot say (`contracts/runtime-config.md:2776-2783`): which program it was, read from the
/// fact `provider.adb_gate` as the workbench last read it (`adb_gate::whom`: the rows of the record's
/// reason first turned away by the time it was recorded), its full path as the gate saw it, this
/// machine's own, never copied into a report; and what lets it through, by the reason
/// (`adb_gate::allow_way`), naming the developer declaration where the list of programs let through
/// is behind it. For everyone: neither line waits for the declaration.
fn gate_refused_lines(
    labels: &Labels,
    refusal: Option<&str>,
    recorded_at_unix_ms: u64,
    gate: &GateSeen,
) -> Vec<FieldLine> {
    let program = |row: &RefusedProgram| {
        row.program.clone().unwrap_or_else(|| labels.gate_program_untold.to_owned())
    };
    let who = match adb_gate::whom(gate.read.as_ref(), refusal, recorded_at_unix_ms) {
        Whom::One(row) => program(&row),
        Whom::Several(rows) => {
            let names: Vec<String> = rows.iter().map(program).collect();
            fill(labels.gate_who_several, &[&names.join("; ")])
        }
        Whom::NotRead => labels.gate_who_not_read.to_owned(),
        Whom::NoGate => labels.gate_who_no_gate.to_owned(),
        Whom::Unread => labels.gate_who_unread.to_owned(),
        Whom::NotAmong => labels.gate_who_not_among.to_owned(),
    };
    let way = match adb_gate::allow_way(refusal, gate.developer) {
        AllowWay::UseProtectedAdb => labels.gate_way_protected_adb,
        AllowWay::AddToList { unlocked: false } => labels.gate_way_add_locked,
        AllowWay::AddToList { unlocked: true } => labels.gate_way_add_unlocked,
        AllowWay::ReinstallTools => labels.gate_way_reinstall,
        AllowWay::Never => labels.gate_way_never,
        AllowWay::NothingToDo => labels.gate_way_nothing,
        AllowWay::ChangeTheStep => labels.gate_way_change_step,
        AllowWay::StepUntold => labels.gate_way_step_untold,
        AllowWay::NoAdvice => labels.gate_way_no_advice,
    };
    vec![
        field(labels, "adb_gate_who", who, ""),
        field(labels, "adb_gate_allow", way.to_owned(), ""),
    ]
}

/// The frame pane. A frame is read on demand for the selected event only, and
/// only after the ledger says the material was not evicted. The read runs on
/// the window's frame slot (`FrameSlot::read`), which hands back the bytes and
/// a `Phrase`; the pane's note is kept with the request, so a paint while the
/// read runs, or after it, says it again in the language shown then. A new
/// request takes a clone of the material reader the window's reader published;
/// a read that finds it latched, or unusable, asks the window's reader for a
/// new one, for the request after it.
fn update_frame(
    window: &LedgerWindow,
    ledger: &LedgerHandle,
    state: &LedgerState,
    labels: &Labels,
    snapshot: u64,
    target: Option<FrameTarget>,
    payload_frame_size: Option<(f32, f32)>,
    none_note: String,
) {
    let slot = &ledger.frame;
    let Some(target) = target else {
        clear_frame(window, slot, none_note);
        return;
    };
    // The record names its material's eviction: the same sentence as a read that finds it cleaned
    // up, the eviction's positions left to the event's own detail.
    if target.eviction.is_some() {
        clear_frame(window, slot, labels.frame_material_cleaned.to_owned());
        return;
    }
    if target.artifact.byte_count > MAX_FRAME_BYTES {
        clear_frame(
            window,
            slot,
            fill(
                labels.frame_too_large,
                &[&target.artifact.byte_count.to_string(), &MAX_FRAME_BYTES.to_string()],
            ),
        );
        return;
    }
    // Published together with the open face, so only a window still opening
    // has none; it paints no frame.
    let Some(reader) = state.reader.as_ref() else {
        clear_frame(window, slot, labels.ledger_opening.to_string());
        return;
    };
    let reading = {
        let bytes = target.artifact.byte_count.to_string();
        phrase(move |labels| fill(labels.frame_reading, &[&bytes]))
    };
    let generation = {
        let mut request = slot.request();
        if let Some(held) =
            request.as_ref().filter(|held| held.sequence == target.event.sequence)
        {
            window.set_frame_note((held.note)(labels).into());
            return;
        }
        let generation = slot.next_generation();
        *request = Some(FrameRequest {
            sequence: target.event.sequence,
            generation,
            decoded: None,
            note: Arc::clone(&reading),
        });
        generation
    };
    window.set_frame_ready(false);
    window.set_frame_note(reading(labels).into());
    let (id, session) = (ledger.id, state.tag.session);
    let rebuild = move || crate::ledger::refresh_reader(id, session);
    let started = slot.read(
        window,
        reader.clone(),
        target,
        snapshot,
        generation,
        payload_frame_size,
        rebuild,
    );
    // No read runs. The request is dropped, so choosing the event again retries.
    if let Err(error) = started {
        clear_frame(window, slot, fill(labels.thread_failed, &[&error.to_string()]));
    }
}

fn clear_frame(window: &LedgerWindow, slot: &FrameSlot, note: String) {
    slot.clear();
    window.set_frame_ready(false);
    window.set_frame_note(note.into());
}

/// A frame read come back for the request still current, painted in the
/// language shown now: the pane's note, and the frame once it is verified and
/// decoded.
pub fn frame_read(
    window: &LedgerWindow,
    ui: &Ui,
    note: Phrase,
    painted: Result<(u32, u32, Vec<u8>), Phrase>,
    payload_frame_size: Option<(f32, f32)>,
) {
    let labels = ui.labels();
    window.set_frame_note(note(labels).into());
    match painted {
        Ok((width, height, rgba)) => {
            let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
            buffer.make_mut_bytes().copy_from_slice(&rgba);
            window.set_frame_image(Image::from_rgba8(buffer));
            window.set_frame_ready(true);
            // The payload did not state a size; the verified frame does.
            if payload_frame_size.is_none() {
                window.set_canvas_width(width as f32);
                window.set_canvas_height(height as f32);
                window.set_frame_size_text(
                    fill(labels.frame_size, &[&width.to_string(), &height.to_string()]).into(),
                );
            }
        }
        Err(_) => window.set_frame_ready(false),
    }
}

/// What the pane says of a verified frame: its decoded size.
pub fn verified_phrase(width: u32, height: u32) -> Phrase {
    let (width, height) = (width.to_string(), height.to_string());
    phrase(move |labels| fill(labels.frame_verified, &[&width, &height]))
}

/// What the pane says of a frame whose PNG does not decode: the decoder's words.
pub fn decode_failed(error: String) -> Phrase {
    phrase(move |labels| fill(labels.frame_decode_failed, &[&error]))
}

/// Why the read face gave no material, in one sentence a person reads, by its state: a frame
/// cleaned up by its retention (an eviction observed, or the limit `evicted` or
/// `pending_eviction`), gone, or never kept is the ordinary case and says only that; a check, a
/// whole copy, a request or a read that went wrong says so and points at the technical log
/// ([`log_outcome`]). The codes and the reader's own failure text are not shown: until UI v0.12.46
/// they were, the client's English and all.
pub fn outcome_phrase(outcome: &MaterialOutcome) -> Phrase {
    let state = outcome.state;
    let cleaned = outcome.eviction.is_some()
        || matches!(
            outcome.limit,
            Some(RuntimeMaterialReadLimit::Evicted | RuntimeMaterialReadLimit::PendingEviction)
        );
    phrase(move |labels| {
        match state {
            RuntimeMaterialReadState::Missing if cleaned => labels.frame_material_cleaned,
            RuntimeMaterialReadState::Missing => labels.frame_material_missing,
            RuntimeMaterialReadState::NotProvided => labels.frame_material_not_provided,
            RuntimeMaterialReadState::IntegrityFailed => labels.frame_material_integrity_failed,
            RuntimeMaterialReadState::SourceIncomplete => labels.frame_material_incomplete,
            RuntimeMaterialReadState::RequestDenied => labels.frame_material_denied,
            // `Verified` without the bytes is no answer a read face gives; said as a failed read.
            RuntimeMaterialReadState::ReadFailed | RuntimeMaterialReadState::Verified => {
                labels.frame_material_read_failed
            }
        }
        .to_owned()
    })
}

/// What [`outcome_phrase`] leaves out, into the technical log, verbatim: the state and the limit
/// as their codes, the eviction observed (its disposition and positions) and the reader's own
/// failure text. A frame gone or never kept goes in quietly; any other state puts the log's place
/// on the windows, as the pane's sentence says.
pub fn log_outcome(outcome: &MaterialOutcome) {
    let mut line = format!("no frame material: state {}", code(&outcome.state));
    if let Some(limit) = &outcome.limit {
        line.push_str(&format!(", limit {}", code(limit)));
    }
    if let Some(eviction) = &outcome.eviction {
        let eviction = Eviction::of(eviction);
        let disposition = eviction.disposition.as_deref().unwrap_or("none");
        line.push_str(&format!(", eviction {disposition} intent #{}", eviction.intent));
        if let Some(terminal) = eviction.terminal {
            line.push_str(&format!(" -> #{terminal}"));
        }
        line.push_str(&format!(" through #{}", eviction.through));
    }
    if let Some(failure) = &outcome.failure {
        line.push_str(&format!(", {failure}"));
    }
    match outcome.state {
        RuntimeMaterialReadState::Missing | RuntimeMaterialReadState::NotProvided => {
            report::log_quiet("acui-frame", &line);
        }
        _ => report::log("acui-frame", &line),
    }
}

/// What an eviction observation says, as plain values a worker can hand back.
struct Eviction {
    disposition: Option<String>,
    intent: u64,
    terminal: Option<u64>,
    through: u64,
}

impl Eviction {
    fn of(eviction: &ArtifactEvictionObservation) -> Self {
        Self {
            disposition: eviction.disposition.as_ref().map(code),
            intent: eviction.intent.sequence,
            terminal: eviction.terminal_event.map(|terminal| terminal.sequence),
            through: eviction.through_sequence,
        }
    }

}

/// An event's row in the middle list, shown under `fold`.
fn event_item(labels: &Labels, state: &LedgerState, event: &ProjectedEvent, fold: Fold) -> RowItem {
    let raw_type = code(&event.event_type);
    // A run a person stopped (UI-3e3): no failure, so not in a failure's red, its level the
    // Runtime's still.
    let stopped = stop_marked(event);
    // A record of a pause's life (#480 PG-2d) says which moment after its name, and a record of an
    // unavailable instance's probes or of its facts nearing their bound (Runtime 0.12.76), or of
    // an entry block (0.12.77), which notice; its name and level stay the Runtime's.
    let short = pause_moment(event)
        .map(|moment| pause_life_short(labels, &moment).to_owned())
        .or_else(|| runtime_notice(event).map(|notice| notice_short(labels, &notice).to_owned()))
        // #524 510a: a client action says which control it was.
        .or_else(|| client_control(event).map(|control| control_words(labels, control)))
        // A live view's two records (`ledger` 20) say which they are, and an end how it ended when
        // the page carries it.
        .or_else(|| live_view_record(event).map(|record| live_view_short(labels, &record)))
        // The ledger's records of its own background check (`ledger` 21) say which they are.
        .or_else(|| {
            ledger_check_record(event).map(|record| ledger_check_short(labels, &record).to_owned())
        })
        // #524 510b: a lifecycle record says its phase, on a page that asked for it.
        .or_else(|| lifecycle_phase(event).map(|phase| phase_words(labels, &phase)))
        // Workflow #515 ACIPB-WIRE: an input an ACIPB touch refused says that nothing was pressed.
        .or_else(|| acipb_refusal(event).map(|refusal| acipb_short(labels, &refusal).to_owned()))
        // A held task a person released (Runtime 0.12.183) says so, and with which word.
        .or_else(|| pause_released(event).map(|released| released_short(labels, &released)));
    let event_name = match short {
        Some(short) => format!("{} · {}", event_text(labels, &raw_type), short),
        None => event_text(labels, &raw_type),
    };
    RowItem {
        recovery: false,
        folded: fold == Fold::Recovered,
        member: fold == Fold::Burst,
        sequence_text: event.sequence.to_string().into(),
        clock: format_clock(event.timestamp_unix_ms).into(),
        level: labels.levels[severity_index(event.severity)].into(),
        level_tone: if stopped { STOPPED_TONE } else { severity_tone(event.severity) },
        module: module_text(labels, event.origin.module()).into(),
        event_name: event_name.into(),
        event_raw: raw_type.into(),
        // The port the map gives the linked instance; the id itself when the map gives none —
        // never a port the ledger did not state.
        port: match event.links.instance_id() {
            None => labels.host.to_string(),
            Some(id) => match state.port_bindings().and_then(|map| map.port_of.get(id)) {
                Some(port) => port.to_string(),
                None => short_id(&code(id)),
            },
        }
        .into(),
        note: if fold == Fold::Recovered {
            labels.recovered_badge
        } else if stopped {
            labels.stopped_badge
        } else {
            ""
        }
        .into(),
        link_id: links_named(&event.links)
            .first()
            .map(|(_, value)| short_id(value))
            .unwrap_or_default()
            .into(),
        ..RowItem::default()
    }
}

/// A burst's line (#524): its newest row as that row shows, the positions it spans and how many
/// rows it holds in a capsule, which says a click opens it or, while open, closes it. Its rows
/// are alike ([`acui_model::BURST_MIN`]), so the newest one's name, level and port are theirs.
fn burst_item(
    labels: &Labels,
    state: &LedgerState,
    members: &[&ProjectedEvent],
    open: bool,
) -> RowItem {
    let (Some(newest), Some(oldest)) = (members.first(), members.last()) else {
        return RowItem::default();
    };
    let words = if open { labels.burst_open } else { labels.burst_closed };
    let capsule = fill(
        words,
        &[&oldest.sequence.to_string(), &newest.sequence.to_string(), &members.len().to_string()],
    );
    RowItem {
        burst: true,
        capsule: capsule.into(),
        link_id: Default::default(),
        ..event_item(labels, state, newest, Fold::Not)
    }
}

fn recovery_text(labels: &Labels, group: &RecoveryGroup) -> String {
    let evidence = group
        .evidence
        .iter()
        .map(|(failure, success)| match success {
            Some(success) => fill(
                labels.failed_recovered,
                &[&failure.to_string(), &success.to_string()],
            ),
            None => fill(labels.failed_only, &[&failure.to_string()]),
        })
        .collect::<Vec<_>>()
        .join(labels.join);
    let mut text = format!(
        "{}{} · {} · {evidence}",
        labels.run_prefix,
        short_id(&group.run_id),
        labels.recovery_states[recovery_index(group.state)]
    );
    if !group.gaps.is_empty() {
        text.push_str(labels.gap_prefix);
        text.push_str(
            &group
                .gaps
                .iter()
                .map(|gap| labels.recovery_gap(&code(gap)).to_string())
                .collect::<Vec<_>>()
                .join(labels.join),
        );
    }
    text
}

/// Whether the ledger read whole: offline, the opening's statement; online,
/// what the pages read at the current pin said (`read_scope`), and "not read
/// yet" before the first of them came back — never "whole" before a read.
fn integrity_text(labels: &Labels, card: &InstanceCard) -> String {
    match (&card.corrupt_tail, card.read_complete) {
        (None, None) => labels.integrity_unread.to_string(),
        (None, Some(true)) if card.backend == "sqlite" => labels.integrity_ok_sqlite.to_string(),
        (None, Some(true)) if card.backend == "runtime" => labels.integrity_ok_pages.to_string(),
        (None, Some(true)) => labels.integrity_ok.to_string(),
        (tail, complete) => fill(
            labels.integrity_bad,
            &[
                &complete.map_or_else(|| labels.integrity_unread.to_string(), |c| c.to_string()),
                tail.as_deref().unwrap_or(labels.none),
            ],
        ),
    }
}

fn count_text(labels: &Labels, count: LedgerCount) -> String {
    match count {
        LedgerCount::Counted(count) => count.to_string(),
        LedgerCount::VerifiedPrefix(count) => {
            fill(labels.count_verified_prefix, &[&count.to_string()])
        }
        LedgerCount::NoRepairLog => labels.count_no_repair_log.to_string(),
        LedgerCount::NotStatedByRuntime => labels.count_not_stated.to_string(),
    }
}

fn writer_text(labels: &Labels, writer: &WriterFacts) -> String {
    match writer {
        WriterFacts::Absent => labels.writer_absent.to_string(),
        WriterFacts::Locked { byte_count } => {
            fill(labels.writer_locked, &[&byte_count.to_string()])
        }
        WriterFacts::Readable { owner_id, pid, active, started_at_unix_ms } => fill(
            if *active { labels.writer_running } else { labels.writer_stopped },
            &[owner_id, &pid.to_string(), &format_full(*started_at_unix_ms)],
        ),
        WriterFacts::Runtime { pid, owner_epoch, started_at_unix_ms } => fill(
            labels.writer_runtime,
            &[&pid.to_string(), owner_epoch, &format_full(*started_at_unix_ms)],
        ),
    }
}

/// The read-face line: online; offline, and who asked for it — `--source
/// offline`, or, in a window of `auto` (`auto` is whether the window is one),
/// a person's press, the only way such a window reads offline; or, for `auto`,
/// why it reads nothing.
fn source_text(labels: &Labels, state: &LedgerState, auto: bool) -> String {
    let mut text = match state.offline_reason() {
        None => labels.source_online.to_string(),
        Some(OfflineReason::Requested) if auto => labels.source_offline_pressed.to_string(),
        Some(OfflineReason::Requested) => labels.source_offline_requested.to_string(),
        Some(OfflineReason::RuntimeInfoAbsent) => labels.source_offline_absent.to_string(),
        Some(OfflineReason::ConnectFailed { code, operation }) => {
            fill(labels.source_offline_failed, &[code, operation])
        }
    };
    // The ledger's own words, verbatim, and its io kind: only `not_found`
    // says the state root has no ledger yet.
    if let Phase::Unopened { failure, .. } = &state.phase {
        let detail = failure.detail.as_deref().unwrap_or(labels.none);
        text.push_str(" · ");
        text.push_str(&fill(labels.source_unopened, &[failure.code, failure.operation, detail]));
        if let Some(kind) = &failure.io_kind {
            text.push_str(&fill(labels.io_kind_text, &[kind]));
        }
        // A state root with no ledger yet is a first run, not a failure: it
        // gets the start hint instead of the error category's sentence.
        if failure.code == "ledger_io" && failure.io_kind.as_deref() == Some("not_found") {
            text.push_str(" · ");
            text.push_str(labels.source_unopened_hint);
        } else if let Some(words) = outcome_sentence(labels, failure.code) {
            text.push_str(" · ");
            text.push_str(&words);
        }
        if failure.code == "ledger_read_budget_exceeded" {
            text.push_str(" · ");
            let deadline = acui_model::tuning::get().ledger_offline_open().as_secs().to_string();
            text.push_str(&fill(labels.source_unopened_budget_hint, &[&deadline]));
        }
    }
    text
}

/// How long ago `timestamp_unix_ms` was, in its largest whole unit: the ledger card's age, and
/// how long a Lab recording has held its instance, on a pause line and an account's card.
pub fn age_text(labels: &Labels, timestamp_unix_ms: u64) -> String {
    let seconds = seconds_since(timestamp_unix_ms).max(0);
    let (template, value) = if seconds >= 86_400 {
        (labels.age_days, seconds / 86_400)
    } else if seconds >= 3_600 {
        (labels.age_hours, seconds / 3_600)
    } else if seconds >= 60 {
        (labels.age_minutes, seconds / 60)
    } else {
        (labels.age_seconds, seconds)
    };
    fill(template, &[&value.to_string()])
}

fn frame_size_text(labels: &Labels, frame_size: Option<(f32, f32)>) -> String {
    match frame_size {
        Some((width, height)) => fill(
            labels.frame_size,
            &[&(width as u32).to_string(), &(height as u32).to_string()],
        ),
        None => labels.frame_size_missing.to_string(),
    }
}

/// A refused query names its code, the contract's or the console's own; the
/// code's words follow it. `again` says how a person reads a page the Runtime
/// did not answer again, from where it failed (`reason_text`).
fn query_error_text(labels: &Labels, error: Option<&QueryError>, again: &str) -> String {
    match error {
        None => String::new(),
        Some(QueryError::IdNotCanonical) => labels.filter_id_error.to_string(),
        Some(QueryError::InstanceFilterConflict) => labels.filter_instance_conflict.to_string(),
        Some(QueryError::Rejected(reason)) => {
            let text = fill(labels.filter_rejected, &[reason]);
            match outcome_sentence(labels, reason) {
                Some(words) => format!("{text} · {words}"),
                None => text,
            }
        }
        // The read face's own words, and, when the error carries a code, that
        // code's words after them.
        Some(QueryError::ReadFailed { text, code }) => {
            fill(labels.read_failed, &[&reason_text(labels, text, *code, again)])
        }
    }
}

/// A read's own words, then the words of the outcome code beneath them: for a
/// page the Runtime did not answer (`UNANSWERED_PAGE_CODES`), why, by its
/// code, then how a person reads it again (`again`, which depends on where
/// the page failed), since the window does not ask it again by itself; for
/// the console's own code, its sentence and handling.
fn reason_text(labels: &Labels, text: &str, code: Option<&'static str>, again: &str) -> String {
    let words = match code {
        Some(code) if UNANSWERED_PAGE_CODES.contains(&code) => {
            let why = if code == WRITER_RESPONSE_TIMEOUT {
                labels.page_writer_timeout
            } else {
                labels.page_budget_refused
            };
            Some(fill(labels.outcome_words, &[&fill(why, &[code]), again]))
        }
        Some(code) => outcome_sentence(labels, code),
        None => None,
    };
    match words {
        Some(words) => format!("{text} · {words}"),
        None => text.to_owned(),
    }
}

/// Why a frame's own events could not be read. A lookup that failed is not
/// asked again for the row still selected, "read earlier" included: it is
/// read again for a row selected anew after the view starts over.
fn frame_failure_text(labels: &Labels, failure: &FrameLookupError) -> String {
    match failure {
        FrameLookupError::Incomplete => labels.source_incomplete.to_owned(),
        FrameLookupError::Read { text, code } => {
            reason_text(labels, text, *code, labels.frame_read_again)
        }
    }
}

/// A code on a card line, which does not wrap: the code, and its short words
/// when it has any. The resume line says a status read's failure the same way.
pub fn code_short(labels: &Labels, code: &str) -> String {
    match outcome_short(labels, code) {
        Some(short) => format!("{code} · {short}"),
        None => code.to_string(),
    }
}

fn backend_text(labels: &Labels, backend: &str) -> String {
    match backend {
        "segment" => labels.storage_segments.to_string(),
        "sqlite" => labels.storage_sqlite.to_string(),
        "runtime" => labels.storage_runtime.to_string(),
        other => other.to_string(),
    }
}

fn module_text(labels: &Labels, module: OriginModule) -> String {
    let raw = module.as_str();
    match module_names(raw) {
        Some((zh, en)) => pick(labels, zh, en).to_string(),
        None => raw.to_string(),
    }
}

fn event_text(labels: &Labels, raw: &str) -> String {
    match event_type_names(raw) {
        Some((zh, en)) => pick(labels, zh, en).to_string(),
        None => raw.to_string(),
    }
}

const fn pick(labels: &Labels, zh: &'static str, en: &'static str) -> &'static str {
    match labels.tongue {
        Language::Zh => zh,
        Language::En => en,
    }
}

fn views_text(labels: &Labels, event: &ProjectedEvent) -> String {
    event
        .views
        .iter()
        .map(|view| {
            ALL_TABS
                .iter()
                .position(|tab| tab == view)
                .map(|index| labels.tabs[index])
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn stamp(labels: &Labels, timestamp_unix_ms: Option<u64>) -> String {
    timestamp_unix_ms
        .map(format_full)
        .unwrap_or_else(|| labels.none.to_string())
}

const fn severity_index(severity: EventSeverity) -> usize {
    match severity {
        EventSeverity::Debug => 0,
        EventSeverity::Success => 1,
        EventSeverity::Info => 2,
        EventSeverity::Warning => 3,
        EventSeverity::Error => 4,
        EventSeverity::Fatal => 5,
    }
}

/// The colour band of a row that records a run a person stopped (`stop_marked`): info's, whatever
/// its level.
const STOPPED_TONE: i32 = 1;

const fn severity_tone(severity: EventSeverity) -> i32 {
    match severity {
        EventSeverity::Debug => 0,
        EventSeverity::Success | EventSeverity::Info => 1,
        EventSeverity::Warning => 2,
        EventSeverity::Error | EventSeverity::Fatal => 3,
    }
}

const fn sensitivity_index(sensitivity: Sensitivity) -> usize {
    match sensitivity {
        Sensitivity::Public => 0,
        Sensitivity::Internal => 1,
        Sensitivity::Sensitive => 2,
        Sensitivity::Secret => 3,
    }
}

const fn recovery_index(state: acui_rows::LedgerRecoveryState) -> usize {
    match state {
        acui_rows::LedgerRecoveryState::Recovered => 0,
        acui_rows::LedgerRecoveryState::Unresolved => 1,
        acui_rows::LedgerRecoveryState::Unknown => 2,
    }
}

/// The frame pane's view of the selected event's frame: what the ledger says
/// about it, how it was found, whether the frame's own events are still being
/// read, the positions their lookup read, and why they could not be read.
struct FrameView {
    group: FrameGroup,
    via: BasisVia,
    basis_sequence: u64,
    pending: bool,
    searched: Option<(u64, u64)>,
    failure: Option<FrameLookupError>,
}

/// The selected event's frame, found among the loaded rows and, when they hold
/// no capture of it, among the frame's own events, which the window's reader
/// reads — one query by frame id, online within a window of positions around
/// the event that names it, kept while the pane stays on that frame — so an
/// event still lands on its frame when the capture is filtered out or not
/// loaded.
fn frame_view(state: &LedgerState, model: &ViewModel) -> Option<FrameView> {
    let (basis, via) = model.selected_basis()?;
    let frame_id = *basis.links.frame_id()?;
    let frame = code(&frame_id);
    let basis_sequence = basis.sequence;
    let pending = state.frame_events.pending(&frame);
    let searched = state.frame_events.searched(&frame);
    let (extra, failure) = match state.frame_events.of(&frame) {
        Some(Ok(events)) => (events.as_slice(), None),
        Some(Err(error)) => (&[][..], Some(error.clone())),
        None => (&[][..], None),
    };
    let group = model.frame_group(&frame, extra, state.run_maps.maps());
    Some(FrameView { group, via, basis_sequence, pending, searched, failure })
}

fn is_input(event: &ProjectedEvent) -> bool {
    code(&event.event_type).starts_with("input.")
}

/// The page label shown above the frame: the page the recognition matched, or
/// that it matched none; nothing before a recognition is read.
fn page_text(labels: &Labels, group: &FrameGroup) -> String {
    match &group.recognition {
        Some((Some(page), _)) => page.clone(),
        Some((None, _)) => labels.page_unmatched.to_string(),
        None => String::new(),
    }
}

/// One sentence per input meant on the frame — its step, what was recognized,
/// what was done where — then how the frame was found when the event does not
/// name it. Where is where the input lands on the device frame, as drawn
/// (`mark_text`). A sentence that ends in its run's failed read's own words,
/// often a whole sentence with its full stop, comes last, after how the frame
/// was found, and each such sentence after the first on a line of its own, so
/// nothing is joined on after those words (UI-PT1b).
fn explain_text(labels: &Labels, frame: &FrameView, runs: &RunMapsSlot) -> String {
    let recognition = frame.group.recognition.as_ref().map(|(page, candidates)| {
        let seen = match page {
            Some(page) => fill(labels.frame_matched, &[page]),
            None => fill(labels.frame_unmatched, &[&candidates.to_string()]),
        };
        match frame.group.targets {
            (_, 0) => seen,
            (passed, total) => {
                fill(labels.frame_targets, &[&seen, &passed.to_string(), &total.to_string()])
            }
        }
    });
    let mut parts: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for mark in &frame.group.marks {
        let step = fill(labels.frame_step, &[&mark.step_index.to_string(), &mark.operation_label]);
        let done = mark_text(labels, mark, runs);
        let part = match &recognition {
            Some(seen) => fill(labels.frame_explain_full, &[&step, seen, &done]),
            None => fill(labels.frame_explain_short, &[&step, &done]),
        };
        if read_failed(mark, runs) {
            failed.push(part);
        } else {
            parts.push(part);
        }
    }
    if parts.is_empty() && failed.is_empty() {
        parts.extend(recognition);
    }
    let sequence = frame.basis_sequence.to_string();
    match frame.via {
        BasisVia::Own => {}
        BasisVia::Step => parts.push(fill(labels.frame_via_step, &[&sequence])),
        BasisVia::Input => parts.push(fill(labels.frame_via_input, &[&sequence])),
    }
    let mut text = parts.join(labels.join);
    for (index, part) in failed.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        } else if !text.is_empty() {
            text.push_str(labels.join);
        }
        text.push_str(part);
    }
    text
}

/// Whether `mark`'s sentence ends in its run's failed read's own words
/// (`run_map_text`).
fn read_failed(mark: &Mark, runs: &RunMapsSlot) -> bool {
    matches!(mark.conversion, MarkConversion::Unknown)
        && matches!(
            mark.run.as_deref().and_then(|run| runs.failure(run)),
            Some(FrameLookupError::Read { .. })
        )
}

/// The sentence of an effect intent of no frame, selected (UI-PT1): its step,
/// and what it did where.
fn own_mark_text(labels: &Labels, mark: &Mark, runs: &RunMapsSlot) -> String {
    let step = fill(labels.frame_step, &[&mark.step_index.to_string(), &mark.operation_label]);
    fill(labels.frame_explain_short, &[&step, &mark_text(labels, mark, runs)])
}

/// What an input did where: its name, and its points in order, in the device
/// frame's pixels, as drawn (UI-PT1). An input not converted says so after its
/// name, and one whose run's display map is not known says why: being read, not
/// read whole, or not read, then the read's own words and how to read it again.
/// The name and why are joined by `effect_points_explain`, not by a colon, as
/// the sentence round them already has one. The payload's JSON keeps the base
/// pixels the effect intent recorded.
fn mark_text(labels: &Labels, mark: &Mark, runs: &RunMapsSlot) -> String {
    let name = labels
        .action_kinds
        .iter()
        .find(|(kind, _)| mark.kind.starts_with(kind))
        .map_or(mark.kind.as_str(), |(_, name)| name);
    let unplaced = match mark.conversion {
        MarkConversion::AsAsked | MarkConversion::Converted => None,
        MarkConversion::NotConverted => Some(labels.effect_points_unconverted.to_owned()),
        MarkConversion::Unknown => Some(run_map_text(labels, runs, mark.run.as_deref())),
    };
    if let Some(why) = unplaced {
        return fill(labels.effect_points_explain, &[name, &why]);
    }
    let points: Vec<String> =
        mark.points.iter().map(|(x, y)| format!("({}, {})", x.round(), y.round())).collect();
    if points.is_empty() {
        name.to_string()
    } else {
        format!("{name} {}", points.join(" → "))
    }
}

/// Why an input's run's display map is not known (UI-PT1): its read failed, or
/// was not whole; else it is being read, or is asked at this paint.
fn run_map_text(labels: &Labels, runs: &RunMapsSlot, run: Option<&str>) -> String {
    match run.and_then(|run| runs.failure(run)) {
        Some(FrameLookupError::Incomplete) => labels.effect_points_incomplete.to_owned(),
        Some(FrameLookupError::Read { text, code }) => fill(
            labels.effect_points_failed,
            &[&reason_text(labels, text, *code, labels.frame_read_again)],
        ),
        None => labels.effect_points_reading.to_owned(),
    }
}

/// The coordinate space the overlays and the frame share: the frame's size,
/// else the extent of the event's overlays and the step's marks.
fn canvas_size(overlays: &[Overlay], marks: &[Mark], frame_size: Option<(f32, f32)>) -> (f32, f32) {
    match frame_size {
        Some(size) => size,
        None => {
            let points = marks.iter().flat_map(|mark| mark.points.iter().copied());
            let boxes = marks.iter().flat_map(|mark| {
                mark.boxes.iter().map(|&(x, y, width, height)| (x + width, y + height))
            });
            let extents = overlays
                .iter()
                .map(|overlay| (overlay.x + overlay.width, overlay.y + overlay.height))
                .chain(points)
                .chain(boxes);
            let (width, height) = extents
                .fold((0.0_f32, 0.0_f32), |(width, height), (x, y)| (width.max(x), height.max(y)));
            let (width, height) = (width.max(1.0), height.max(1.0));
            (width * 1.1, height * 1.1)
        }
    }
}

/// The card's instance lines. Online they come from the status read and fact
/// snapshot as last read, at the positions the first two lines state: not state
/// at the pinned snapshot. Offline they are the facts the read face replays at the pinned
/// position itself; there is no status offline. One short value per line,
/// since a line in the middle of the card cannot wrap: a failure is split into
/// its parts.
fn instance_lines(labels: &Labels, source: &SourceFacts) -> Vec<FieldLine> {
    let online = match &source.instances {
        InstancesSnapshot::Offline(facts) => return offline_instance_lines(labels, facts),
        InstancesSnapshot::Online(online) => online,
    };
    let read = match online {
        Err(failure) => {
            let text = labels.instances_unread.to_string();
            let mut lines = vec![field(labels, "runtime_instances", text, "")];
            if let Some(runtime_code) = &failure.runtime_code {
                lines.push(field(labels, "runtime_refusal", code_short(labels, runtime_code), ""));
            }
            let code = code_short(labels, failure.code);
            lines.push(field(labels, "client_error", code, failure.operation));
            if let Some((host_code, operation)) = &failure.host {
                lines.push(field(labels, "host_failure", host_code.clone(), operation.as_str()));
            }
            return lines;
        }
        Ok(read) => read,
    };
    let mut lines = vec![
        field(labels, "instances_status_at", read.status_sequence.to_string(), ""),
        field(labels, "instances_facts_at", read.facts_position.to_string(), ""),
    ];
    if read.instances.is_empty() {
        lines.push(field(labels, "runtime_instances", labels.instances_none.to_string(), ""));
    }
    for instance in &read.instances {
        let id = instance.instance_id.as_str();
        match &instance.status {
            Some(live) => {
                lines.push(field(labels, "instance_alias", live.alias.clone(), id));
                let port =
                    live.adb_port.map_or_else(|| labels.none.to_string(), |port| port.to_string());
                lines.push(field(labels, "adb_port", port, ""));
                let lease = match (live.lease_active, live.takeover_cooldown_active) {
                    (true, _) => labels.lease_active,
                    (false, true) => labels.lease_cooldown,
                    (false, false) => labels.lease_idle,
                };
                let lease = match live.queued_request_count {
                    0 => lease.to_string(),
                    queued => fill(labels.lease_queued, &[lease, &queued.to_string()]),
                };
                lines.push(field(labels, "lease", lease, ""));
            }
            None => {
                let text = labels.not_registered.to_string();
                lines.push(field(labels, "instance_alias", text, id));
            }
        }
        lines.extend(task_fact_lines(labels, instance));
    }
    lines
}

/// The offline instance lines: the pinned position, that there is no lease
/// offline, then each instance's facts; or the read face's own reason or error.
fn offline_instance_lines(labels: &Labels, facts: &OfflineFacts) -> Vec<FieldLine> {
    match facts {
        OfflineFacts::NoEvents => {
            vec![field(labels, "instance_facts", labels.facts_no_events.to_string(), "0")]
        }
        OfflineFacts::Available { position, instances } => {
            let mut header = position.to_string();
            if instances.is_empty() {
                header.push_str(" · ");
                header.push_str(labels.facts_none);
            }
            let lease = labels.offline_not_provided.to_string();
            let mut lines = vec![
                field(labels, "instance_facts", header, "offline"),
                field(labels, "lease", lease, ""),
            ];
            for instance in instances {
                let id = instance.instance_id.as_str();
                lines.push(field(labels, "instance_id", short_id(id), id));
                lines.extend(task_fact_lines(labels, instance));
            }
            lines
        }
        OfflineFacts::NotAvailable { position, reason, .. } => {
            let text = fill(labels.facts_not_available, &[reason]);
            vec![field(labels, "instance_facts", text, position.to_string())]
        }
        OfflineFacts::Failed { position, code, operation, detail, io_kind } => {
            let unread = labels.instances_unread.to_string();
            let mut lines = vec![
                field(labels, "instance_facts", unread, position.to_string()),
                field(
                    labels,
                    "facts_error",
                    code_short(labels, code),
                    operation.as_deref().unwrap_or(labels.none),
                ),
            ];
            if let Some(kind) = io_kind {
                lines.push(field(labels, "io_kind", kind.clone(), ""));
            }
            lines.push(field(labels, "facts_detail", detail.clone(), ""));
            lines
        }
    }
}

/// An instance's three task facts, or "not recorded".
fn task_fact_lines(labels: &Labels, instance: &RuntimeInstance) -> [FieldLine; 3] {
    let fact = |value: &Option<String>| {
        value.clone().unwrap_or_else(|| labels.fact_unrecorded.to_string())
    };
    [
        field(labels, "task_game", fact(&instance.game), "task.game"),
        field(labels, "task_server", fact(&instance.server), "task.server"),
        field(labels, "task_page", fact(&instance.page), "task.page"),
    ]
}

fn field(
    labels: &Labels,
    key: &str,
    value: String,
    raw: impl Into<SharedString>,
) -> FieldLine {
    FieldLine {
        label: labels.field(key).into(),
        value: value.into(),
        raw: raw.into(),
        wrap: false,
    }
}

pub fn shared(items: &[&'static str]) -> ModelRc<SharedString> {
    models(items.iter().map(|item| SharedString::from(*item)).collect())
}

pub fn models<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

/// Puts the tab names into the list the window already shows, one row at a
/// time, so the tabs drawn from it stay — and with them the keyboard focus a
/// person left on one. A new list makes the window throw every tab away and
/// build them again, and the focus goes with the tab it sat on. Only when the
/// rows differ in number (the first paint) is the list itself replaced.
fn sync_tab_labels(window: &LedgerWindow, texts: Vec<SharedString>) {
    let current = window.get_tab_labels();
    match current.as_any().downcast_ref::<VecModel<SharedString>>() {
        Some(rows) if rows.row_count() == texts.len() => {
            for (index, text) in texts.into_iter().enumerate() {
                if rows.row_data(index).as_ref() != Some(&text) {
                    rows.set_row_data(index, text);
                }
            }
        }
        _ => window.set_tab_labels(models(texts)),
    }
}
