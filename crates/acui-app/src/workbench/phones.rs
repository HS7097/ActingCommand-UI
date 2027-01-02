// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #518. Only an explicit USB read may also compare the running
//! registrations with the file. The list itself never proves ownership.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use acui_rows::format_second;
use acui_source::phone_devices::{
    self, Binding, Lang, Listing, Pair, Phone, ReadTime, Said, ScanSource, System, Target, Usb,
};

use super::model::{Model, Page};
use super::paint::{now_ms, sync, takeover_text};
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, Labels, Language, EN, ZH};
use crate::ui::{current, Ui};
use crate::{PhoneInfo, PhonesData, WorkbenchWindow};

const THREAD: &str = "acui-phones";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Read {
    Configured,
    Usb,
}

struct Request {
    read: Read,
    source: ScanSource,
    started: ReadTime,
    active: AtomicBool,
}

impl Request {
    fn live(&self, now: ReadTime) -> bool {
        self.active.load(Ordering::Acquire) && self.started.fresh(now, limit())
    }
}

enum Snapshot {
    Configured(Vec<Target>),
    Usb(Listing),
}

// Neither a timestamp nor a list (even an empty one) can outlive its source.
struct Report {
    request: Arc<Request>,
    completed: ReadTime,
    snapshot: Snapshot,
}

#[derive(Default)]
pub(super) struct Panel {
    pending: Option<Arc<Request>>,
    report: Option<Report>,
    expired: bool,
    error: Option<Said>,
}

fn read_time() -> ReadTime {
    ReadTime { at: Instant::now(), unix_ms: now_ms() }
}

/// How long a read of the page, and the list it read, count: `status_fresh_seconds` of the
/// settings file (`acui_model::tuning`), two status reads' time unless it says otherwise. Also how
/// far the monotonic and the wall clock may part.
fn limit() -> Duration {
    acui_model::tuning::get().status_fresh()
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(request) = &self.pending {
            request.active.store(false, Ordering::Release);
        }
    }
}

impl Panel {
    /// A reconnect to the same owner cannot revive either kind of read.
    pub(super) fn expire_read(&mut self) {
        if let Some(request) = &self.pending {
            request.active.store(false, Ordering::Release);
        }
        if self.report.take().is_some() || self.pending.is_some() {
            self.expired = true;
        }
    }

    // A paint or a click can notice a gap before the timer does. Withdraw
    // the ticket immediately, even if the next status or clock looks normal.
    fn invalidate_if_stale(&self, current: Option<&ScanSource>, now: ReadTime) -> bool {
        let (request, timely) = if let Some(request) = &self.pending {
            (request, request.started.fresh(now, limit()))
        } else if let Some(report) = &self.report {
            // Keep a timely, dated snapshot while status corroborates it.
            (&report.request, report.completed.elapsed(now, limit()).is_some())
        } else {
            return false;
        };
        if !timely || current != Some(&request.source) {
            request.active.store(false, Ordering::Release);
        }
        !request.active.load(Ordering::Acquire)
    }
}

pub fn install(window: &WorkbenchWindow) {
    window.on_phones_open(|| {
        if let Some(ui) = current() {
            let mut model = ui.model.borrow_mut();
            if model.page() == Page::Settings && model.phones.is_none() {
                model.phones = Some(Panel::default());
                drop(model);
                refresh(&ui, Read::Configured);
            }
        }
    });
    window.on_phones_refresh(|| {
        if let Some(ui) = current() {
            refresh(&ui, Read::Configured);
        }
    });
    window.on_phones_scan(|| {
        if let Some(ui) = current() {
            refresh(&ui, Read::Usb);
        }
    });
}

pub fn back(ui: &Ui) {
    ui.model.borrow_mut().phones = None;
    paint(ui);
}

/// Losing evidence only withdraws a result. Never schedule a replacement.
pub(super) fn check_freshness(ui: &Ui) {
    let mut model = ui.model.borrow_mut();
    if model.phones.is_none() {
        return;
    }
    let source = model.phone_source();
    let Some(panel) = &mut model.phones else { return };
    if !panel.expired && panel.invalidate_if_stale(source.as_ref(), read_time()) {
        panel.expire_read();
    }
    if !panel.expired {
        return;
    }
    drop(model);
    if ui.workbench().is_some_and(|window| !window.get_phones().failed) {
        paint(ui);
    }
}

