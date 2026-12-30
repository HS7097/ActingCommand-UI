// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #518. Phone Devices only displays what the Runtime reported. A separate,
//! explicit USB read names associations from the binding file, never live ownership.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use acui_rows::format_second;
use acui_source::phone_devices::{self, Lang, Listing, Phone, Said, System, Target};
use acui_source::workbench::TAKEOVER_RUNNING_OUT_PAUSE_REASON;

use super::model::{Model, Page};
use super::paint::{now_ms, sync};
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
    Usb(Listing),
}

#[derive(Default)]
pub(super) struct Panel {
    // A new identity per request: opening the page again cannot accept an older answer.
    pending: Option<(Read, Arc<()>)>,
    targets: Option<Vec<Target>>,
    read_at: u64,
    usb: Option<Vec<Phone>>,
    warnings: Vec<Said>,
    error: Option<Said>,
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

fn refresh(ui: &Ui, read: Read) {
    let mut model = ui.model.borrow_mut();
    let online = model.online_epoch().is_some();
    let Some(panel) = &mut model.phones else { return };
    if panel.pending.is_some() || (read == Read::Usb && (!online || panel.targets.is_none())) {
        return;
    }
    let token = Arc::new(());
    panel.pending = Some((read, Arc::clone(&token)));
    panel.usb = None;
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
            phone_devices::list(&root, &state).map(Snapshot::Usb)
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

fn settle(ui: &Ui, token: &Arc<()>, result: Result<Snapshot, Said>) {
    if result.is_err() {
        report::log(THREAD, "phone read failed");
    }
    let mut model = ui.model.borrow_mut();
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
        Ok(Snapshot::Usb(list)) => {
            panel.targets = Some(list.targets().to_vec());
            panel.usb = Some(list.rows().to_vec());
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

fn application(
    model: &Model,
    target: &Target,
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
        .filter(|_| model.online_epoch() == Some(target.epoch.as_str()));
    let mut states = Vec::new();
    if let Some(item) = live {
        if globally_paused {
            states.push(labels.card_paused_all_short);
        }
        if let Some(pause) = &item.pause {
            states.push(if pause.reason == TAKEOVER_RUNNING_OUT_PAUSE_REASON {
                labels.card_paused_running_out_short
            } else {
                labels.card_paused_short
            });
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
    PhoneInfo {
        title: title.into(),
        note: format!("{} · {}", target.backend.in_lang(lang), target.health.in_lang(lang)).into(),
        why: states.join(" · ").into(),
        warning: live.is_none(),
    }
}

fn usb_row(phone: &Phone, labels: &Labels) -> PhoneInfo {
    let state = labels.phones_state.iter().find(|(key, _)| *key == phone.state.as_str())
        .map(|(_, text)| *text).unwrap_or(labels.phones_state[5].1);
    let file = if phone.bound_aliases.is_empty() {
        labels.phones_file_unlisted.to_owned()
    } else {
        fill(labels.phones_file, &[&phone.bound_aliases.join(labels.goals_list_separator)])
    };
    PhoneInfo {
        title: phone_name(phone).into(),
        note: state.into(),
        why: file.into(),
        warning: false,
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
    data.scan_enabled = !data.busy && panel.targets.is_some() && model.online_epoch().is_some();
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
    }
    let Some(targets) = &panel.targets else { return };
    let at = fill(labels.phones_read_at, &[&format_second(panel.read_at)]);
    data.apps_title = format!("{} · {at}", labels.phones_configured).into();
    data.usb_title = labels.phones_usb.into();
    let global = model.pauses_seen().iter().any(|pause| pause.alias.is_none());
    let mut groups = BTreeSet::new();
    let mut members = Vec::new();
    for target in targets {
        if let Some(group) = &target.group {
            if groups.insert(group) {
                members.push(fill(labels.phones_group_members, &[group, &target.members.join(labels.goals_list_separator)]));
            }
        }
        apps.push(application(model, target, global, labels, lang));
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
            devices.extend(rows.iter().map(|phone| usb_row(phone, labels)));
        }
        None if !data.busy && !data.failed => data.usb_hint = labels.phones_scan_hint.into(),
        None => {}
    }
}
