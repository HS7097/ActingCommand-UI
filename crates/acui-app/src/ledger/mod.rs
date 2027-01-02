// SPDX-License-Identifier: GPL-3.0-only
//! A ledger window's own side, apart from the read face: what it shows
//! (`state`), how that is painted, with every word of it (`paint`), its frame
//! reads (`frame`), a person's conditional resume of a scheduling pause
//! (`resume`), the problem report of the errors view or of one run (`export`, Workflow #467), and
//! its reader (`worker`), the thread that opens the read face after the window
//! is up and does every read of it.
//!
//! On the event loop a window only changes its state and hands its reader a
//! request (`Command`); a change that supersedes the reads in flight takes a
//! new generation under the same lock. The reader leaves what it read in the
//! state and asks for a repaint by the window's id, the one thing its job
//! carries; the window is found again in the shared state's registry (`find`).
//! Its three timers run on the event loop: the follow ticks, the time cursor's
//! rest, and while a read is in flight the busy line's clock.
//!
//! The registry's entry holds the window side, and the window side holds the
//! window; the window's callbacks and timers hold neither, so letting the
//! entry go lets the window go, and with it the reader's request channel.

pub mod export;
pub mod frame;
pub mod paint;
pub mod resume;
pub mod state;
pub mod tasks;
pub mod worker;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use acui_model::{Filters, InEffect, ViewModel, ALL_TABS};
use acui_rows::{code, EventQuery, EventSeverity, EventType, LedgerView, OriginModule};
use acui_source::{PauseTarget, SourceMode, FRAME_LOOKUP_REACH};
use slint::{SharedString, Timer, TimerMode};

use crate::settings::{TextSize, Theme};
use crate::ui::{self, language_from_index, Ui};
use crate::{launcher, report, LedgerWindow};
use frame::FrameSlot;
use paint::port_options;
use resume::{Resume, ResumeElsewhere};
use state::{
    Effects, FrameEventsSlot, LedgerFailure, LedgerShared, LedgerState, Phase, PortChoice, PortMap,
    RequestTag,
};
use worker::{Command, Opening};

// How often "follow latest" asks where the ledger is: one fact snapshot,
// which reads no ledger and writes nothing. A page query, which the Runtime's
// ledger reader pool answers and verifies, follows only when the ledger moved. How long the time
// cursor's handle must rest before the view reloads. Both the settings file's
// (`acui_model::tuning`): `ledger_follow_seconds` and `ledger_cursor_rest_ms`, 5 s and 400 ms
// unless it says otherwise.

/// How often the busy line's clock moves while a read is in flight.
const BUSY_TICK: Duration = Duration::from_secs(1);

/// What a ledger window opens: the state root, the face it was opened for,
/// and its first tab; and the pauses it offers no resume for, by the settings
/// file (`resume::ResumeElsewhere`).
#[derive(Clone)]
pub struct OpenArgs {
    pub state_root: PathBuf,
    pub mode: SourceMode,
    pub tab: Option<LedgerView>,
    pub resume_elsewhere: ResumeElsewhere,
}

/// One ledger window: the window itself; the state it is painted from, shared
/// with its reader; where its requests go; its frame reads; the module option
/// list as the box currently shows it, with what each entry after the first
/// one means, rebuilt from every page; and its three timers.
pub struct LedgerHandle {
    pub id: u64,
    /// Kept here, and so by the registry's entry: hidden when closed, then let
    /// go with the entry.
    pub window: LedgerWindow,
    open: OpenArgs,
    /// The face the current session asks for: the window's own (`open.mode`),
    /// or the offline face a person pressed for in a window of `auto`
    /// (`open_offline`).
    face: Cell<SourceMode>,
    pub shared: Arc<LedgerShared>,
    /// The reader of the current session; `None` when the system refused it.
    commands: RefCell<Option<Sender<Command>>>,
    pub frame: FrameSlot,
    pub module_options: RefCell<Vec<SharedString>>,
    pub module_choices: RefCell<Vec<OriginModule>>,
    /// The scheduling pause each pause line's resume entry names, in the order
    /// painted; `None` for a line that offers none (`resume::paint`).
    pauses: RefCell<Vec<Option<PauseTarget>>>,
    /// A person's conditional resume in this window (`resume`).
    resume: RefCell<Resume>,
    /// The task box's list for the instance picked online, and what its items
    /// pick as painted (`tasks`, Workflow #512).
    tasks: RefCell<tasks::TaskBox>,
    /// The problem report of the errors view or of one run (`export`, Workflow #467 UI-RPT-1, RPT-2).
    export: RefCell<export::Export>,
    /// Runs the follow ticks while "follow latest" is on.
    follow: Timer,
    /// Reloads once the time cursor's handle rests.
    cursor_rest: Timer,
    /// Moves the busy line's clock while a read is in flight.
    busy_tick: Timer,
    /// Closed by a person: nothing is painted or sent any more while the
    /// window waits to leave the registry.
    closed: Cell<bool>,
}