fn refresh(ui: &Ui, read: Read) {
    let mut model = ui.model.borrow_mut();
    let source = model.phone_source();
    let Some(panel) = &mut model.phones else { return };
    if panel.pending.is_some() {
        return;
    }
    panel.error = None;
    let started = read_time();
    let Some(source) = source.filter(|source| {
        started.valid() && (read == Read::Configured
            || (!panel.expired && panel.report.is_some() && !panel.invalidate_if_stale(Some(source), started)))
    }) else {
        panel.expire_read();
        panel.expired = true;
        drop(model);
        paint(ui);
        return;
    };
    let token = Arc::new(Request { read, source, started, active: AtomicBool::new(true) });
    panel.pending = Some(Arc::clone(&token));
    panel.report = None;
    panel.expired = false;
    drop(model);
    let Ok(launcher) = &ui.launcher else {
        settle(ui, &token, Err(Said::new(ZH.runners_no_settings, EN.runners_no_settings)));
        return;
    };
    let state = launcher.state_root.clone();
    let place = (launcher.checked_root.clone(), launcher.tool_paths());
    let request = Arc::clone(&token);
    let spawned = spawn_worker(THREAD, move || {
        let result = catch_unwind(AssertUnwindSafe(|| {
            if !request.live(read_time()) {
                return Err(Said::new(ZH.phones_expired, EN.phones_expired));
            }
            if read == Read::Configured {
                return phone_devices::configured(&state, &request.source).map(Snapshot::Configured);
            }
            let (Some(root), Ok(paths)) = place else {
                return Err(Said::new(ZH.phones_no_lab, EN.phones_no_lab));
            };
            if !crate::install::same_place(&root, &paths.root) {
                return Err(Said::new(ZH.phones_wrong_root, EN.phones_wrong_root));
            }
            crate::install::check_start_root(&root, &state)
                .map_err(|_| Said::new(ZH.phones_wrong_root, EN.phones_wrong_root))?;
            phone_devices::list(&root, &state, &request.source, || request.live(read_time()))
                .map(Snapshot::Usb)
        }))
        .unwrap_or_else(|_| Err(Said::new(ZH.phones_interrupted, EN.phones_interrupted)))
        .map(|snapshot| (snapshot, read_time()));
        report::post(THREAD, move || {
            if let Some(ui) = current() {
                settle(&ui, &request, result);
            }
        });
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        settle(ui, &token, Err(Said::new(fill(ZH.thread_failed, &[&why]), fill(EN.thread_failed, &[&why]))));
    } else {
        paint(ui);
    }
}

fn settle(ui: &Ui, token: &Arc<Request>, result: Result<(Snapshot, ReadTime), Said>) {
    if result.is_err() {
        report::log(THREAD, "phone read failed");
    }
    let mut model = ui.model.borrow_mut();
    let source = model.phone_source();
    let Some(panel) = &mut model.phones else { return };
    if !panel.pending.as_ref().is_some_and(|pending| Arc::ptr_eq(pending, token)) {
        return;
    }
    panel.pending = None;
    match result {
        Ok((snapshot, completed)) if !panel.expired && token.active.load(Ordering::Acquire)
            && token.source.accepts(source.as_ref(), token.started, completed, read_time(), limit()) =>
        {
            panel.report = Some(Report { request: Arc::clone(token), completed, snapshot });
        }
        Ok(_) => panel.expired = true,
        Err(why) => panel.error = Some(why),
    }
    drop(model);
    paint(ui);
    ui.paint_log_notes();
}

fn system(kind: System) -> &'static str {
    match kind {
        System::Android => "Android",
        System::Ios => "iOS",
    }
}

fn phone_name(phone: &Phone) -> String {
    let kind = system(phone.system);
    match &phone.model {
        Some(name) => format!("{kind} · {name}"),
        None => kind.to_owned(),
    }
}

fn usb_label(index: usize, labels: &Labels) -> String {
    fill(labels.phones_usb_entry, &[&(index + 1).to_string()])
}

fn binding(value: Binding, labels: &Labels) -> String {
    match value {
        Binding::Unbound => labels.phones_unbound.to_owned(),
        Binding::NotListed => labels.phones_not_listed.to_owned(),
        Binding::Listed(index) => usb_label(index, labels),
    }
}

