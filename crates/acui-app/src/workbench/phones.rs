// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #518. Only an explicit USB read may also compare the running
//! registrations with the file. The list itself never proves ownership.
//!
//! G1a and G1b (Runtime 70ec0553 `contracts/device-binding.md:779-860`): a press beside an
//! application asks one more USB read with a review ticket; a phone picked from that read (or
//! unbinding) and one hold send one conditional write through the Lab. The review is taken by that
//! hold and never sent again; any change of the page's evidence voids it. The ticket and the keys
//! stay inside `acui_source::phone_devices::Review`.
//!
//! The review's card lists the phones it offers, each with its own pick, the same selection as the
//! USB list's. Near the review's end, or once it closed by its time, "Read Again and Keep Selection"
//! asks one new ticket read of the same review and picks the same phone there again, found by its
//! device key (`phone_devices::Kept`, in memory only): the person still checks and holds Confirm,
//! and the new read sends nothing.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use acui_rows::format_second;
use acui_source::phone_devices::{
    self, reread_before, review_left, review_open, shared_models, review_window, window_words, Ask, Binding, Choice, Kept,
    Lang, Listing, Pair, Phone, ReadTime, Review, Said, ScanSource, Shown, Subject, System, Target, Usb,
    Written,
};

use super::model::{Model, Page};
use super::paint::{now_ms, sync, takeover_text};
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, Labels, Language, EN, ZH};
use crate::ui::{current, Ui};
use crate::{PhoneInfo, PhonesData, WorkbenchWindow};

const THREAD: &str = "acui-phones";
const WRITE_THREAD: &str = "acui-phone-binding";

#[derive(Clone, PartialEq, Eq)]
enum Read {
    Configured,
    Usb(Ask),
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

impl Report {
    fn listing(&self) -> Option<&Listing> {
        match &self.snapshot {
            Snapshot::Usb(list) => Some(list),
            Snapshot::Configured(_) => None,
        }
    }

    /// A review may be confirmed only while its read is still corroborated and less than
    /// `phones_review_seconds` old ([`review_window`]). Accepting the read took `status_fresh_seconds` at most (`settle`); how
    /// long a person takes to pick and hold is not bound by that: the Lab checks the ticket again.
    fn timely(&self, now: ReadTime) -> bool {
        self.request.active.load(Ordering::Acquire) && review_open(self.completed, now, limit(), review_window())
    }
}

/// A write, from its hold to its end. It outlives every read of the page, not the page.
enum Write {
    /// The read it came from (voiding it stops a write not yet sent), the page's own flag (a closed
    /// page reads nothing back), and what it does.
    Pending { read: Arc<Request>, open: Arc<AtomicBool>, what: Said },
    Done(Shown),
}

/// How a read asked by "Read Again and Keep Selection" came out for what was picked.
#[derive(Clone, Copy)]
enum Reread {
    /// The same phone (by its device key), or unbinding, picked again: where it is in the new read.
    Kept(Choice),
    /// Not in this read, so nothing is picked.
    Gone { unbind: bool },
    /// The read gave no review; its notes say why.
    NoReview,
}

#[derive(Default)]
pub(super) struct Panel {
    pending: Option<Arc<Request>>,
    report: Option<Report>,
    expired: bool,
    error: Option<Said>,
    /// What is picked in the open review; any change of the page drops it.
    choice: Option<Choice>,
    write: Option<Write>,
    /// A review closed because its read grew `phones_review_seconds` old; said until the next read.
    lapsed: bool,
    /// What was picked in that review, and where in its list, for one new read to pick again;
    /// any other read or change of the page drops it.
    held: Option<(Kept, Choice)>,
    /// What the read out now is to pick again, until it settles.
    carry: Option<Kept>,
    /// How that read came out; said until the next pick, cancel, hold or read.
    reread: Option<Reread>,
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

/// A review closed by its window, in words that follow `phones_review_seconds`: 「这次读取已过 3 分钟，
/// 请重新读取 USB 设备。」 at the default.
fn lapsed_words(labels: &Labels, lang: Lang) -> String {
    fill(labels.phones_review_stale, &[window_words(review_window()).in_lang(lang)])
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(request) = &self.pending {
            request.active.store(false, Ordering::Release);
        }
        if let Some(Write::Pending { open, .. }) = &self.write {
            open.store(false, Ordering::Release);
        }
    }
}

impl Panel {
    /// A reconnect to the same owner cannot revive either kind of read, nor a review.
    pub(super) fn expire_read(&mut self) {
        if let Some(request) = &self.pending {
            request.active.store(false, Ordering::Release);
        }
        if let Some(report) = &self.report {
            report.request.active.store(false, Ordering::Release);
        }
        if let Some(Write::Pending { read, .. }) = &self.write {
            read.active.store(false, Ordering::Release);
        }
        self.choice = None;
        self.lapsed = false;
        self.held = None;
        self.carry = None;
        self.reread = None;
        if self.report.take().is_some() || self.pending.is_some() {
            self.expired = true;
        }
    }