/// The ledger window `id`, while it is open.
pub fn find(id: u64) -> Option<Rc<LedgerHandle>> {
    ui::current()?.ledger(id)
}

/// Hands a repaint of window `id` to the event loop, unless one is handed and
/// has not run yet: that one paints what is there by then.
pub fn post_repaint(id: u64, shared: &LedgerShared) {
    if !shared.repaint_pending.swap(true, Ordering::SeqCst) {
        report::post("acui-ledger", move || repaint(id));
    }
}

/// A repaint a reader asked for, on the event loop.
pub fn repaint(id: u64) {
    let Some(handle) = find(id) else {
        return;
    };
    // Cleared first: what changes while this paint runs asks for another.
    handle.shared.repaint_pending.store(false, Ordering::SeqCst);
    let Some(ui) = ui::current() else {
        return;
    };
    handle.refresh(&ui);
}

/// The busy line of window `id` painted again: by its clock, or because the
/// reader started or ended a read.
pub fn busy_changed(id: u64) {
    let (Some(handle), Some(ui)) = (find(id), ui::current()) else {
        return;
    };
    handle.paint_busy(&ui);
}

/// A frame read of window `id`'s `session` found the material reader latched,
/// or its rebuild failed: the reader makes a new one, while that session is the
/// window's and its face is open.
pub fn refresh_reader(id: u64, session: u64) {
    let Some(handle) = find(id) else {
        return;
    };
    let current = {
        let state = handle.lock();
        state.tag.session == session && matches!(state.phase, Phase::Open(_))
    };
    if current {
        handle.send(Command::RefreshReader);
    }
}

impl LedgerHandle {
    /// Window `id`'s ledger side, before its reader starts: the state says the
    /// read face is opening.
    pub fn new(id: u64, window: LedgerWindow, open: OpenArgs) -> Rc<Self> {
        let tag = RequestTag { window: id, session: 1, generation: 1 };
        let state = LedgerState::opening(open.state_root.clone(), tag);
        Rc::new(Self {
            id,
            window,
            face: Cell::new(open.mode),
            open,
            shared: Arc::new(LedgerShared {
                state: Mutex::new(state),
                tick_in_flight: AtomicBool::new(false),
                repaint_pending: AtomicBool::new(false),
            }),
            commands: RefCell::new(None),
            frame: FrameSlot::default(),
            module_options: RefCell::new(Vec::new()),
            module_choices: RefCell::new(Vec::new()),
            pauses: RefCell::new(Vec::new()),
            resume: RefCell::new(Resume::default()),
            tasks: RefCell::new(tasks::TaskBox::default()),
            export: RefCell::new(export::Export::default()),
            follow: Timer::default(),
            cursor_rest: Timer::default(),
            busy_tick: Timer::default(),
            closed: Cell::new(false),
        })
    }

    /// The source this window was opened for: at most one window per source.
    pub fn mode(&self) -> SourceMode {
        self.open.mode
    }

    /// Closed by a person, and waiting to leave the registry.
    pub fn is_closed(&self) -> bool {
        self.closed.get()
    }