fn both(active: &str, file: Option<&str>, same: bool, labels: &Labels) -> String {
    let saved = file.unwrap_or(labels.phones_absent);
    let mut text = format!("{}\n{}", fill(labels.phones_active, &[active]), fill(labels.phones_saved, &[saved]));
    if !same {
        text.push_str(" · ");
        text.push_str(labels.phones_differs);
    }
    text
}

fn application(
    model: &Model,
    target: &Target,
    comparison: Option<(&Pair, bool)>,
    globally_paused: bool,
    labels: &Labels,
    lang: Lang,
) -> PhoneInfo {
    let mut title = format!("{} · {}", target.alias, system(target.system));
    if let Some(group) = &target.group {
        title.push_str(" · ");
        title.push_str(&fill(labels.phones_group, &[group]));
    }
    let live = model.phone_instance(&target.alias, &target.instance_id)
        .filter(|_| model.phone_status_current() && model.online_epoch() == Some(target.epoch.as_str()));
    let takeover = takeover_text(labels, live.and_then(|item| item.takeover));
    let mut states = Vec::new();
    if let Some(item) = live {
        if globally_paused {
            states.push(labels.card_paused_all_short);
        }
        if item.pause.is_some() {
            states.push(takeover.as_deref().unwrap_or(labels.card_paused_short));
        } else if !globally_paused {
            states.push(labels.phones_scheduled);
        }
        if item.activity.is_some() {
            states.push(labels.resource_in_use);
        }
        if item.fence.is_some() {
            states.push(labels.backend_fenced);
        }
    } else {
        states.push(labels.phones_stale);
    }
    let mut details = states.join(" · ");
    // Workflow #526 standby read: read-only, how the Runtime holds its standby now, by the same
    // status; the member its device rests on is its group's line.
    if live.is_some() {
        let by_id = |id: &str| id.to_owned();
        let (shown, note) = super::standby::live_lines(model, &target.instance_id, &target.alias, labels, &by_id, false);
        for line in shown.iter().chain(Some(&note).filter(|text| !text.is_empty())) {
            details.push('\n');
            details.push_str(line);
        }
    }
    if let Some((pair, file_present)) = comparison {
        details.push('\n');
        let saved = binding(pair.file, labels);
        details.push_str(&both(
            &binding(pair.effective, labels),
            file_present.then_some(saved.as_str()),
            pair.same,
            labels,
        ));
    }
    PhoneInfo {
        title: title.into(),
        note: format!("{} · {}", target.backend.in_lang(lang), target.health.in_lang(lang)).into(),
        why: details.into(),
        warning: live.is_none() || comparison.is_some_and(|(pair, _)| !pair.same),
    }
}

fn usb_row(phone: &Phone, index: usize, comparison: Option<(&Usb, bool)>, labels: &Labels) -> PhoneInfo {
    let state = labels.phones_state.iter().find(|(key, _)| *key == phone.state.as_str())
        .map(|(_, text)| *text).unwrap_or(labels.phones_state[5].1);
    let mut title = phone_name(phone);
    let details = if let Some((row, file_present)) = comparison {
        title = format!("{} · {title}", usb_label(index, labels));
        let aliases = |names: &[String]| if names.is_empty() {
            labels.phones_none.to_owned()
        } else {
            names.join(labels.goals_list_separator)
        };
        let saved = aliases(&phone.bound_aliases);
        both(&aliases(&row.effective_aliases), file_present.then_some(saved.as_str()), row.same, labels)
    } else if phone.bound_aliases.is_empty() {
        labels.phones_file_unlisted.to_owned()
    } else {
        fill(labels.phones_file, &[&phone.bound_aliases.join(labels.goals_list_separator)])
    };
    PhoneInfo {
        title: title.into(),
        note: state.into(),
        why: details.into(),
        warning: comparison.is_some_and(|(row, _)| !row.same),
    }
}

pub fn paint(ui: &Ui) {
    let Some(window) = ui.workbench() else { return };
    let labels = ui.labels();
    let mut data = PhonesData { title: labels.phones_title.into(), ..PhonesData::default() };
    let mut apps = Vec::new();
    let mut devices = Vec::new();
    {
        let model = ui.model.borrow();
        if let Some(panel) = &model.phones {
            view(&model, panel, labels, &mut data, &mut apps, &mut devices);
        }
    }
    sync(window.get_phone_applications(), apps, |rows| window.set_phone_applications(rows));
    sync(window.get_phone_devices(), devices, |rows| window.set_phone_devices(rows));
    if window.get_phones() != data {
        window.set_phones(data);
    }
}