    /// Closes the open review once its read is `phones_review_seconds` old; the list stays, and what
    /// was picked is held for "Read Again and Keep Selection". A review voided (its read no longer
    /// active) holds nothing. True when it closed one now.
    fn close_lapsed_review(&mut self, now: ReadTime) -> bool {
        let Some(report) = &mut self.report else { return false };
        if report.timely(now) {
            return false;
        }
        let active = report.request.active.load(Ordering::Acquire);
        let Snapshot::Usb(listing) = &mut report.snapshot else { return false };
        let Some(review) = listing.take_review() else { return false };
        self.held = self.choice.filter(|_| active)
            .and_then(|choice| review.keep(choice).map(|kept| (kept, choice)));
        self.choice = None;
        self.reread = None;
        self.lapsed = true;
        true
    }

    /// Whether "Read Again and Keep Selection" is offered: nothing out and no end only the Lab
    /// settles; a pick held from a review closed by its time, or a pick in the open review with
    /// `phones_review_reread_seconds` or less left.
    fn reread_offered(&self, now: ReadTime) -> bool {
        if self.pending.is_some() || self.writing() || self.sticky() || self.expired {
            return false;
        }
        if self.held.is_some() {
            return self.lapsed && self.report.is_some();
        }
        let (Some(report), Some(choice)) = (&self.report, self.choice) else { return false };
        let Some(review) = report.listing().and_then(Listing::review) else { return false };
        let left = review_left(report.completed, now, limit(), review_window());
        review.offers(choice) && (!report.timely(now) || Duration::from_secs(left) <= reread_before())
    }