    /// The window's state. A reader that panicked while it held the lock left
    /// it poisoned: the state is taken as it is and shown as failed, whatever
    /// it says, until the reader's own handler states the panic or a reopen
    /// makes it anew.
    pub fn lock(&self) -> MutexGuard<'_, LedgerState> {
        match self.shared.state.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                if !matches!(state.phase, Phase::Failed { .. }) {
                    state.fail(LedgerFailure::Panicked(None));
                }
                state
            }
        }
    }

    /// Starts the reader of the session the state names now, of the face it
    /// asks for (`face`), with the view to start from: a new thread, which
    /// opens the read face first. A thread the system refuses fails the
    /// session, in the log and in the window, which is painted again for it
    /// whoever called: at start nothing else would.
    pub fn start(&self, carry: Option<(LedgerView, Filters)>) {
        let session = self.lock().tag.session;
        let opening = Opening {
            state_root: self.open.state_root.clone(),
            mode: self.face.get(),
            tab: self.open.tab,
            carry,
        };
        match worker::spawn(self.id, session, Arc::clone(&self.shared), opening) {
            Ok(sender) => *self.commands.borrow_mut() = Some(sender),
            Err(error) => {
                *self.commands.borrow_mut() = None;
                report::log("acui-ledger", &format!("acui-ledger-{}: {error}", self.id));
                self.lock().fail(LedgerFailure::NoThread(error.to_string()));
                post_repaint(self.id, &self.shared);
            }
        }
    }

    /// "Reopen": a new session on the same state root and face — except that a
    /// Runtime the launcher finds up takes a window of `auto` back to `auto`,
    /// which reads it online, whatever face its session had (the offline one a
    /// person pressed for included). See `reopen_as`.
    pub fn reopen(&self, ui: &Ui) {
        let runtime_ready = ui.launcher_view.borrow().runtime_ready();
        let face = if self.open.mode == SourceMode::Auto && runtime_ready {
            SourceMode::Auto
        } else {
            self.face.get()
        };
        self.reopen_as(ui, face);
    }

    /// A person's press of "open offline" in a window of `auto` that could not
    /// read online (`Phase::OfflineOffered`): a new session of the offline
    /// face. Only that phase offers it; a press that finds the window in any
    /// other does nothing.
    pub fn open_offline(&self, ui: &Ui) {
        if !matches!(self.lock().phase, Phase::OfflineOffered { .. }) {
            return;
        }
        self.reopen_as(ui, SourceMode::Offline);
    }

    /// A new session on the same state root, of `face`: the reader of the old
    /// one stops at its next page, and the new one opens the read face again,
    /// from the tab and filters the boxes show, without the time cursor. The
    /// last resume's line goes with the old session (`Resume::reopened`). A
    /// closed window starts nothing: its entry can still be pressed through
    /// the fade, and no later close would let that session go.
    fn reopen_as(&self, ui: &Ui, face: SourceMode) {
        if self.closed.get() {
            return;
        }
        self.face.set(face);
        self.follow.stop();
        self.cursor_rest.stop();
        self.window.set_following(false);
        self.window.set_cursor_value(1000.0);
        self.frame.clear();
        self.resume.borrow_mut().reopened();
        self.export.borrow_mut().reopened();
        let carry = {
            let mut state = self.lock();
            let carry = state.model.as_ref().map(|model| (model.tab, model.filters.clone()));
            let tag = RequestTag {
                window: self.id,
                session: state.tag.session + 1,
                generation: state.tag.generation + 1,
            };
            *state = LedgerState::opening(self.open.state_root.clone(), tag);
            carry
        };
        // The state was just made anew; a panic of the old reader poisoned
        // only the one it replaced.
        self.shared.state.clear_poison();
        self.shared.tick_in_flight.store(false, Ordering::SeqCst);
        self.start(carry);
        self.refresh(ui);
    }

    /// Closed by a person: the timers stop, the frame read in flight is no
    /// longer wanted, and the session is let go at once, so its reader leaves
    /// nothing more and stops at its next check — after the page in hand, or
    /// once an opening in flight returns. Nothing is painted or sent any more;
    /// the registry lets the window go after the close has been handled.
    pub fn close(&self) {
        self.closed.set(true);
        self.follow.stop();
        self.cursor_rest.stop();
        self.busy_tick.stop();
        self.export.borrow().closed();
        self.frame.clear();
        let mut state = self.lock();
        state.tag.session += 1;
        state.tag.generation += 1;
    }

    /// Hands the reader a request. One that cannot be handed — the reader is
    /// gone — fails the session, loudly. A closed window sends nothing.
    fn send(&self, command: Command) {
        if self.closed.get() {
            return;
        }
        let refused = match self.commands.borrow().as_ref() {
            Some(sender) => sender.send(command).is_err(),
            None => true,
        };
        if !refused {
            return;
        }
        report::log(
            "acui-ledger",
            &format!("acui-ledger-{}: no reader thread took the window's request", self.id),
        );
        {
            let mut state = self.lock();
            if matches!(state.phase, Phase::Opening { .. } | Phase::Open(_)) {
                state.fail(LedgerFailure::Gone);
            }
        }
        post_repaint(self.id, &self.shared);
    }

    /// Changes the live view model, if there is one; no read is superseded.
    pub fn edit(&self, change: impl FnOnce(&mut ViewModel)) {
        if let Some(model) = self.lock().live_mut() {
            change(model);
        }
    }

    /// Changes the live view model, and the port map with it when a pick in
    /// the box says no more what a status read took away, and takes a new
    /// generation under one lock, so no read under the old view lands after
    /// the change. `None` when there is no live view model.
    fn supersede(
        &self,
        change: impl FnOnce(&mut ViewModel, &mut PortMap),
    ) -> Option<RequestTag> {
        let mut guard = self.lock();
        let state = &mut *guard;
        if !matches!(state.phase, Phase::Open(_)) {
            return None;
        }
        let model = state.model.as_mut()?;
        change(model, &mut state.port_map);
        state.tag.generation += 1;
        Some(state.tag)
    }

    /// Changes the live view model and starts the view over from the pin, or
    /// from the position the time cursor is located at: the time it holds now,
    /// located first when it was not at this pin.
    pub fn restart(&self, change: impl FnOnce(&mut ViewModel, &mut PortMap)) {
        let Some(tag) = self.supersede(change) else {
            return;
        };
        self.cursor_rest.stop();
        self.send(Command::Reload { tag, earlier: false });
    }

    /// "Read earlier". A time the cursor holds but the view has not started
    /// from yet goes first: no window below its position is appended under
    /// rows read from another.
    pub fn load_more(&self) {
        if self.cursor_rest.running() {
            self.restart(|_, _| {});
            return;
        }
        let tag = {
            let state = self.lock();
            if state.live().is_none() {
                return;
            }
            state.tag
        };
        self.send(Command::Reload { tag, earlier: true });
    }

    /// The cursor's time and its label follow the handle at once: the time
    /// picked, interpolated over the committed span, and no filter. The reload
    /// waits until the handle rests, so a drag is one reload, not one per
    /// step; it locates the time as a position and reads down from there, on
    /// either face, with no time condition (#429 T3). A cursor reads down from
    /// the past: following stops at once. A closed window's timers stay
    /// stopped.
    pub fn cursor_moved(&self, ui: &Ui, value: f32) {
        if self.closed.get() {
            return;
        }
        let set = {
            let mut state = self.lock();
            let Some(model) = state.live_mut() else {
                return;
            };
            // In floating point: the span's two times need not be in order
            // (#411 A24).
            let time = model.span().and_then(|(from, to)| {
                let ratio = (value as f64 / 1000.0).clamp(0.0, 1.0);
                (ratio < 1.0).then(|| (from as f64 + (to as f64 - from as f64) * ratio) as u64)
            });
            match time {
                Some(time) => model.set_cursor(time),
                None => model.clear_cursor(),
            }
            time.is_some()
        };
        if set {
            self.stop_following();
        }
        let id = self.id;
        self.cursor_rest.start(TimerMode::SingleShot, acui_model::tuning::get().ledger_cursor_rest(), move || {
            if let Some(handle) = find(id) {
                handle.cursor_rested();
            }
        });
        self.refresh(ui);
    }

    fn cursor_rested(&self) {
        let Some(ui) = ui::current() else {
            return;
        };
        self.restart(|_, _| {});
        self.refresh(&ui);
    }

    /// A person's jump to the latest, on the reader.
    pub fn jump_latest(&self, ui: &Ui) {
        let Some(tag) = self.supersede(|_, _| {}) else {
            return;
        };
        self.cursor_rest.stop();
        self.send(Command::JumpLatest { tag });
        self.refresh(ui);
    }

    /// Turning following on catches up on the reader and starts the ticks, one
    /// every `ledger_follow_seconds`; what an earlier following failed at goes.
    /// Turning it off stops the ticks and leaves the view as it is. A closed
    /// window's timers stay stopped.
    pub fn set_following(&self, ui: &Ui, on: bool) {
        if self.closed.get() {
            return;
        }
        if !on {
            self.stop_following();
            self.refresh(ui);
            return;
        }
        let Some(tag) = self.supersede(|model, _| model.follow_error = None) else {
            return;
        };
        self.cursor_rest.stop();
        let id = self.id;
        self.follow.start(TimerMode::Repeated, acui_model::tuning::get().ledger_follow(), move || {
            if let Some(handle) = find(id) {
                handle.follow_tick();
            }
        });
        self.send(Command::FollowOn { tag });
        self.refresh(ui);
    }

    /// Stops following: no more ticks, the box unticked, a follow read in
    /// flight superseded, and what a tick failed at goes with it; the view
    /// keeps what it read.
    pub fn stop_following(&self) {
        self.follow.stop();
        self.window.set_following(false);
        let mut state = self.lock();
        let live = match state.live_mut() {
            Some(model) => {
                model.follow_error = None;
                true
            }
            None => false,
        };
        if live {
            state.tag.generation += 1;
        }
    }

    /// One tick of the follow timer: a time cursor set meanwhile stops the
    /// following; otherwise one follow tick is handed to the reader, unless
    /// the last one has not finished.
    fn follow_tick(&self) {
        let Some(ui) = ui::current() else {
            return;
        };
        let tag = {
            let state = self.lock();
            let bounded = match state.live() {
                Some(model) => model.cursor().is_some(),
                None => return,
            };
            let tag = state.tag;
            (!bounded).then_some(tag)
        };
        let Some(tag) = tag else {
            self.stop_following();
            self.refresh(&ui);
            return;
        };
        if self.shared.tick_in_flight.swap(true, Ordering::SeqCst) {
            return;
        }
        self.send(Command::FollowTick { tag });
    }

    /// Paints the window from its state alone (`paint`), after doing what the
    /// reader left for the event loop. The selected event's frame, when the
    /// loaded rows hold no capture of it, is asked of the reader here, and the
    /// display map of each run whose effect intents the pane draws when it is
    /// not known (UI-PT1); the pane says so until the answer comes. A closed
    /// window is not painted.
    pub fn refresh(&self, ui: &Ui) {
        if self.closed.get() {
            return;
        }
        let labels = ui.labels();
        let runtime_ready = ui.launcher_view.borrow().runtime_ready();
        // Runtime 0.12.197: who a program the adb gate turned away was is read from the gate's fact,
        // which the workbench reads with the settings; a paint while the workbench's model is out
        // has none at hand, and says so.
        let gate = paint::GateSeen {
            read: ui.model.try_borrow().ok().and_then(|model| {
                let gate = model.config_read()?.adb_gate.clone();
                Some(gate)
            }),
            developer: ui.developer_switches_shown(),
        };
        let (lookup, runs, busy) = {
            let mut guard = self.lock();
            let state = &mut *guard;
            let effects = std::mem::take(&mut state.effects);
            self.apply(effects);
            let lookup = wanted_frame_events(state);
            let runs = wanted_run_maps(state);
            tasks::sync(self, tasks::wanted(state));
            export::sync(self, ui, state);
            paint::refresh(&self.window, self, state, labels, runtime_ready, &gate);
            tasks::paint(&self.window, self, ui, labels, state);
            export::paint(&self.window, self, labels, state);
            (lookup, runs, state.busy.is_some())
        };
        // A failure the window shows may have made the technical log; the top
        // of every window says where it is.
        ui.paint_log_notes();
        self.tick_busy(busy);
        if let Some((frame, query, searched)) = lookup {
            self.send(Command::FrameEvents { frame, query, searched });
        }
        for (run, query, to) in runs {
            self.send(Command::RunMaps { run, query, to });
        }
    }

    /// Only the reopen offer, with the launcher's lines: a Runtime the
    /// launcher finds up now is offered to a window of `auto` that reads
    /// nothing for want of one, or reads offline.
    pub fn paint_reopen(&self, ui: &Ui) {
        if self.closed.get() {
            return;
        }
        let runtime_ready = ui.launcher_view.borrow().runtime_ready();
        let state = self.lock();
        let auto = self.open.mode == SourceMode::Auto;
        paint::paint_reopen(&self.window, &state, ui.labels(), runtime_ready, auto);
    }

    /// What the reader left for the event loop.
    fn apply(&self, effects: Effects) {
        if effects.cursor_top {
            self.window.set_cursor_value(1000.0);
        }
        if effects.forget_frame {
            self.frame.forget();
        }
        if effects.follow_halted {
            self.follow.stop();
            self.window.set_following(false);
        }
        if let Some(found) = effects.status_reread {
            self.resume.borrow_mut().reread(found);
        }
    }

    /// Only the busy line: by its clock, or as a read starts or ends.
    fn paint_busy(&self, ui: &Ui) {
        if self.closed.get() {
            return;
        }
        let busy = {
            let state = self.lock();
            self.window.set_busy_text(paint::busy_text(ui.labels(), &state).into());
            state.busy.is_some()
        };
        self.tick_busy(busy);
    }

    /// The busy line's clock runs only while a read is in flight.
    fn tick_busy(&self, busy: bool) {
        if busy == self.busy_tick.running() {
            return;
        }
        if !busy {
            self.busy_tick.stop();
            return;
        }
        let id = self.id;
        self.busy_tick.start(TimerMode::Repeated, BUSY_TICK, move || busy_changed(id));
    }
}

