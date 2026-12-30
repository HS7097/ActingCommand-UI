// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #518. Opening Phone Devices reads configured applications only. A USB read is
//! explicit, and the one snapshot that names a phone is consumed by a single installation
//! operation. Only the source layer sees the device keys, salt and command output.

use std::panic::{catch_unwind, AssertUnwindSafe};

use acui_rows::format_second;
use acui_source::phone_devices::{self, Lang, Listing, Phone, Said, System, Target};
use acui_source::workbench::TAKEOVER_RUNNING_OUT_PAUSE_REASON;

use super::model::{Model, Page};
use super::paint::{now_ms, sync};
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, Labels, Language, EN, ZH};
use crate::ui::{current, Ui};
use crate::{AddChoice, PhonesData, WorkbenchWindow};

const THREAD: &str = "acui-phones";

enum Snapshot {
    Configured(Vec<Target>),
    Usb(Listing),
}

enum Job {
    Configured,
    Usb,
    Change(Vec<String>),
}

enum Answer {
    Read(Snapshot),
    Changed(Said),
}

#[derive(Clone, Copy)]
enum Plan {
    Bind(usize),
    Unbind,
}

impl Plan {
    fn index(self) -> Option<usize> {
        match self {
            Self::Bind(row) => Some(row),
            Self::Unbind => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Panel {
    job: Option<Job>,
    read: Option<Snapshot>,
    read_at: u64,
    // A choice is kept across a USB read only when it is still the same application.
    picked: Option<(String, String, String)>,
    plan: Option<Plan>,
    answer: Option<Result<Said, Said>>,
}

impl Panel {
    fn targets(&self) -> &[Target] {
        match &self.read {
            Some(Snapshot::Configured(targets)) => targets,
            Some(Snapshot::Usb(list)) => list.targets(),
            None => &[],
        }
    }

    fn picked(&self) -> Option<&Target> {
        let (epoch, alias, id) = self.picked.as_ref()?;
        self.targets().iter().find(|item| {
            item.epoch == *epoch && item.alias == *alias && item.instance_id == *id
        })
    }
}

pub fn install(window: &WorkbenchWindow) {
    window.on_phones_open(|| {
        if let Some(ui) = current() {
            let mut model = ui.model.borrow_mut();
            if model.page() == Page::Settings && model.phones.is_none() {
                model.phones = Some(Panel::default());
                drop(model);
                refresh(&ui, false);
            }
        }
    });
    window.on_phones_refresh(|| {
        if let Some(ui) = current() {
            refresh(&ui, false);
        }
    });
    window.on_phones_scan(|| {
        if let Some(ui) = current() {
            refresh(&ui, true);
        }
    });
    window.on_phones_application_picked(|alias| {
        if let Some(ui) = current() {
            let mut model = ui.model.borrow_mut();
            let Some(panel) = &mut model.phones else { return };
            if panel.job.is_none() && panel.plan.is_none() {
                panel.picked = panel.targets().iter().find(|item| item.alias == alias.as_str())
                    .map(|target| (target.epoch.clone(), target.alias.clone(), target.instance_id.clone()));
                drop(model);
                paint(&ui);
            }
        }
    });
    window.on_phones_device_picked(|index| {
        if let Ok(index) = usize::try_from(index) {
            review(Some(Plan::Bind(index)));
        }
    });
    window.on_phones_unbind(|| review(Some(Plan::Unbind)));
    window.on_phones_cancel(|| review(None));
    window.on_phones_confirm(confirm);
}

pub fn busy(ui: &Ui) -> bool {
    ui.model.borrow().phones.as_ref().is_some_and(|panel| panel.job.is_some())
}

pub fn back(ui: &Ui) {
    if !busy(ui) {
        ui.model.borrow_mut().phones = None;
        paint(ui);
    }
}

fn refresh(ui: &Ui, usb: bool) {
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &mut model.phones else { return };
    if panel.job.is_some() || panel.plan.is_some() || (usb && panel.targets().is_empty()) {
        return;
    }
    panel.read = None;
    panel.answer = None;
    panel.job = Some(if usb { Job::Usb } else { Job::Configured });
    drop(model);
    let Ok(launcher) = &ui.launcher else {
        settle(ui, Err(Said::new(ZH.runners_no_settings, EN.runners_no_settings)));
        return;
    };
    let state = launcher.state_root.clone();
    if usb {
        let (Some(root), Ok(paths)) = (launcher.checked_root.clone(), launcher.tool_paths()) else {
            settle(ui, Err(Said::new(ZH.phones_no_lab, EN.phones_no_lab)));
            return;
        };
        run(ui, move || {
            // A settings path may identify the right Lab but a different state root.
            if !crate::install::same_place(&root, &paths.root) {
                return Err(Said::new(ZH.phones_wrong_root, EN.phones_wrong_root));
            }
            crate::install::check_start_root(&root, &state)
                .map_err(|_| Said::new(ZH.phones_wrong_root, EN.phones_wrong_root))?;
            phone_devices::list(&root, &state).map(|list| Answer::Read(Snapshot::Usb(list)))
        });
    } else {
        run(ui, move || phone_devices::configured(&state).map(|apps| Answer::Read(Snapshot::Configured(apps))));
    }
}

/// A hold may confirm only a review still on screen; a selection never submits a write.
fn review(plan: Option<Plan>) {
    let Some(ui) = current() else { return };
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &mut model.phones else { return };
    if panel.job.is_some() || (panel.plan.is_some() && plan.is_some()) {
        return;
    }
    if let Some(change) = plan {
        let (Some(Snapshot::Usb(list)), Some(target)) = (&panel.read, panel.picked()) else { return };
        if let Some(index) = change.index() {
            if list.rows().get(index).is_none() {
                return;
            }
        }
        if let Err(why) = list.check(&target.alias, change.index()) {
            panel.answer = Some(Err(why));
            drop(model);
            paint(&ui);
            return;
        }
    }
    panel.plan = plan;
    panel.answer = None;
    drop(model);
    paint(&ui);
}

/// A new epoch, removal or another operation on a group member can make a displayed review
/// obsolete. The source checks the actual identities and binding again before writing.
fn check(model: &Model, list: &Listing, target: &Target, plan: Plan) -> Result<(), Said> {
    for alias in &target.members {
        let present = list.targets().iter().any(|item| {
            item.alias == *alias && model.online_epoch() == Some(item.epoch.as_str())
                && model.phone_instance(alias, &item.instance_id).is_some()
        });
        if !present {
            return Err(Said::new(ZH.phones_stale, EN.phones_stale));
        }
        if model.device_busy(alias).is_some() {
            return Err(Said::new(ZH.phones_busy, EN.phones_busy));
        }
    }
    list.check(&target.alias, plan.index())
}

fn confirm() {
    let Some(ui) = current() else { return };
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &model.phones else { return };
    let (None, Some(plan), Some(Snapshot::Usb(list)), Some(target)) =
        (&panel.job, panel.plan, &panel.read, panel.picked()) else { return };
    if let Err(why) = check(&model, list, target, plan) {
        if let Some(panel) = &mut model.phones {
            panel.answer = Some(Err(why));
        }
        drop(model);
        paint(&ui);
        return;
    }
    let alias = target.alias.clone();
    let members = target.members.clone();
    let Some(panel) = &mut model.phones else { return };
    let Some(Snapshot::Usb(list)) = panel.read.take() else { return };
    panel.job = Some(Job::Change(members));
    panel.picked = None;
    panel.plan = None;
    panel.answer = None;
    drop(model);
    run(&ui, move || list.apply(&alias, plan.index()).map(Answer::Changed));
}

/// A single worker at a time. Navigation and closing stay off until the answer lands.
/// No command lines, device lists, private keys or panic payloads go to the technical log.
fn run(ui: &Ui, action: impl FnOnce() -> Result<Answer, Said> + Send + 'static) {
    let spawned = spawn_worker(THREAD, move || {
        let result = catch_unwind(AssertUnwindSafe(action))
            .unwrap_or_else(|_| Err(Said::new(ZH.phones_unconfirmed, EN.phones_unconfirmed)));
        report::post(THREAD, move || {
            if let Some(ui) = current() {
                settle(&ui, result);
            }
        });
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        settle(ui, Err(Said::new(fill(ZH.thread_failed, &[&why]), fill(EN.thread_failed, &[&why]))));
    } else {
        paint(ui);
    }
}

fn settle(ui: &Ui, result: Result<Answer, Said>) {
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &mut model.phones else { return };
    let change = matches!(panel.job.take(), Some(Job::Change(_)));
    match result {
        Ok(Answer::Read(read)) => {
            panel.read = Some(read);
            panel.read_at = now_ms();
            if panel.picked().is_none() {
                panel.picked = None;
            }
        }
        Ok(Answer::Changed(note)) => panel.answer = Some(Ok(note)),
        Err(why) => {
            report::log(THREAD, if change { "phone binding not confirmed" } else { "phone read failed" });
            panel.answer = Some(Err(why));
        }
    }
    drop(model);
    if change {
        // Even a refusal can leave a changed file. Refresh ordinary workbench facts, not USB.
        super::wrote(ui);
    }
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
    picked: bool,
    globally_paused: bool,
    labels: &Labels,
    lang: Lang,
) -> AddChoice {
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
    AddChoice {
        key: target.alias.as_str().into(),
        title: title.into(),
        note: format!("{} · {}", target.backend.in_lang(lang), target.health.in_lang(lang)).into(),
        why: states.join(" · ").into(),
        warning: live.is_none(),
        enabled: live.is_some(),
        selected: picked,
    }
}

fn usb_row(
    model: &Model,
    list: &Listing,
    index: usize,
    phone: &Phone,
    target: Option<&Target>,
    labels: &Labels,
    lang: Lang,
) -> AddChoice {
    let state = labels.phones_state.iter().find(|(key, _)| *key == phone.state.as_str())
        .map(|(_, text)| *text).unwrap_or(labels.phones_stale);
    let bound = if phone.bound_aliases.is_empty() {
        labels.phones_no_binding.to_owned()
    } else {
        fill(labels.phones_bound, &[&phone.bound_aliases.join(labels.goals_list_separator)])
    };
    let off = target.and_then(|target| check(model, list, target, Plan::Bind(index)).err());
    AddChoice {
        title: phone_name(phone).into(),
        note: format!("{state} · {bound}").into(),
        why: off.as_ref().map_or("", |reason| reason.in_lang(lang)).into(),
        enabled: target.is_some() && off.is_none(),
        ..AddChoice::default()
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
    apps: &mut Vec<AddChoice>,
    devices: &mut Vec<AddChoice>,
) {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
    data.open = true;
    data.back = labels.phones_back.into();
    data.refresh = labels.phones_status_refresh.into();
    data.scan = labels.phones_scan.into();
    if let Some(job) = &panel.job {
        data.busy = true;
        data.status = match job {
            Job::Configured => labels.phones_reading.into(),
            Job::Usb => labels.phones_scanning.into(),
            Job::Change(members) => fill(labels.phones_applying, &[&members.join(labels.goals_list_separator)]).into(),
        };
        return;
    }
    if let Some(result) = &panel.answer {
        data.status = match result {
            Ok(said) | Err(said) => said.in_lang(lang).into(),
        };
        data.failed = result.is_err();
    }
    let Some(read) = &panel.read else {
        data.status = format!("{}\n{}", data.status, labels.phones_next).into();
        return;
    };
    let picked = panel.picked();
    if let Snapshot::Usb(list) = read {
        data.notes = list.warnings().iter().map(|why| why.in_lang(lang)).collect::<Vec<_>>().join("\n").into();
        if let (Some(target), Some(plan)) = (picked, panel.plan) {
            let affected = target.members.join(labels.goals_list_separator);
            let change = match plan {
                Plan::Bind(index) => {
                    data.confirm = labels.phones_confirm_bind.into();
                    data.effect = labels.phones_effect.into();
                    fill(labels.phones_check_bind, &[&phone_name(&list.rows()[index]), &affected])
                }
                Plan::Unbind => {
                    data.confirm = labels.phones_confirm_unbind.into();
                    data.effect = labels.phones_unbind_effect.into();
                    fill(labels.phones_check_unbind, &[&affected])
                }
            };
            data.plan = match list.rows().iter().find(|row| row.bound_aliases.contains(&target.alias)) {
                Some(before) => {
                    let current = fill(labels.phones_current, &[&phone_name(before)]);
                    format!("{current}\n{change}").into()
                }
                None => change.into(),
            };
            data.cancel = labels.phones_cancel.into();
            if let Err(why) = check(model, list, target, plan) {
                data.confirm_off = why.in_lang(lang).into();
            }
            return;
        }
    }
    if panel.targets().is_empty() {
        data.status = labels.phones_empty.into();
        return;
    }
    let global = model.pauses_seen().iter().any(|pause| pause.alias.is_none());
    let at = fill(labels.phones_read_at, &[&format_second(panel.read_at)]);
    data.apps_title = format!("{} · {at}", labels.phones_configured).into();
    for item in panel.targets() {
        let selected = picked.is_some_and(|target| target.alias == item.alias);
        apps.push(application(model, item, selected, global, labels, lang));
    }
    data.scan_enabled = model.online_epoch().is_some();
    data.usb_title = labels.phones_usb.into();
    let Snapshot::Usb(list) = read else {
        data.status = labels.phones_scan_hint.into();
        return;
    };
    // A stale selection's reason takes precedence over the usual prompt.
    if !data.failed {
        if list.rows().is_empty() {
            data.status = labels.phones_no_usb.into();
        } else if picked.is_none() {
            data.status = labels.phones_pick.into();
        } else {
            data.usb_title = labels.phones_bind.into();
        }
    }
    for (index, phone) in list.rows().iter().enumerate() {
        devices.push(usb_row(model, list, index, phone, picked, labels, lang));
    }
    if let Some(target) = picked {
        data.unbind = labels.phones_unbind.into();
        if let Err(why) = check(model, list, target, Plan::Unbind) {
            data.unbind_off = why.in_lang(lang).into();
        }
    }
}
