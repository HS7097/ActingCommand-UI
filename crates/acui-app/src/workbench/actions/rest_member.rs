// SPDX-License-Identifier: GPL-3.0-only
//! The shared device's idle member (#526). Selecting a row only prepares a review.
//! A second press must find the same group, settings sources, version and owner.

use acui_source::workbench::rest_member::{save, Group};

use super::{
    paint as panel, rules_pressed, rules_shown, send, Field, Reread, RuleItem, RulesView, Said,
    Write, Written,
};
use crate::report;
use crate::strings::{fill, Labels};
use crate::ui::Ui;
use crate::{AddChoice, RestMemberData};

const ITEM: RuleItem = RuleItem::RestMember;

#[derive(Debug, Clone)]
pub(super) struct Review {
    pub(super) owner: String,
    group: Group,
    target: Option<String>,
    expired: bool,
}

fn allowed(group: &Group, target: Option<&str>) -> bool {
    target != group.selected.as_deref()
        && match target {
            None => true,
            Some(id) => !group.protected && group.members.iter().any(|member| member.id == id),
        }
}

impl Review {
    fn matches(&self, owner: &str, group: &Group) -> bool {
        !self.expired
            && self.owner == owner
            && self.group == *group
            && allowed(group, self.target.as_deref())
    }
}

fn editable(ui: &Ui, owner: &str) -> Option<Group> {
    let model = ui.model.borrow();
    if model.standby_panel().changing() {
        return None;
    }
    match model.rest_group(owner) {
        Ok(group) => group,
        Err(problem) => {
            report::log(super::CONFIG_THREAD, problem.line());
            None
        }
    }
}

/// The empty key is "follow foreground". All other keys come from Status.
pub fn picked(ui: &Ui, key: &str) {
    let target = (!key.is_empty()).then_some(key);
    if let Some(rules) = rules_pressed(ui).filter(|rules| rules.hold.is_none()) {
        let owner = rules.instance_id;
        if let Some(group) = editable(ui, &owner).filter(|group| allowed(group, target)) {
            let mut model = ui.model.borrow_mut();
            let actions = model.actions_mut();
            actions.rest_review = Some(Review {
                owner,
                group,
                target: target.map(str::to_owned),
                expired: false,
            });
        }
    }
    panel::rescue(ui);
}

pub fn cancelled(ui: &Ui) {
    ui.model.borrow_mut().actions_mut().rest_review = None;
    panel::rescue(ui);
}

/// Take the confirmation before dispatch: it cannot be pressed twice, even on error.
pub fn confirmed(ui: &Ui) {
    let pending = ui.model.borrow_mut().actions_mut().rest_review.take();
    let Some(mut review) = pending else {
        panel::rescue(ui);
        return;
    };
    let ready = rules_shown(ui)
        .filter(|rules| rules.hold.is_none())
        .is_some_and(|rules| {
            editable(ui, &rules.instance_id)
                .is_some_and(|now| review.matches(&rules.instance_id, &now))
        });
    if !ready {
        report::log(
            super::CONFIG_THREAD,
            "idle member review is no longer current; nothing sent",
        );
        review.expired = true;
        ui.model.borrow_mut().actions_mut().rest_review = Some(review);
        panel::rescue(ui);
        return;
    }
    ui.model
        .borrow_mut()
        .actions_mut()
        .rules_speak_of(&review.owner);
    let write = Write::Configure {
        field: Field::Rules(ITEM),
        based_on: Some(review.group.version()),
    };
    send(ui, write, move |root| {
        Written::Rest(save(root, &review.group, review.target.as_deref()))
    });
}

fn answer(ui: &Ui, labels: &Labels, owner: &str, said: &Said) -> (String, bool) {
    match said {
        Said::ConfigApplied => (labels.rest_member_applied.to_owned(), false),
        Said::NotApplied => (labels.rest_member_unchanged.to_owned(), false),
        Said::NotSent {
            not_this_root: false,
        } => (labels.rest_member_changed.to_owned(), true),
        Said::UnconfirmedSeeNow => (labels.rest_member_unverified.to_owned(), true),
        Said::Unconfirmed => (labels.rest_member_unknown.to_owned(), true),
        Said::Rereading(Reread::Conflict) | Said::ConflictRefreshed => {
            (labels.rest_member_conflict.to_owned(), true)
        }
        _ => {
            let view = ui.model.borrow().actions_view();
            panel::rule_said_text(ui, labels, &view, owner, ITEM, Some(said))
        }
    }
}