/// When the selected event's frame has no capture among the loaded rows and
/// the slot holds nothing for it: the slot is marked pending, and the frame's
/// id, the query by it and the positions it reads go to the reader. Online
/// the query is the frame id, the instance the event that names the frame
/// links (when it links one), and the window of positions `FRAME_LOOKUP_REACH`
/// either side of that event, within the pin (#429 Q7): a capture's
/// diagnostic records are appended when its run ends, so they may lie well
/// after it. Offline it is the frame id alone, as before: slice 1 leaves the
/// offline face's reads as they were.
fn wanted_frame_events(
    state: &mut LedgerState,
) -> Option<(String, EventQuery, Option<(u64, u64)>)> {
    let online = match &state.phase {
        Phase::Open(facts) => facts.follows,
        _ => return None,
    };
    let model = state.model.as_ref()?;
    let (basis, _) = model.selected_basis()?;
    let frame_id = basis.links.frame_id().copied()?;
    let frame = code(&frame_id);
    if state.frame_events.holds(&frame)
        || model.frame_group(&frame, &[], state.run_maps.maps()).target.is_some()
    {
        return None;
    }
    let mut query = EventQuery {
        view: Some(LedgerView::Events),
        frame_id: Some(frame_id),
        ..EventQuery::default()
    };
    // A loaded row lies within the pin, which only ever moves up.
    let at = basis.sequence;
    let searched = online.then(|| {
        (
            at.saturating_sub(FRAME_LOOKUP_REACH).max(1),
            at.saturating_add(FRAME_LOOKUP_REACH).min(model.snapshot_position()),
        )
    });
    if let Some((from, to)) = searched {
        query.instance_id = basis.links.instance_id().copied();
        query.from_sequence = Some(from);
        query.to_sequence = Some(to);
    }
    state.frame_events = FrameEventsSlot::Pending { frame: frame.clone() };
    Some((frame, query, searched))
}

