// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #518. Only an explicit USB read may also compare the running
//! registrations with the file. The list itself never proves ownership.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use acui_rows::format_second;
use acui_source::phone_devices::{
    self, Binding, Comparison, Lang, Listing, Pair, Phone, Said, ScanSource, System, Target, Usb,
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

enum Snapshot {
    Configured(Vec<Target>),
    Usb(ScanSource, Listing),
}

#[derive(Default)]
pub(super) struct Panel {
    // A new identity per request: opening the page again cannot accept an older answer.
    pending: Option<(Read, Arc<AtomicBool>)>,
    targets: Option<Vec<Target>>,
    read_at: u64,
    usb: Option<Vec<Phone>>,
    comparison: Option<(String, Comparison)>,
    expired: bool,
    warnings: Vec<Said>,
    error: Option<Said>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some((Read::Usb, active)) = &self.pending {
            active.store(false, Ordering::Release);
        }
    }
}

impl Panel {
    /// Losing the status or changing the roster consumes this read, including
    /// one still in flight. A reconnect to the same owner cannot revive it.
    pub(super) fn expire_comparison(&mut self) -> bool {
        if self.expired || (self.usb.is_none() && !matches!(self.pending, Some((Read::Usb, _)))) {
            return false;
        }
        if let Some((Read::Usb, active)) = &self.pending {
            active.store(false, Ordering::Release);
        }
        self.comparison = None;
        self.usb = None;
        self.expired = true;
        true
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

/// Only consume local evidence. A stale read never schedules another discovery.
pub(super) fn check_freshness(ui: &Ui) {
    let mut model = ui.model.borrow_mut();
    if model.phones.is_none() || model.phone_status_current() {
        return;
    }
    let expired = model.phones.as_mut().is_some_and(Panel::expire_comparison);
    drop(model);
    // Before the first scan there is no result to discard, but the old
    // enabled button and application status must still be withdrawn.
    if expired || ui.workbench().is_some_and(|window| window.get_phones().scan_enabled) {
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
    if read == Read::Usb && (source.is_none() || panel.targets.is_none()) {
        panel.expire_comparison();
        drop(model);
        paint(ui);
        return;
    }
    let token = Arc::new(AtomicBool::new(true));
    panel.pending = Some((read, Arc::clone(&token)));
    panel.usb = None;
    panel.comparison = None;
    panel.expired = false;
    panel.warnings.clear();
    panel.error = None;
    if read == Read::Configured {
        panel.targets = None;
    }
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
            if read == Read::Configured {
                return phone_devices::configured(&state).map(Snapshot::Configured);
            }
            let (Some(root), Ok(paths)) = place else {
                return Err(Said::new(ZH.phones_no_lab, EN.phones_no_lab));
            };
            if !crate::install::same_place(&root, &paths.root) {
                return Err(Said::new(ZH.phones_wrong_root, EN.phones_wrong_root));
            }
            crate::install::check_start_root(&root, &state)
                .map_err(|_| Said::new(ZH.phones_wrong_root, EN.phones_wrong_root))?;
            let source = source.ok_or_else(|| Said::new(ZH.phones_stale, EN.phones_stale))?;
            phone_devices::list(&root, &state, &source, || request.load(Ordering::Acquire))
                .map(|list| Snapshot::Usb(source, list))
        }))
        .unwrap_or_else(|_| Err(Said::new(ZH.phones_interrupted, EN.phones_interrupted)));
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

fn settle(ui: &Ui, token: &Arc<AtomicBool>, result: Result<Snapshot, Said>) {
    if result.is_err() {
        report::log(THREAD, "phone read failed");
    }
    let mut model = ui.model.borrow_mut();
    let wrong_owner = matches!(&result, Ok(Snapshot::Usb(source, _))
        if model.phone_source().as_ref() != Some(source));
    let Some(panel) = &mut model.phones else { return };
    if !panel.pending.as_ref().is_some_and(|(_, active)| Arc::ptr_eq(active, token)) {
        return;
    }
    panel.pending = None;
    match result {
        Ok(Snapshot::Configured(targets)) => {
            panel.targets = Some(targets);
            panel.read_at = now_ms();
        }
        Ok(Snapshot::Usb(_, _)) if wrong_owner || panel.expired => {
            panel.expired = true;
        }
        Ok(Snapshot::Usb(_, list)) => {
            panel.targets = Some(list.targets().to_vec());
            panel.usb = Some(list.rows().to_vec());
            panel.comparison = list.comparison().cloned();
            panel.warnings = list.warnings().to_vec();
            panel.read_at = now_ms();
        }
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
    data.scan_enabled = !data.busy && panel.targets.is_some() && model.phone_status_current();
    if let Some((job, _)) = &panel.pending {
        data.status = match job {
            Read::Configured => labels.phones_reading.into(),
            Read::Usb => labels.phones_scanning.into(),
        };
    } else if let Some(why) = &panel.error {
        data.status = why.in_lang(lang).into();
        data.failed = true;
    } else if model.online_epoch().is_none() {
        data.status = labels.phones_offline.into();
        data.failed = true;
    } else if !model.phone_status_current() {
        data.status = labels.phones_stale.into();
        data.failed = true;
    }
    let Some(targets) = &panel.targets else { return };
    let at = fill(labels.phones_read_at, &[&format_second(panel.read_at)]);
    data.apps_title = format!("{} · {at}", labels.phones_configured).into();
    data.usb_title = labels.phones_usb.into();
    if panel.expired {
        data.comparison = labels.phones_expired.into();
        data.different = true;
    }
    let comparison = panel.comparison.as_ref().filter(|(epoch, _)| {
        !panel.expired && model.phone_status_current() && model.online_epoch() == Some(epoch.as_str())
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
                members.push(fill(labels.phones_group_members, &[group, &target.members.join(labels.goals_list_separator)]));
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
    data.notes = panel.warnings.iter().map(|why| why.in_lang(lang)).collect::<Vec<_>>().join("\n").into();
    match &panel.usb {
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