    /// What that read keeps, when it is offered: the pick held, or the open review's.
    fn take_carry(&mut self, now: ReadTime) -> Option<Kept> {
        if !self.reread_offered(now) {
            return None;
        }
        if let Some((kept, _)) = self.held.take() {
            return Some(kept);
        }
        let choice = self.choice?;
        self.review()?.keep(choice)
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

    fn writing(&self) -> bool {
        matches!(self.write, Some(Write::Pending { .. }))
    }

    /// An end only the Lab or a fresh look settles: no other change is offered on this page.
    fn sticky(&self) -> bool {
        matches!(&self.write, Some(Write::Done(shown)) if shown.sticky)
    }

    fn review(&self) -> Option<&Review> {
        self.report.as_ref()?.listing()?.review()
    }
}

pub fn install(window: &WorkbenchWindow) {
    window.on_phones_open(|| {
        if let Some(ui) = current() {
            let mut model = ui.model.borrow_mut();
            if model.page() == Page::Settings && model.phones.is_none() {
                model.phones = Some(Panel::default());
                drop(model);
                refresh(&ui, Read::Configured, None);
            }
        }
    });
    window.on_phones_refresh(|| {
        if let Some(ui) = current() {
            refresh(&ui, Read::Configured, None);
        }
    });
    window.on_phones_scan(|| {
        if let Some(ui) = current() {
            refresh(&ui, Read::Usb(Ask::Plain), None);
        }
    });
    window.on_phones_act(|key| {
        if let Some(ui) = current() {
            act(&ui, key.as_str());
        }
    });
    window.on_phones_confirm(|| {
        if let Some(ui) = current() {
            confirm(&ui);
        }
    });
}

/// Not while a write runs: its end is shown on this page.
pub fn back(ui: &Ui) {
    if ui.model.borrow().phones.as_ref().is_some_and(Panel::writing) {
        return;
    }
    ui.model.borrow_mut().phones = None;
    paint(ui);
}

/// Losing evidence only withdraws a result. Never schedule a replacement. An open review is
/// painted each tick, for its time left.
pub(super) fn check_freshness(ui: &Ui) {
    let mut model = ui.model.borrow_mut();
    if model.phones.is_none() {
        return;
    }
    let source = model.phone_source();
    let Some(panel) = &mut model.phones else { return };
    let now = read_time();
    if !panel.expired && panel.invalidate_if_stale(source.as_ref(), now) {
        panel.expire_read();
    }
    let closed = panel.close_lapsed_review(now);
    let reviewing = panel.review().is_some();
    if !panel.expired && !reviewing && !closed {
        return;
    }
    drop(model);
    if closed || reviewing || ui.workbench().is_some_and(|window| !window.get_phones().failed) {
        paint(ui);
    }
}

/// One read. `carry` is what "Read Again and Keep Selection" picks again in it, when it asked it;
/// every other read drops what was held.
fn refresh(ui: &Ui, read: Read, carry: Option<Kept>) {
    let mut model = ui.model.borrow_mut();
    let source = model.phone_source();
    let Some(panel) = &mut model.phones else { return };
    if panel.pending.is_some() || panel.writing() {
        return;
    }
    panel.error = None;
    panel.choice = None;
    panel.lapsed = false;
    panel.held = None;
    panel.reread = None;
    if !panel.sticky() {
        panel.write = None;
    }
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
    panel.carry = carry;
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
            let ask = match &request.read {
                Read::Configured => {
                    return phone_devices::configured(&state, &request.source).map(Snapshot::Configured);
                }
                Read::Usb(ask) => ask,
            };
            let (Some(root), Ok(paths)) = place else {
                return Err(Said::new(ZH.phones_no_lab, EN.phones_no_lab));
            };
            if !crate::install::same_place(&root, &paths.root) {
                return Err(Said::new(ZH.phones_wrong_root, EN.phones_wrong_root));
            }
            crate::install::check_start_root(&root, &state)
                .map_err(|_| Said::new(ZH.phones_wrong_root, EN.phones_wrong_root))?;
            phone_devices::list(&root, &state, &request.source, ask, || request.live(read_time()))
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
    let carry = panel.carry.take();
    match result {
        Ok((snapshot, completed)) if !panel.expired && token.active.load(Ordering::Acquire)
            && token.source.accepts(source.as_ref(), token.started, completed, read_time(), limit()) =>
        {
            panel.report = Some(Report { request: Arc::clone(token), completed, snapshot });
            panel.choice = None;
            if let Some(kept) = carry {
                let again = panel.report.as_ref().and_then(Report::listing).and_then(Listing::review)
                    .map(|review| review.again(&kept));
                let (outcome, logged) = match again {
                    Some(Some(choice)) => (Reread::Kept(choice), "the pick is in the new read and is selected again"),
                    Some(None) => (Reread::Gone { unbind: kept.unbind() }, "the pick is not in the new read"),
                    None => (Reread::NoReview, "the new read gave no review"),
                };
                if let Reread::Kept(choice) = outcome {
                    panel.choice = Some(choice);
                }
                panel.reread = Some(outcome);
                // What became of the pick only, never the phone, its key, serial or place; the page
                // says the rest, so it does not by itself put the log's place on the window.
                report::log_quiet(THREAD, &format!("phone review read again: {logged}"));
            }
        }
        Ok(_) => panel.expired = true,
        Err(why) => panel.error = Some(why),
    }
    drop(model);
    paint(ui);
    ui.paint_log_notes();
}

/// The review a press beside `target` asks for, when the read on the page offers one: an ungrouped
/// application matching in effect and in the file (51), or the first member of a named group whose
/// members all are bound and match (52), on a comparison that matches whole.
fn offer(listing: &Listing, target: &Target) -> Option<Ask> {
    let (_, checked) = listing.comparison()?;
    let offers = listing.offers();
    if !checked.same {
        return None;
    }
    match &target.group {
        None => (offers.single && checked.instances.get(&target.alias)?.same)
            .then(|| Ask::Single(target.alias.clone())),
        Some(group) => {
            let mut members = listing.targets().iter().filter(|t| t.group.as_ref() == Some(group));
            let first = members.next()?;
            let bound = std::iter::once(first).chain(members).all(|member| {
                checked.instances.get(&member.alias)
                    .is_some_and(|pair| pair.same && pair.effective != Binding::Unbound)
            });
            (offers.group && bound && first.alias == target.alias).then(|| Ask::Group(group.clone()))
        }
    }
}

/// A row's button or a review's choice: `app:<alias>` asks a review, `usb:<place>` (in the card or
/// in the USB list, the same selection) or `unbind` picks, `cancel` drops the review, `reread` asks
/// one new ticket read of the same review that picks the same phone again, and sends nothing.
fn act(ui: &Ui, key: &str) {
    let mut model = ui.model.borrow_mut();
    let Some(panel) = &mut model.phones else { return };
    if panel.pending.is_some() || panel.writing() {
        return;
    }
    if let Some(alias) = key.strip_prefix("app:") {
        let ask = if panel.sticky() {
            None
        } else {
            panel.report.as_ref().and_then(Report::listing).and_then(|listing| {
                listing.targets().iter().find(|t| t.alias == alias).and_then(|target| offer(listing, target))
            })
        };
        drop(model);
        if let Some(ask) = ask {
            refresh(ui, Read::Usb(ask), None);
        }
        return;
    }
    if key == "reread" {
        let carry = panel.take_carry(read_time());
        drop(model);
        match carry {
            Some(kept) => refresh(ui, Read::Usb(kept.ask()), Some(kept)),
            None => paint(ui),
        }
        return;
    }
    let choice = match key {
        "cancel" => None,
        "unbind" => Some(Choice::Unbind),
        other => match other.strip_prefix("usb:").and_then(|at| at.parse::<usize>().ok()) {
            Some(at) => Some(Choice::Phone(at)),
            None => return,
        },
    };
    match choice {
        None => {
            panel.choice = None;
            panel.held = None;
            panel.reread = None;
            if let Some(Report { snapshot: Snapshot::Usb(listing), .. }) = &mut panel.report {
                listing.take_review();
            }
        }
        Some(choice) if panel.review().is_some_and(|review| review.offers(choice)) => {
            panel.choice = Some(choice);
            panel.reread = None;
        }
        Some(_) => {}
    }
    drop(model);
    paint(ui);
}

/// The change one hold sends, in both languages, the phone by its place in the read.
fn describe(review: &Review, choice: Choice, listing: &Listing) -> Said {
    let words = |labels: &Labels| {
        let phone = |at: usize| {
            let name = listing.rows().get(at).map(phone_name).unwrap_or_default();
            fill(labels.phones_usb_phone, &[&(at + 1).to_string(), &name])
        };
        match (review.subject(), choice) {
            (Subject::Single { alias, .. }, Choice::Phone(at)) => fill(labels.phones_what_bind, &[alias, &phone(at)]),
            (Subject::Single { alias, .. }, Choice::Unbind) => fill(labels.phones_what_unbind, &[alias]),
            (Subject::Group { group, members }, Choice::Phone(at)) => {
                fill(labels.phones_what_group, &[group, &members.len().to_string(), &phone(at)])
            }
            (Subject::Group { group, .. }, Choice::Unbind) => fill(labels.phones_what_unbind, &[group]),
        }
    };
    Said::new(words(&ZH), words(&EN))
}

/// The hold: every gate the page can see, then the review taken out and sent once off the window's
/// thread, where `phone_devices::change` checks the rest again before the Lab runs.
fn confirm(ui: &Ui) {
    let now = read_time();
    let mut model = ui.model.borrow_mut();
    let source = model.phone_source();
    let epoch = model.online_epoch().map(str::to_owned);
    let Some(panel) = &mut model.phones else { return };
    let choice = panel.choice.take();
    let blocked = panel.pending.is_some() || panel.writing() || panel.expired || panel.sticky()
        || panel.invalidate_if_stale(source.as_ref(), now);
    let Some(seen) = panel.report.as_mut().filter(|_| !blocked) else {
        drop(model);
        paint(ui);
        return;
    };
    let timely = seen.timely(now);
    let read = Arc::clone(&seen.request);
    let completed = seen.completed;
    let Snapshot::Usb(listing) = &mut seen.snapshot else { return };
    let offered = choice.filter(|choice| {
        timely && listing.review().is_some_and(|review| {
            epoch.as_deref() == Some(review.epoch()) && review.offers(*choice)
        })
    });
    let (Some(choice), Some(review)) = (offered, offered.and_then(|_| listing.take_review())) else {
        drop(model);
        paint(ui);
        return;
    };
    let what = describe(&review, choice, listing);
    let open = Arc::new(AtomicBool::new(true));
    panel.report = None;
    panel.held = None;
    panel.reread = None;
    panel.write = Some(Write::Pending { read: Arc::clone(&read), open: Arc::clone(&open), what: what.clone() });
    drop(model);
    paint(ui);
    let Ok(launcher) = &ui.launcher else {
        let written = Written::NotSent(Said::new(ZH.runners_no_settings, EN.runners_no_settings));
        settle_write(ui, &open, written.shown(&what), written.log_line());
        return;
    };
    let state = launcher.state_root.clone();
    let place = (launcher.checked_root.clone(), launcher.tool_paths());
    let (mine, described) = (Arc::clone(&open), what.clone());
    let spawned = spawn_worker(WRITE_THREAD, move || {
        let root = place.0.clone();
        let page = Arc::clone(&open);
        let written = catch_unwind(AssertUnwindSafe(|| {
            let (Some(root), Ok(paths)) = place else {
                return Written::NotSent(Said::new(ZH.phones_no_lab, EN.phones_no_lab));
            };
            if !crate::install::same_place(&root, &paths.root) || crate::install::check_start_root(&root, &state).is_err() {
                return Written::NotSent(Said::new(ZH.phones_wrong_root, EN.phones_wrong_root));
            }
            let confirmed = || read.active.load(Ordering::Acquire) && review_open(completed, read_time(), limit(), review_window());
            let still_open = || page.load(Ordering::Acquire);
            let mut log = |line: String| report::log(WRITE_THREAD, &line);
            phone_devices::change(&root, &state, &read.source, review, choice, &confirmed, &still_open, &mut log)
        }))
        .unwrap_or_else(|_| phone_devices::interrupted(root.as_deref()));
        let (shown, logged) = (written.shown(&what), written.log_line());
        report::post(WRITE_THREAD, move || {
            if let Some(ui) = current() {
                settle_write(&ui, &open, shown, logged);
            }
        });
    });
    if let Err(error) = spawned {
        let why = Said::new(fill(ZH.thread_failed, &[&error.to_string()]), fill(EN.thread_failed, &[&error.to_string()]));
        let written = Written::NotSent(why);
        settle_write(ui, &mine, written.shown(&described), written.log_line());
    }
}

/// `logged` is `Written::log_line`: codes and ids only, never what the page shows.
fn settle_write(ui: &Ui, open: &Arc<AtomicBool>, shown: Shown, logged: String) {
    report::log(WRITE_THREAD, &logged);
    let mut model = ui.model.borrow_mut();
    if let Some(panel) = &mut model.phones {
        if matches!(&panel.write, Some(Write::Pending { open: own, .. }) if Arc::ptr_eq(own, open)) {
            panel.write = Some(Write::Done(shown));
            panel.choice = None;
        }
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
        ..PhoneInfo::default()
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
        ..PhoneInfo::default()
    }
}

pub fn paint(ui: &Ui) {
    let Some(window) = ui.workbench() else { return };
    let labels = ui.labels();
    let mut data = PhonesData { title: labels.phones_title.into(), ..PhonesData::default() };
    let mut apps = Vec::new();
    let mut devices = Vec::new();
    let mut candidates = Vec::new();
    {
        let model = ui.model.borrow();
        if let Some(panel) = &model.phones {
            let mut lists = Rows { apps: &mut apps, devices: &mut devices, candidates: &mut candidates };
            view(&model, panel, labels, &mut data, &mut lists);
        }
    }
    sync(window.get_phone_applications(), apps, |rows| window.set_phone_applications(rows));
    sync(window.get_phone_devices(), devices, |rows| window.set_phone_devices(rows));
    sync(window.get_phone_candidates(), candidates, |rows| window.set_phone_candidates(rows));
    if window.get_phones() != data {
        window.set_phones(data);
    }
}

/// The page's three lists: the applications, the USB phones, and the phones the open review's card
/// offers.
struct Rows<'a> {
    apps: &'a mut Vec<PhoneInfo>,
    devices: &'a mut Vec<PhoneInfo>,
    candidates: &'a mut Vec<PhoneInfo>,
}

/// One phone as the review's card lists it, 「第 n 台 · 型号」: the bridge's model word, else its
/// system.
fn phone_choice(at: usize, kind: System, model: Option<&str>, labels: &Labels) -> String {
    fill(labels.phones_candidate, &[&(at + 1).to_string(), model.unwrap_or(system(kind))])
}

/// A pick as the card names it: the phone at its place in `listing`, or unbinding.
fn pick_words(choice: Choice, listing: &Listing, labels: &Labels) -> String {
    match choice {
        Choice::Phone(at) => listing.rows().get(at)
            .map(|phone| phone_choice(at, phone.system, phone.model.as_deref(), labels))
            .unwrap_or_else(|| fill(labels.phones_usb_entry, &[&(at + 1).to_string()])),
        Choice::Unbind => labels.phones_unbind.to_owned(),
    }
}

/// "Read Again and Keep Selection" when it is offered: beside it what it does, and above, once the
/// review closed, what was picked; then how such a read came out.
fn reread_view(panel: &Panel, listing: Option<&Listing>, now: ReadTime, labels: &Labels, data: &mut PhonesData) {
    if panel.reread_offered(now) {
        data.reread = labels.phones_reread.into();
        data.reread_after = labels.phones_reread_after.into();
        if let (Some((_, choice)), Some(list)) = (&panel.held, listing) {
            data.reread_note = fill(labels.phones_reread_held, &[&pick_words(*choice, list, labels)]).into();
        }
    }
    let Some(outcome) = panel.reread else { return };
    let (note, warning) = match (outcome, listing) {
        (Reread::Kept(Choice::Unbind), _) => (labels.phones_reread_kept_unbind.to_owned(), false),
        (Reread::Kept(choice), Some(list)) => {
            (fill(labels.phones_reread_kept, &[&pick_words(choice, list, labels)]), false)
        }
        (Reread::Kept(_), None) => return,
        (Reread::Gone { unbind: true }, _) => (labels.phones_reread_unbind_gone.to_owned(), true),
        (Reread::Gone { unbind: false }, _) => (labels.phones_reread_gone.to_owned(), true),
        (Reread::NoReview, _) => (labels.phones_reread_no_review.to_owned(), true),
    };
    data.reread_note = note.into();
    data.reread_warning = warning;
}

/// The open review's card: its subject, where the phone is now and the time left, unbinding when
/// offered, and the held confirm with what it does or why it is off.
#[allow(clippy::too_many_arguments)]
fn review_card(
    review: &Review,
    choice: Option<Choice>,
    listing: &Listing,
    report: &Report,
    now: ReadTime,
    labels: &Labels,
    lang: Lang,
    data: &mut PhonesData,
) {
    let timely = report.timely(now);
    data.review = true;
    data.review_title = match review.subject() {
        Subject::Single { alias, .. } => fill(labels.phones_review_single, &[alias]),
        Subject::Group { group, members } => {
            let names: Vec<&str> = members.iter().map(|(alias, _)| alias.as_str()).collect();
            fill(labels.phones_review_group, &[group, &names.join(labels.goals_list_separator)])
        }
    }
    .into();
    let mut note = fill(labels.phones_review_current, &[&binding(review.current(), labels)]);
    note.push('\n');
    let choices = review.choices();
    if choices.is_empty() {
        note.push_str(labels.phones_review_none);
    } else {
        let left = review_left(report.completed, now, limit(), review_window());
        note.push_str(&fill(labels.phones_review_window, &[window_words(review_window()).in_lang(lang), &left.to_string()]));
    }
    data.review_note = note.into();
    let unbinding = review.offers(Choice::Unbind);
    if unbinding {
        data.unbind = if choice == Some(Choice::Unbind) { labels.phones_unbind_picked } else { labels.phones_unbind }.into();
    }
    data.cancel = labels.phones_cancel.into();
    data.confirm = labels.phones_confirm.into();
    match choice {
        Some(choice) if timely && review.offers(choice) => {
            data.confirm_enabled = true;
            data.confirm_after = fill(labels.phones_confirm_after, &[describe(review, choice, listing).in_lang(lang)]).into();
        }
        _ if !timely => data.confirm_off = lapsed_words(labels, lang).into(),
        _ if choices.is_empty() => {}
        _ if unbinding => data.confirm_off = labels.phones_confirm_pick_unbind.into(),
        _ => data.confirm_off = labels.phones_confirm_pick.into(),
    }
}

fn view(model: &Model, panel: &Panel, labels: &Labels, data: &mut PhonesData, lists: &mut Rows<'_>) {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
    let now = read_time();
    data.open = true;
    data.back = labels.phones_back.into();
    data.refresh = labels.phones_status_refresh.into();
    data.scan = labels.phones_scan.into();
    data.read_only = labels.phones_read_only.into();
    data.busy = panel.pending.is_some() || panel.writing();
    data.write_busy = panel.writing();
    match &panel.write {
        Some(Write::Pending { what, .. }) => data.write_status = fill(labels.phones_writing, &[what.in_lang(lang)]).into(),
        Some(Write::Done(shown)) => {
            data.write_status = shown.said.in_lang(lang).into();
            data.write_failed = shown.failed;
        }
        None => {}
    }
    if let Some(why) = &panel.error {
        data.status = why.in_lang(lang).into();
        data.failed = true;
    } else if model.online_epoch().is_none() {
        data.status = labels.phones_offline.into();
        data.failed = true;
    } else if panel.expired || panel.invalidate_if_stale(model.phone_source().as_ref(), now) {
        data.status = labels.phones_expired.into();
        data.failed = true;
    } else if let Some(request) = &panel.pending {
        data.status = match &request.read {
            Read::Configured => labels.phones_reading.into(),
            Read::Usb(Ask::Plain) => labels.phones_scanning.into(),
            Read::Usb(_) => labels.phones_ticketing.into(),
        };
    } else if panel.report.is_none() && matches!(panel.write, Some(Write::Done(_))) {
        data.status = labels.phones_after_write.into();
    } else if panel.lapsed {
        data.status = lapsed_words(labels, lang).into();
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
    // A change is offered only beside a comparison of this owner, and never after an end only the
    // Lab settles.
    let offering = listing.filter(|list| comparison.is_some() && !panel.sticky() && list.offers() != Default::default());
    if offering.is_some() {
        data.read_only = labels.phones_write_note.into();
    }
    let review = listing.and_then(Listing::review).filter(|review| model.online_epoch() == Some(review.epoch()));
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
        let mut info = application(model, target, pair, global, labels, lang);
        if let Some(ask) = offering.and_then(|list| offer(list, target)) {
            info.key = format!("app:{}", target.alias).into();
            info.action = match ask {
                Ask::Group(_) => labels.phones_change_group,
                _ => labels.phones_change,
            }
            .into();
            info.action_enabled = true;
        }
        lists.apps.push(info);
    }
    if targets.is_empty() {
        members.push(labels.phones_empty.to_owned());
    }
    data.groups = members.join("\n").into();
    if let Some(list) = listing {
        data.notes = list.warnings().iter().map(|why| why.in_lang(lang)).collect::<Vec<_>>().join("\n").into();
    }
    let timely = report.timely(now);
    match listing.map(Listing::rows) {
        Some(rows) if rows.is_empty() => data.usb_hint = labels.phones_no_usb.into(),
        Some(rows) => {
            data.usb_title = format!("{} · {at}", labels.phones_usb).into();
            lists.devices.extend(rows.iter().enumerate().map(|(index, phone)| {
                let row = comparison.and_then(|checked| {
                    checked.usb.get(index).map(|row| (row, checked.file_present))
                });
                let mut info = usb_row(phone, index, row, labels);
                if review.is_some_and(|review| review.offers(Choice::Phone(index))) {
                    let picked = panel.choice == Some(Choice::Phone(index));
                    info.key = format!("usb:{index}").into();
                    info.action = if picked { labels.phones_picked } else { labels.phones_pick }.into();
                    info.action_enabled = timely;
                    info.picked = picked;
                }
                info
            }));
        }
        None if !data.busy && !data.failed => data.usb_hint = labels.phones_scan_hint.into(),
        None => {}
    }
    if let (Some(review), Some(list)) = (review, listing) {
        review_card(review, panel.choice, list, report, now, labels, lang, data);
        // The same phones the USB list offers its picks at, each with its own: one selection.
        let offered = review.candidates(list.rows());
        if !offered.is_empty() {
            data.review_choices = labels.phones_review_choices.into();
        }
        // Two or more of one model differ here only by place, which a replug or a new read changes.
        let shared: Vec<String> = shared_models(&offered).iter()
            .map(|(model, count)| fill(labels.phones_review_same_model_count, &[model.as_str(), count.to_string().as_str()]))
            .collect();
        if !shared.is_empty() {
            data.review_same_model =
                fill(labels.phones_review_same_model, &[shared.join(labels.phones_review_same_model_separator).as_str()]).into();
        }
        lists.candidates.extend(offered.iter().map(|candidate| {
            let picked = panel.choice == Some(Choice::Phone(candidate.at));
            PhoneInfo {
                title: phone_choice(candidate.at, candidate.system, candidate.model.as_deref(), labels).into(),
                key: format!("usb:{}", candidate.at).into(),
                action: if picked { labels.phones_picked } else { labels.phones_pick }.into(),
                action_enabled: timely,
                picked,
                ..PhoneInfo::default()
            }
        }));
        let (pause, unpaused) = review_pauses(model, review, global, labels);
        data.review_pause = pause.into();
        data.review_pause_warning = unpaused;
        data.review_account = labels.phones_review_account.into();
    }
    reread_view(panel, listing, now, labels, data);
}

/// Whether each application the review changes is paused now, by the status the page reads: a
/// global pause counts; one the status does not show, or shows for another epoch, is not known to be
/// paused. Words only: a person may bind an application that runs, and is told what that does.
/// True when one is not known to be paused.
fn review_pauses(model: &Model, review: &Review, global: bool, labels: &Labels) -> (String, bool) {
    let (mut paused, mut running) = (Vec::new(), Vec::new());
    for (alias, id) in review.subject().identities() {
        let live = model.phone_instance(alias, id)
            .filter(|_| model.phone_status_current() && model.online_epoch() == Some(review.epoch()));
        match live {
            Some(item) if global || item.pause.is_some() => paused.push(alias),
            _ => running.push(alias),
        }
    }
    let mut lines = Vec::new();
    if !running.is_empty() {
        lines.push(fill(labels.phones_review_unpaused, &[&running.join(labels.goals_list_separator)]));
    }
    if !paused.is_empty() {
        lines.push(fill(labels.phones_review_paused, &[&paused.join(labels.goals_list_separator)]));
    }
    (lines.join("\n"), !running.is_empty())
}
