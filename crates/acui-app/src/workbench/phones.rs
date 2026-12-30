// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #518. Opening Phone Devices reads configured applications and checks the Lab's
//! help. USB discovery and the wider scan for device changes have separate explicit buttons.
//! A write consumes its snapshot. Only the source sees device keys, salt and command output.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use acui_rows::format_second;
use acui_source::phone_devices::{self, Lang, Listing, MoveChoice, Moves, Phone, Said, System, Target};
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
    Moves(Moves),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Read {
    Configured,
    Usb,
    Moves,
}

enum Job {
    Reading(Read),
    Change(Vec<String>),
    Moving(String),
}

enum Answer {
    Configured(Vec<Target>, Result<bool, Said>),
    Read(Snapshot),
    Changed(Said),
}

#[derive(Clone, Copy)]
enum Review {
    Binding(Plan),
    Move(usize),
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
    plan: Option<Review>,
    // Only an explicit positive help answer enables the separate, wider scan.
    can_move: Option<Result<bool, Said>>,
    answer: Option<Result<Said, Said>>,
}

impl Panel {
    fn targets(&self) -> &[Target] {
        match &self.read {
            Some(Snapshot::Configured(targets)) => targets,
            Some(Snapshot::Usb(list)) => list.targets(),
            Some(Snapshot::Moves(_)) | None => &[],
        }
    }

    fn picked(&self) -> Option<&Target> {
        let (epoch, alias, id) = self.picked.as_ref()?;
        self.targets().iter().find(|item| {
            item.members.len() == 1 && item.epoch == *epoch && item.alias == *alias && item.instance_id == *id
        })
    }