/// UI-PT1: the runs whose display maps the frame pane needs and the slot does
/// not hold, each marked pending, with the query by run and the pin it reads up
/// to. The effect intents the pane draws are those on the selected event's frame
/// among the loaded rows and that frame's own events read for it, or, with no
/// frame, the selected event when it is one; a run is asked for one of them whose
/// map is not known, when it was never asked in this session or its last read
/// reached a position before the effect intent. Online the query is the run id,
/// the instance the effect intent links (when it links one), the type
/// `task.geometry_observed`, and the positions from 1 to the pin: the run id
/// bounds what it reads to the run's own records, back to its start, its link
/// index driving the Runtime's statement (945727d4
/// `crates/ledger/src/global/sqlite.rs:4777-4790, 4856`; `acui_source`'s
/// `check_online_page`, which lets a page that wide past only in exactly this
/// query's shape). Offline it is the run id and the type, as a frame's lookup
/// reads by frame id alone there.
fn wanted_run_maps(state: &mut LedgerState) -> Vec<(String, EventQuery, u64)> {
    let online = match &state.phase {
        Phase::Open(facts) => facts.follows,
        _ => return Vec::new(),
    };
    let Some(model) = state.model.as_ref() else {
        return Vec::new();
    };
    let frame = model.selected_basis().and_then(|(basis, _)| basis.links.frame_id().map(code));
    let extra = match frame.as_deref().and_then(|frame| state.frame_events.of(frame)) {
        Some(Ok(events)) => events.as_slice(),
        Some(Err(_)) | None => &[][..],
    };
    let pin = model.snapshot_position();
    let mut wanted: Vec<(String, EventQuery, u64)> = Vec::new();
    for effect in model.drawn_effects(frame.as_deref(), extra) {
        let Some(run_id) = effect.links.run_id() else {
            continue;
        };
        let run = code(run_id);
        let unknown =
            matches!(state.run_maps.maps().in_effect(&run, effect.sequence), InEffect::Unknown);
        if !unknown
            || !state.run_maps.wants(&run, effect.sequence)
            || wanted.iter().any(|(held, _, _)| *held == run)
        {
            continue;
        }
        let mut query = EventQuery {
            view: Some(LedgerView::Events),
            run_id: Some(*run_id),
            event_types: vec![EventType::TaskGeometryObserved],
            ..EventQuery::default()
        };
        if online {
            query.instance_id = effect.links.instance_id().copied();
            query.from_sequence = Some(1);
            query.to_sequence = Some(pin);
        }
        wanted.push((run, query, pin));
    }
    for (run, _, to) in &wanted {
        state.run_maps.ask(run, *to);
    }
    wanted
}