fn choices(
    labels: &Labels,
    group: &Group,
    held: bool,
    review: Option<&Review>,
    data: &mut RestMemberData,
) -> Vec<AddChoice> {
    let title = |target: Option<&str>| {
        group
            .members
            .iter()
            .find(|m| Some(m.id.as_str()) == target)
            .map_or(labels.rest_member_follow, |m| m.alias.as_str())
    };
    let current = title(group.selected.as_deref());
    data.current = fill(labels.rest_member_group, &[&group.name, current]).into();
    if group.protected {
        data.blocked = labels.rest_member_protected.into();
    } else if held {
        data.blocked = labels.rest_member_busy.into();
    }
    let mut picked = group.selected.as_deref();
    if let Some(review) = review {
        if review.expired {
            data.blocked = labels.rest_member_expired.into();
        } else {
            picked = review.target.as_deref();
            data.review = match picked {
                Some(_) => fill(
                    labels.rest_member_review,
                    &[&group.name, current, title(picked)],
                ),
                None => fill(labels.rest_member_release, &[&group.name, current]),
            }
            .into();
            data.confirm = labels.rest_member_confirm.into();
            data.cancel = labels.cancel.into();
        }
    }
    let choice = |id: Option<&str>, name: &str, note: &str| AddChoice {
        key: id.unwrap_or("").into(),
        title: name.into(),
        note: note.into(),
        selected: picked == id,
        enabled: !held && picked != id && allowed(group, id),
        ..AddChoice::default()
    };
    let mut rows = vec![choice(
        None,
        labels.rest_member_follow,
        labels.rest_member_keep,
    )];
    for member in &group.members {
        let source = member
            .source
            .map_or("", |source| panel::source_text(labels, source));
        rows.push(choice(Some(&member.id), &member.alias, source));
    }
    rows
}

pub fn paint(ui: &Ui, rules: Option<&RulesView>) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let labels = ui.labels();
    let mut data = RestMemberData::default();
    let mut rows = Vec::new();
    if let Some(RulesView::Read(rules)) = rules {
        let owner = &rules.instance_id;
        let (read, held, said, review) = {
            let mut model = ui.model.borrow_mut();
            let read = model.rest_group(owner);
            let held = rules.hold.is_some() || model.standby_panel().changing();
            let actions = model.actions_mut();
            let said = actions.rules_said(owner, ITEM).cloned();
            let slot = &mut actions.rest_review;
            if slot.as_ref().is_some_and(|review| &review.owner != owner) {
                *slot = None;
            }
            if let Some(review) = slot.as_mut() {
                if held || !matches!(&read, Ok(Some(group)) if review.matches(owner, group)) {
                    review.expired = true;
                }
            }
            (read, held, said, slot.clone())
        };
        data.title = labels.rest_member_title.into();
        match read {
            Ok(Some(group)) => {
                data.shown = true;
                rows = choices(labels, &group, held, review.as_ref(), &mut data);
                // Workflow #526 standby read: read-only, the member the Runtime tells the device to
                // rest on now, by the newest status of its members' rows.
                let members: Vec<(&str, &str)> =
                    group.members.iter().map(|member| (member.id.as_str(), member.alias.as_str())).collect();
                data.live = crate::workbench::standby::device_rest(&ui.model.borrow(), &members, labels).into();
            }
            Ok(None) => {}
            Err(problem) => {
                panel::tell_once(ui, problem.line(), true);
                data.shown = true;
                data.blocked = labels.rest_member_unread.into();
            }
        }
        if let Some(said) = said.as_ref().filter(|_| review.is_none()) {
            let (line, failed) = answer(ui, labels, owner, said);
            data.shown = true;
            data.answer = line.into();
            data.failed = failed;
        }
    } else {
        ui.model.borrow_mut().actions_mut().rest_review = None;
    }
    panel::sync(window.get_rest_member_choices(), rows, |rows| {
        window.set_rest_member_choices(rows)
    });
    if window.get_rest_member() != data {
        window.set_rest_member(data);
    }
}