    fn picked_move(&self, item: &MoveChoice) -> bool {
        self.picked.as_ref().is_some_and(|(epoch, alias, id)| {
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
    window.on_phones_find_devices(|| {
        if let Some(ui) = current() {
            refresh(&ui, Read::Moves);
        }
    });
    window.on_phones_application_picked(|alias| {
        if let Some(ui) = current() {
            let mut model = ui.model.borrow_mut();
            let Some(panel) = &mut model.phones else { return };
            if panel.job.is_none() && panel.plan.is_none() {
                panel.picked = match &panel.read {
                    Some(Snapshot::Moves(moves)) => moves.choices().iter().find(|item| item.alias == alias.as_str())
                        .map(|item| (item.epoch.clone(), item.alias.clone(), item.instance_id.clone())),
                    _ => panel.targets().iter().find(|item| item.members.len() == 1 && item.alias == alias.as_str())
                        .map(|item| (item.epoch.clone(), item.alias.clone(), item.instance_id.clone())),
                };
                drop(model);
                paint(&ui);
            }
        }
    });
    window.on_phones_device_picked(|key| {
        // Each displayed destination keeps its index in the original snapshot, not the
        // position it happens to have in a filtered list.
        if let Some(index) = key.strip_prefix("move:").and_then(|n| n.parse().ok()) {
            review(Some(Review::Move(index)));
        } else if let Some(index) = key.strip_prefix("bind:").and_then(|n| n.parse().ok()) {
            review(Some(Review::Binding(Plan::Bind(index))));
        }
    });
    window.on_phones_unbind(|| review(Some(Review::Binding(Plan::Unbind))));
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

fn refresh(ui: &Ui, read: Read) {
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &mut model.phones else { return };
    if panel.job.is_some() || panel.plan.is_some()
        || (read == Read::Usb && panel.targets().is_empty())
        || (read == Read::Moves && !matches!(panel.can_move, Some(Ok(true))))
    {
        return;
    }
    if read == Read::Configured {
        panel.can_move = None;
    }
    if read == Read::Moves || matches!(panel.read, Some(Snapshot::Moves(_))) {
        panel.picked = None;
    }
    panel.read = None;
    panel.answer = None;
    panel.job = Some(Job::Reading(read));
    drop(model);
    let Ok(launcher) = &ui.launcher else {
        settle(ui, Err(Said::new(ZH.runners_no_settings, EN.runners_no_settings)));
        return;
    };
    let state = launcher.state_root.clone();
    let place = (launcher.checked_root.clone(), launcher.tool_paths());
    run(ui, move || {
        let verified = || {
            let (Some(root), Ok(paths)) = place else {
                return Err(Said::new(ZH.phones_no_lab, EN.phones_no_lab));
            };
            // A settings path may identify the right Lab but a different state root.
            if !crate::install::same_place(&root, &paths.root) {
                return Err(Said::new(ZH.phones_wrong_root, EN.phones_wrong_root));
            }
            crate::install::check_start_root(&root, &state)
                .map_err(|_| Said::new(ZH.phones_wrong_root, EN.phones_wrong_root))?;
            Ok(root)
        };
        match read {
            Read::Configured => {
                let targets = phone_devices::configured(&state)?;
                let support = verified().and_then(|root| phone_devices::can_move(&root, &state));
                Ok(Answer::Configured(targets, support))
            }
            Read::Usb => {
                let root = verified()?;
                phone_devices::list(&root, &state).map(|list| Answer::Read(Snapshot::Usb(list)))
            }
            Read::Moves => {
                let root = verified()?;
                phone_devices::moves(&root, &state).map(|moves| Answer::Read(Snapshot::Moves(moves)))
            }
        }
    });
}

/// A hold may confirm only a review still on screen; a selection never submits a write.
fn review(plan: Option<Review>) {
    let Some(ui) = current() else { return };
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &mut model.phones else { return };
    if panel.job.is_some() || (panel.plan.is_some() && plan.is_some()) {
        return;
    }
    if let Some(Review::Binding(change)) = plan {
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
    if let Some(Review::Move(index)) = plan {
        let Some(Snapshot::Moves(moves)) = &panel.read else { return };
        if !moves.choices().get(index).is_some_and(|item| panel.picked_move(item)) {
            return;
        }
        if let Err(why) = moves.check(index) {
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
    if target.members.len() > 1 {
        return Err(Said::new(ZH.phones_group_locked, EN.phones_group_locked));
    }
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

/// The device change is for the exact alias and id shown, never a blind restore by number.
/// The source revalidates the discovery and the installed Lab's no-restart option before use.
fn check_move(model: &Model, moves: &Moves, index: usize) -> Result<(), Said> {
    let stale = || Said::new(ZH.phones_stale, EN.phones_stale);
    let item = moves.choices().get(index).ok_or_else(stale)?;
    if item.members.len() > 1 {
        return Err(Said::new(ZH.phones_group_locked, EN.phones_group_locked));
    }
    if model.online_epoch() != Some(item.epoch.as_str())
        || model.phone_instance(&item.alias, &item.instance_id).is_none()
        || !item.members.contains(&item.alias)
    {
        return Err(stale());
    }
    if item.members.iter().any(|alias| model.device_busy(alias).is_some()) {
        return Err(Said::new(ZH.phones_busy, EN.phones_busy));
    }
    moves.check(index)
}

fn confirm() {
    let Some(ui) = current() else { return };
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &model.phones else { return };
    if let (None, Some(Review::Move(index)), Some(Snapshot::Moves(moves))) =
        (&panel.job, panel.plan, &panel.read)
    {
        let Some(item) = moves.choices().get(index).filter(|item| panel.picked_move(item)) else { return };
        if let Err(why) = check_move(&model, moves, index) {
            if let Some(panel) = &mut model.phones {
                panel.answer = Some(Err(why));
            }
            drop(model);
            paint(&ui);
            return;
        }
        let alias = item.alias.clone();
        let Some(panel) = &mut model.phones else { return };
        let Some(Snapshot::Moves(moves)) = panel.read.take() else { return };
        panel.job = Some(Job::Moving(alias));
        panel.picked = None;
        panel.plan = None;
        panel.answer = None;
        drop(model);
        run(&ui, move || moves.apply(index).map(Answer::Changed));
        return;
    }
    let (None, Some(Review::Binding(plan)), Some(Snapshot::Usb(list)), Some(target)) =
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
    let change = matches!(panel.job.take(), Some(Job::Change(_) | Job::Moving(_)));
    match result {
        Ok(Answer::Configured(targets, support)) => {
            panel.read = Some(Snapshot::Configured(targets));
            panel.can_move = Some(support);
        }
        Ok(Answer::Read(read)) => panel.read = Some(read),
        Ok(Answer::Changed(note)) => panel.answer = Some(Ok(note)),
        Err(why) => {
            report::log(THREAD, if change { "device change not confirmed" } else { "phone read failed" });
            panel.answer = Some(Err(why));
        }
    }
    if panel.read.is_some() {
        panel.read_at = now_ms();
        if panel.picked().is_none() {
            panel.picked = None;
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
        enabled: live.is_some() && target.members.len() == 1,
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
        key: format!("bind:{index}").into(),
        title: phone_name(phone).into(),
        note: format!("{state} · {bound}").into(),
        why: off.as_ref().map_or("", |reason| reason.in_lang(lang)).into(),
        enabled: target.is_some() && off.is_none(),
        ..AddChoice::default()
    }
}

/// Device moves are a separate operation, not USB binds. The left side lists applications
/// once, and the right side only the candidates the scan established for that application.
fn move_view(
    model: &Model,
    panel: &Panel,
    moves: &Moves,
    labels: &Labels,
    lang: Lang,
    data: &mut PhonesData,
    apps: &mut Vec<AddChoice>,
    devices: &mut Vec<AddChoice>,
) {
    data.title = labels.phones_move_title.into();
    data.refresh = labels.phones_title.into();
    data.scan = "".into();
    data.notes = moves.warnings().iter().map(|why| why.in_lang(lang)).collect::<Vec<_>>().join("\n").into();
    if let Some(Review::Move(index)) = panel.plan {
        let Some(item) = moves.choices().get(index).filter(|item| panel.picked_move(item)) else {
            data.failed = true;
            data.status = labels.phones_stale.into();
            return;
        };
        data.plan = fill(labels.phones_move_review, &[
            &item.alias, item.source.in_lang(lang), item.title.in_lang(lang),
            &item.members.join(labels.goals_list_separator),
        ]).into();
        data.effect = format!("{}\n{}", item.note.in_lang(lang), labels.phones_move_effect).into();
        data.cancel = labels.phones_cancel.into();
        data.confirm = labels.phones_confirm_move.into();
        if let Err(why) = check_move(model, moves, index) {
            data.confirm_off = why.in_lang(lang).into();
        }
        return;
    }
    if moves.choices().is_empty() {
        data.status = labels.phones_move_empty.into();
        return;
    }
    if !data.failed {
        data.status = labels.phones_move_pick.into();
    }
    let at = fill(labels.phones_read_at, &[&format_second(panel.read_at)]);
    data.apps_title = format!("{} · {at}", labels.phones_move_from).into();
    data.usb_title = labels.phones_move_to.into();
    let mut shown = BTreeSet::new();
    for (index, item) in moves.choices().iter().enumerate() {
        let selected = panel.picked_move(item);
        if shown.insert(&item.alias) {
            let current = model.online_epoch() == Some(item.epoch.as_str())
                && model.phone_instance(&item.alias, &item.instance_id).is_some();
            apps.push(AddChoice {
                key: item.alias.as_str().into(),
                title: item.alias.as_str().into(),
                note: item.source.in_lang(lang).into(),
                why: if current { "" } else { labels.phones_stale }.into(),
                enabled: current,
                selected,
                warning: !current,
            });
        }
        if selected {
            let off = check_move(model, moves, index).err();
            devices.push(AddChoice {
                key: format!("move:{index}").into(),
                title: item.title.in_lang(lang).into(),
                note: item.note.in_lang(lang).into(),
                why: off.as_ref().map_or("", |why| why.in_lang(lang)).into(),
                warning: off.is_some(),
                enabled: off.is_none(),
                ..AddChoice::default()
            });
        }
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
            Job::Reading(Read::Configured) => labels.phones_reading.into(),
            Job::Reading(Read::Usb) => labels.phones_scanning.into(),
            Job::Reading(Read::Moves) => labels.phones_finding.into(),
            Job::Change(members) => fill(labels.phones_applying, &[&members.join(labels.goals_list_separator)]).into(),
            Job::Moving(alias) => fill(labels.phones_moving, &[alias]).into(),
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
    if let Snapshot::Moves(moves) = read {
        move_view(model, panel, moves, labels, lang, data, apps, devices);
        return;
    }
    let mut notes = Vec::new();
    match &panel.can_move {
        Some(Ok(true)) => {
            data.find_devices = labels.phones_find_devices.into();
            data.find_hint = labels.phones_find_hint.into();
            data.find_enabled = model.online_epoch().is_some();
        }
        Some(Err(why)) => notes.push(why.in_lang(lang).to_owned()),
        _ => {}
    }
    if let Snapshot::Usb(list) = read {
        notes.extend(list.warnings().iter().map(|why| why.in_lang(lang).to_owned()));
    }
    // A shared binding can affect every member, even an application not currently
    // running. Show the whole group once, before a USB read as well as after it.
    let mut shared = BTreeSet::new();
    for target in panel.targets().iter().filter(|item| item.members.len() > 1) {
        if let Some(group) = &target.group {
            if shared.insert(group) {
                notes.push(fill(labels.phones_group_members, &[group, &target.members.join(labels.goals_list_separator)]));
            }
        }
    }
    if !shared.is_empty() {
        notes.push(labels.phones_group_locked.to_owned());
    }
    data.notes = notes.join("\n").into();
    let picked = panel.picked();
    if let Snapshot::Usb(list) = read {
        if let (Some(target), Some(Review::Binding(plan))) = (picked, panel.plan) {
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
    let read_only = panel.targets().iter().all(|item| item.members.len() > 1);
    let Snapshot::Usb(list) = read else {
        if !read_only {
            data.status = labels.phones_scan_hint.into();
        }
        return;
    };
    // A stale selection's reason takes precedence over the usual prompt.
    if !data.failed {
        if list.rows().is_empty() {
            data.status = labels.phones_no_usb.into();
        } else if !read_only {
            if picked.is_none() {
                data.status = labels.phones_pick.into();
            } else {
                data.usb_title = labels.phones_bind.into();
            }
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