/// The ledger window's controls. Each only changes the window's state and
/// hands its reader a request, then paints the window again at once; the
/// reader paints it again as its reads land. While the read face is not open
/// every control that would query it is off, and a change finds no view model
/// to change. A callback holds the window's side weakly and finds the shared
/// state through its slot: the registry's entry is what keeps either.
pub fn install_callbacks(handle: &Rc<LedgerHandle>) {
    macro_rules! on {
        ($setter:ident, |$ledger:ident, $ui:ident, $value:ident| $body:expr) => {{
            let weak = Rc::downgrade(handle);
            handle.window.$setter(move |$value| {
                let (Some($ledger), Some($ui)) = (weak.upgrade(), ui::current()) else {
                    return;
                };
                $body;
                $ledger.refresh(&$ui);
            });
        }};
    }

    on!(on_tab_changed, |ledger, ui, index| {
        ledger.restart(|model, _| {
            model.tab = ALL_TABS[index.clamp(0, ALL_TABS.len() as i32 - 1) as usize]
        })
    });
    on!(on_minimum_severity_changed, |ledger, ui, index| {
        ledger.restart(|model, _| {
            model.filters.minimum_severity = match index {
                1 => Some(EventSeverity::Warning),
                2 => Some(EventSeverity::Error),
                3 => Some(EventSeverity::Fatal),
                _ => None,
            }
        })
    });
    on!(on_maximum_severity_changed, |ledger, ui, index| {
        ledger.restart(|model, _| {
            model.filters.maximum_severity = match index {
                1 => Some(EventSeverity::Info),
                2 => Some(EventSeverity::Warning),
                3 => Some(EventSeverity::Error),
                _ => None,
            }
        })
    });
    // By name against the list as it stands now, never by a position taken from
    // a list that the next page may have rebuilt.
    on!(on_module_changed, |ledger, ui, name| {
        let module = ledger
            .module_options
            .borrow()
            .iter()
            .position(|option| *option == name)
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| ledger.module_choices.borrow().get(index).copied());
        ledger.restart(|model, _| model.filters.origin_module = module)
    });
    // Offline a port is one instance: its whole set of ids goes into the
    // query, or nothing does. Online an instance the status read reports is
    // picked by its one id. The first item, and any name not on the list,
    // clears both. Any pick says no more what a status read took away.
    on!(on_port_changed, |ledger, ui, name| {
        let labels = ui.labels();
        ledger.restart(|model, port_map| {
            // The list the box shows: made in the language it was painted in,
            // which is the one shown now.
            let (options, choices) = port_options(labels, port_map);
            let choice = options
                .iter()
                .position(|option| *option == name)
                .and_then(|index| index.checked_sub(1))
                .and_then(|index| choices.get(index));
            let (port, instance_ids) = match choice {
                Some(PortChoice::Port(port)) => match port_map.entry(*port) {
                    Some(entry) => (Some(entry.port), entry.members.clone()),
                    None => (None, Vec::new()),
                },
                Some(PortChoice::Instance(id)) => (None, vec![*id]),
                None => (None, Vec::new()),
            };
            model.filters.port = port;
            model.filters.instance_ids = instance_ids;
            // A task belongs to the instance it was picked for (#512).
            model.filters.policy_task = None;
            port_map.forget_dropped();
        });
        // Each pick reads the instance's tasks anew, a failed read's too.
        tasks::forget(&ledger)
    });
    // The task box (#512), by name against the list it shows now: the first
    // item, and any name not on the list, clears the task.
    on!(on_task_changed, |ledger, ui, name| {
        let task = tasks::choice(&ledger, &name);
        ledger.restart(|model, _| model.filters.policy_task = task)
    });
    // Shown or hidden again from the pin: the performance monitor's routine
    // events are left out by the query or dropped as each window is read, never
    // from rows already held.
    on!(on_show_performance_changed, |ledger, ui, shown| {
        ledger.restart(|model, _| model.filters.show_performance = shown)
    });
    on!(on_id_changed, |ledger, ui, text| {
        ledger.restart(|model, _| model.filters.id_text = text.to_string())
    });
    // An event's row selects it; a burst's line (#524) opens or closes it.
    on!(on_row_clicked, |ledger, ui, index| {
        ledger.edit(|model| model.click_row(index.max(0) as usize))
    });
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_cursor_changed(move |value| {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            ledger.cursor_moved(&ui, value);
        });
    }
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_jump_latest(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            ledger.jump_latest(&ui);
        });
    }
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_follow_changed(move |on| {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            ledger.set_following(&ui, on);
        });
    }
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_load_more(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            ledger.load_more();
            ledger.refresh(&ui);
        });
    }
    // A new session of the window's read face: offered when it did not open,
    // when its reader stopped, when a read reached another Runtime, when a
    // window of `auto` reads nothing because it could not read online, or when
    // a Runtime is up while such a window reads nothing or reads offline.
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_reopen_ledger(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            ledger.reopen(&ui);
        });
    }
    // The offline face, offered only while a window of `auto` reads nothing
    // because it could not read online: a new session that opens it.
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_open_offline(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            ledger.open_offline(&ui);
        });
    }
    // Workflow #467 UI-RPT-1: the errors view's problem report: a folder asked
    // for, then the Lab's export; and the archive shown in Explorer.
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_export_report(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            export::pressed(&ledger, &ui);
            ledger.refresh(&ui);
        });
    }
    // Workflow #467 RPT-2: the problem report of the run the selected event names.
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_export_run(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            export::run_pressed(&ledger, &ui);
            ledger.refresh(&ui);
        });
    }
    {
        let weak = Rc::downgrade(handle);
        handle.window.on_open_report_folder(move || {
            let (Some(ledger), Some(ui)) = (weak.upgrade(), ui::current()) else {
                return;
            };
            export::open_folder(&ledger);
            ledger.refresh(&ui);
        });
    }
    // A pause line's resume entry, by the line's place as painted: the first
    // press only asks for the confirmation; the confirming press resumes.
    on!(on_resume_asked, |ledger, ui, index| resume::asked(&ledger, index));
    on!(on_resume_confirmed, |ledger, ui, index| resume::confirmed(&ledger, index));
    // The launcher's unlock entry: its confirming press.
    handle.window.on_unlock_owner(|| {
        if let Some(ui) = ui::current() {
            launcher::unlock(&ui);
        }
    });
    // The three display boxes are the shared state's: what is picked here is
    // applied to every window, and saved.
    handle.window.on_text_size_changed(|index| {
        if let Some(ui) = ui::current() {
            ui.set_text_size(TextSize::from_index(index));
        }
    });
    handle.window.on_language_changed(|index| {
        if let Some(ui) = ui::current() {
            ui.set_language(language_from_index(index));
        }
    });
    handle.window.on_color_scheme_changed(|index| {
        if let Some(ui) = crate::ui::current() {
            ui.set_color_scheme(crate::settings::ColorScheme::from_index(index));
        }
    });
    handle.window.on_theme_changed(|index| {
        if let Some(ui) = ui::current() {
            ui.set_theme(Theme::from_index(index));
        }
    });
}