fn view(
    model: &Model,
    panel: &Panel,
    labels: &Labels,
    data: &mut PhonesData,
    apps: &mut Vec<PhoneInfo>,
    devices: &mut Vec<PhoneInfo>,
) {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
    data.open = true;
    data.back = labels.phones_back.into();
    data.refresh = labels.phones_status_refresh.into();
    data.scan = labels.phones_scan.into();
    data.read_only = labels.phones_read_only.into();
    data.busy = panel.pending.is_some();
    if let Some(why) = &panel.error {
        data.status = why.in_lang(lang).into();
        data.failed = true;
    } else if model.online_epoch().is_none() {
        data.status = labels.phones_offline.into();
        data.failed = true;
    } else if panel.expired || panel.invalidate_if_stale(model.phone_source().as_ref(), read_time()) {
        data.status = labels.phones_expired.into();
        data.failed = true;
    } else if let Some(request) = &panel.pending {
        data.status = match request.read {
            Read::Configured => labels.phones_reading.into(),
            Read::Usb => labels.phones_scanning.into(),
        };
    }
    if data.failed || data.busy {
        return;
    }
    let Some(report) = &panel.report else { return };
    let (targets, listing) = match &report.snapshot {
        Snapshot::Configured(targets) => (targets.as_slice(), None),
        Snapshot::Usb(list) => (list.targets(), Some(list)),
    };
    data.scan_enabled = true;
    let at = fill(labels.phones_read_at, &[&format_second(report.completed.unix_ms)]);
    data.apps_title = format!("{} · {at}", labels.phones_configured).into();
    data.usb_title = labels.phones_usb.into();
    let comparison = listing.and_then(Listing::comparison).filter(|(epoch, _)| {
        model.online_epoch() == Some(epoch.as_str())
    }).map(|(_, result)| {
        let mut message = if result.same { labels.phones_matching } else { labels.phones_different }.to_owned();
        if !result.file_present {
            message.push(' ');
            message.push_str(labels.phones_no_file);
        }
        data.comparison = message.into();
        data.different = !result.same;
        result
    });
    let global = model.pauses_seen().iter().any(|pause| pause.alias.is_none());
    let mut groups = BTreeSet::new();
    let mut members = Vec::new();
    for target in targets {
        if let Some(group) = &target.group {
            if groups.insert(group) {
                let mut line = fill(labels.phones_group_members, &[group, &target.members.join(labels.goals_list_separator)]);
                // Workflow #526 standby read: the member the Runtime tells the device to rest on.
                let rows: Vec<(&str, &str)> = targets
                    .iter()
                    .filter(|other| other.group.as_ref() == Some(group))
                    .map(|other| (other.instance_id.as_str(), other.alias.as_str()))
                    .collect();
                let rest = super::standby::device_rest(model, &rows, labels);
                if !rest.is_empty() {
                    line.push('\n');
                    line.push_str(&rest);
                }
                members.push(line);
            }
        }
        let pair = comparison.and_then(|checked| {
            checked.instances.get(&target.alias).map(|pair| (pair, checked.file_present))
        });
        apps.push(application(model, target, pair, global, labels, lang));
    }
    if targets.is_empty() {
        members.push(labels.phones_empty.to_owned());
    }
    data.groups = members.join("\n").into();
    if let Some(list) = listing {
        data.notes = list.warnings().iter().map(|why| why.in_lang(lang)).collect::<Vec<_>>().join("\n").into();
    }
    match listing.map(Listing::rows) {
        Some(rows) if rows.is_empty() => data.usb_hint = labels.phones_no_usb.into(),
        Some(rows) => {
            data.usb_title = format!("{} · {at}", labels.phones_usb).into();
            devices.extend(rows.iter().enumerate().map(|(index, phone)| {
                let row = comparison.and_then(|checked| {
                    checked.usb.get(index).map(|row| (row, checked.file_present))
                });
                usb_row(phone, index, row, labels)
            }));
        }
        None if !data.busy && !data.failed => data.usb_hint = labels.phones_scan_hint.into(),
        None => {}
    }
}
