// SPDX-License-Identifier: GPL-3.0-only
//! The workbench's one state (see `workbench`): what the reads left, and the rule
//! for which of them count. A read is taken only for the owner epoch `Link` names,
//! and only a `Status` read changes that epoch: a slice read before a restart that
//! lands after it says nothing, and a slice read of a new Runtime that lands before
//! `Status` saw it is read again, since `Status` seeing it pokes the slow thread.
//! A read begun before a write landed is let go before it gets here (`super::landed`),
//! and a write's answer counts only under its ticket (`actions`).

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::time::Instant;

use acui_rows::outcome::Tongue;
use acui_source::live_view::{window_device, TTL_MS};
use acui_source::phone_devices::ScanSource;
use acui_source::workbench::device::DeviceOp;
use acui_source::workbench::goal_records::{
    key_matches, records_key, Came, ItemsLoaded, LinesLoaded, NeedsLoaded, PartAnswer,
    RecordsLoaded, Room,
};
use acui_source::workbench::groups::{self, Place};
use acui_source::workbench::goals::{
    self, GoalAct, GoalLine, GoalsAnswer, GoalsPage, GoalsRead, OrderEdit, OrderRule, ValueControl,
};
use acui_source::workbench::inventory::PanelRead;
use acui_source::workbench::pack::{self, PacksAnswer, PacksRead};
use acui_source::workbench::standby_state::{self, StandbyAnswer};
use acui_source::workbench::{
    ActivityKind, ConfigRead, ExplainRead, FenceFact, InstanceLive, LiveRead, LiveSnapshot,
    PresetProblem, RunKey, StartRead, TasksRead,
};
use acui_source::add_instance::{SeenPause, SeenStatus};
use acui_source::host_desk::HostDesk;
use acui_source::{ClientFailure, PauseFact};

use super::actions::{self, AccountEntry, Actions, ActionsView, PresetView, RulesView};
use super::add::AddPanel;
use super::panel::{Panel, Readings};
use super::runners::RunnersPanel;
use super::standby::StandbyPanel;
use super::card::{self, CardView, Down, RailItem, Schedule};
use super::goals::{
    picker_view, GoalBars, GoalPressed, GoalRequest, GoalsView, OrderDraft, OtherNeed, OtherNeeds,
    PickAnswer, PickRequest, Picker, PickerView, Picks, WriteTarget, Writes,
};
use super::picture::{
    Doing, LinkNow, Offline, PictureView, Pictures, PreviewGate, RefreshHold, RefreshView,
};
use super::preview::{Order, Target};
use super::read::{Lane, Read};
use super::rescue::{Rescue, RescueHold, RescueView, Watch};
use super::settings::{self, AutostartView, SettingsView, StartView};
use super::stop::{Review, StopTarget, Stops};
use super::lift::{Lifts, Request as LiftRequest};
use super::switch::{Request, SwitchTarget, Switches};
use super::tasks::{self, Listing, SwitchesNow, TasksNow, TasksView};
use super::tools::{Displays, LabEntries, LastShutdown, NameTable, NamesRead, PackTable, WatchdogRead};
use crate::ledger::resume::ResumeElsewhere;
use crate::strings::{fill, Labels, Language};

/// The Runtime as the newest `Status` read found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// No read has come back yet.
    Unknown,
    Online { pid: u32, epoch: String },
    /// No Runtime to reach: not running.
    Absent(ClientFailure),
    /// A Runtime is there and did not answer: stopping, or busy for now.
    NoAnswer(ClientFailure),
    /// Something is wrong rather than merely down.
    Trouble(ClientFailure),
    /// Root mode only: the Runtime the state root names is not the installation folder's,
    /// or cannot be told to be, so nothing connected to it and nothing of it is read; the
    /// lamp and the red words at the top say so (`identity`).
    NotThisRoot,
    /// The thread that reads `Status` did not start, or is gone.
    ThreadFailed,
}

/// What the slow thread read of one kind: the last value taken, when it was, and
/// the failure of the reads since, if they failed.
pub struct Slice<T> {
    pub value: Option<T>,
    pub read_at: Option<Instant>,
    pub error: Option<ClientFailure>,
}

impl<T> Slice<T> {
    fn empty() -> Self {
        Self { value: None, read_at: None, error: None }
    }

    /// One read, held to the owner epoch online: one of another epoch says nothing. A
    /// failure names no epoch: one of a read that was out across a restart is taken for
    /// now, and the read that the restart poked, queued behind it, settles it next. That
    /// read does not itself fail for finding its connection over, since the lane asks
    /// again on a new one.
    fn take(
        &mut self,
        read: Result<T, ClientFailure>,
        epoch_of: impl Fn(&T) -> &str,
        online: &str,
        now: Instant,
    ) -> News<ClientFailure> {
        match read {
            Ok(value) if epoch_of(&value) != online => News::Nothing,
            Ok(value) => {
                let recovered = self.error.take().is_some();
                self.value = Some(value);
                self.read_at = Some(now);
                if recovered {
                    News::Recovered
                } else {
                    News::Nothing
                }
            }
            Err(failure) if self.error.as_ref() == Some(&failure) => News::Nothing,
            Err(failure) => {
                self.error = Some(failure.clone());
                News::Failed(failure)
            }
        }
    }
}

/// A reading thread that does not do its work; said in red until it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Its last read panicked: the message, for the log. The next read tries again.
    Panicked(String),
    /// It did not start, or is gone: why.
    NoThread(String),
}

impl Fault {
    pub fn text(&self, labels: &Labels) -> String {
        match self {
            Self::Panicked(_) => labels.read_panicked.to_owned(),
            Self::NoThread(error) => fill(labels.thread_failed, &[error]),
        }
    }
}

/// Which of the workbench's two pages shows: the accounts, or the settings. Only which:
/// both are always there, so what a box on the hidden one holds stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
}

impl Page {
    /// As `--page` spells it.
    pub fn from_wire(text: &str) -> Option<Self> {
        match text {
            "main" => Some(Self::Main),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}

/// Which of the main page's right column's three tabs shows (UI-3f1): the live view, the
/// account's daily task list, or its goals (Workflow #455 T1-C). For this run only, the live view
/// first; it stays across accounts and pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Picture,
    Tasks,
    Goals,
}

/// The daily task list's read (UI-3f1), of the one account `of` names while its list shows:
/// the last answer of this owner epoch, when it was, the failure of the reads since, and when
/// the slow thread was last told to read it now. Another account, or none, starts it anew.
#[derive(Default)]
struct TasksSlice {
    of: Option<String>,
    value: Option<TasksRead>,
    read_at: Option<Instant>,
    error: Option<ClientFailure>,
    asked_at: Option<Instant>,
    /// Shown again from what was kept of the account (`Model::tasks_kept`): no read of it has
    /// landed since the list came back to it, so the list says it is refreshing.
    kept: bool,
}

/// The same list's switches' read (UI-3f2), of the account it follows, on the same terms.
#[derive(Default)]
struct PacksSlice {
    of: Option<String>,
    value: Option<PacksRead>,
    read_at: Option<Instant>,
    error: Option<ClientFailure>,
    asked_at: Option<Instant>,
    /// Shown again from what was kept, as the list's (`TasksSlice::kept`): no switch can be
    /// pressed until a read of them lands.
    kept: bool,
}

/// The Goals tab's read (Workflow #455, #463 V3: `GoalView`), of the one account `of` names while
/// that tab shows, on the same terms as the list's. Another account, or none, starts it anew.
/// Workflow #455 RR4b: beside it, the records its reads read last (`GoalsRead::records`), kept
/// through a read whose records moved again as it read them, and the failure of the newest read of
/// them, if it failed.
#[derive(Default)]
struct GoalsSlice {
    of: Option<String>,
    value: Option<GoalsRead>,
    read_at: Option<Instant>,
    error: Option<ClientFailure>,
    asked_at: Option<Instant>,
    records: Option<RecordsLoaded>,
    records_error: Option<ClientFailure>,
    /// #524 509j: the parts `needs` and `lines` its reads read last, each kept through a read in
    /// which it moved again, and why the newest read of either is not there (`GoalBars`).
    needs: Option<NeedsLoaded>,
    lines: Option<LinesLoaded>,
    /// #524 509k: and the part `items` likewise, what names the pools no entry shows.
    items: Option<ItemsLoaded>,
    bars_failed: Option<ClientFailure>,
    /// Shown again from what was kept of the account (`Model::goals_kept`): no read of it has
    /// landed since the tab came back to it, so the tab says it is refreshing and nothing on it
    /// can be pressed.
    kept: bool,
}

/// #524 509k: the pools of `needs` no resource entry of the page shows (`shown`, by entry name),
/// in the order the part gives them, each named in `tongue` by `items`, and how many have no name
/// there, which are left out: never named by their ids. None while either part is not there, or
/// the Runtime has not evaluated since it started, which says nothing of what there is.
fn other_needs(
    needs: Option<&NeedsLoaded>,
    items: Option<&ItemsLoaded>,
    shown: &BTreeMap<String, String>,
    tongue: Tongue,
) -> Option<OtherNeeds> {
    let (needs, items) = (needs?, items?);
    if needs.not_evaluated {
        return None;
    }
    let mut others = OtherNeeds::default();
    for pool_id in &needs.order {
        let Some(need) = needs.pools.get(pool_id) else {
            continue;
        };
        if shown.values().any(|pool| pool == pool_id) {
            continue;
        }
        match items.name_of(need.item.as_deref(), pool_id, tongue) {
            Some(name) => others.rows.push(OtherNeed { name, need: need.clone() }),
            None => others.unnamed.push(pool_id.clone()),
        }
    }
    Some(others)
}

/// What a read's part `needs` or `lines` leaves in `kept` (#524 509j): read, the new one; moved
/// again as it was read, what was there; otherwise nothing, and a failure said.
fn part_landed<T>(kept: &mut Option<T>, part: PartAnswer<T>, failed: &mut Option<ClientFailure>) {
    match part.came {
        Came::Read(loaded) => *kept = Some(loaded),
        Came::Moved => {}
        Came::NotInMemory | Came::Refused { .. } | Came::Unsupported(_) => *kept = None,
        Came::Failed(failure) => {
            *kept = None;
            *failed = Some(failure);
        }
    }
}

/// What a read of the goals said of their records (Workflow #455 RR4b), into `slice`, in owner
/// epoch `epoch`, said on `landed`: records read take the place of those before; a failure, a page
/// not in memory and a Runtime without the read let go of them, so that nothing of them shows, a
/// failure being said with its codes; records that moved again as they were read leave what was
/// read before, its failure too, until the next read.
fn records_landed(
    slice: &mut GoalsSlice,
    records: PartAnswer<RecordsLoaded>,
    epoch: &str,
    landed: &mut GoalsLanded,
) {
    let failed = match records.came {
        Came::Read(loaded) => {
            slice.records = Some(loaded);
            None
        }
        Came::Moved => {
            landed.records_moved = true;
            return;
        }
        Came::NotInMemory | Came::Refused { .. } => {
            slice.records = None;
            None
        }
        Came::Unsupported(code) => {
            slice.records = None;
            landed.records_unsupported = Some((epoch.to_owned(), code));
            None
        }
        Came::Failed(failure) => {
            slice.records = None;
            Some(failure)
        }
    };
    landed.records_news = match (failed, slice.records_error.take()) {
        (Some(failure), Some(before)) if failure == before => {
            slice.records_error = Some(failure);
            News::Nothing
        }
        (Some(failure), _) => {
            slice.records_error = Some(failure.clone());
            News::Failed(failure)
        }
        (None, Some(_)) => News::Recovered,
        (None, None) => News::Nothing,
    };
}

/// Why the left column has no account to show, when no read has left one there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountsNote {
    Nothing,
    /// The Runtime answers, and its configuration has none.
    NoneConfigured,
    /// No Runtime runs, and none was seen this run.
    NotRunning,
    /// The Runtime cannot be read, and none was seen this run.
    Unreachable,
}

/// What this owner epoch's start report came to. It is asked once, and again after a
/// failure while tries are left (`start_report_tries`).
#[derive(Default)]
struct StartSlice {
    read: Option<StartRead>,
    /// One is out.
    asked: bool,
    /// How many of this epoch's failed.
    failures: u8,
    /// A person said they read the notice of the settings it reset.
    acknowledged: bool,
}

/// The task names, as the newest run of the Lab's `packs` left them, and what the daily task
/// list shows of the packages beside them. Why one gave none is in the log.
enum Names {
    NotAsked,
    /// It answered, without warnings.
    Ready { names: NameTable, packs: PackTable },
    /// It did not answer, it answered with warnings, or this run cannot tell how to
    /// run it. No task has a name, which is what the line on the workbench says.
    Unreadable,
}

/// What the last run of `watchdog status` left for the settings page: whether the Runtime
/// is started again when it is gone. It runs as the page is gone to, and at no other time.
enum Autostart {
    NotAsked,
    /// A run is out, under the number of its ask: an answer to another is let go of.
    Asked(u64),
    /// The Runtime started again since: what was read is of before, and is read again when
    /// the page is next gone to.
    LetGo,
    Read(WatchdogRead),
}

pub struct Model {
    link: Link,
    /// As the newest `Status` listed them; none while `link` is not `Online`:
    /// nothing of an earlier answer poses as the present.
    instances: Vec<InstanceLive>,
    global_pause: Option<PauseFact>,
    /// Workflow #526 standby read: what the newest `Status` said of the standbys; while its idle
    /// check was busy each row keeps the one shown before (`standby_state::carry`).
    standby_answer: StandbyAnswer,
    /// #524 509z: where the emulator host program runs and where its next start belongs, as the
    /// newest `Status` said it; none while `link` is not `Online`, or when it said none.
    host: Option<HostDesk>,
    /// Every alias this run has seen, first seen first. Kept across restarts: an
    /// account seen stays on the workbench, in grey, while no Runtime answers.
    seen_aliases: Vec<String>,
    explain: Slice<ExplainRead>,
    /// When the slow thread was last told to read now: no answer can be asked of
    /// it sooner, so a long gap before that says nothing against the explanation.
    explain_asked_at: Option<Instant>,
    config: Slice<ConfigRead>,
    /// #524 509k: the failure of the newest read of the instances' servers, while it failed
    /// (`ConfigRead::servers`), so that the log hears a failure and its end once each.
    servers_failed: Option<ClientFailure>,
    start: StartSlice,
    names: Names,
    /// The picture proportions each game declares, from the same run of `packs` as the
    /// names; none while it did not answer.
    displays: Option<Displays>,
    /// The aliases of the instances the newest `Status` listed, by which the names were last
    /// asked for or found current; none before the first one.
    names_listed: Option<BTreeSet<String>>,
    /// Whether the workbench is not minimized. The slow thread does not read while
    /// it is, so no read is late then.
    shown: bool,
    /// The owner epoch last online. A Runtime that comes back with the same one
    /// has not restarted, so what was read of it stands.
    epoch: Option<String>,
    live_fault: Option<Fault>,
    status_at: Option<Instant>,
    /// The schedule explanation read's, and the thread's.
    slow_fault: Option<Fault>,
    /// The fact snapshot read's. It shares a thread with the explanation and fails on
    /// its own: neither read's success says the other's panic is over.
    config_fault: Option<Fault>,
    /// The daily task list's read's, likewise (UI-3f1), its switches' (UI-3f2), and the goals'
    /// (Workflow #455 T1-C).
    tasks_fault: Option<Fault>,
    packs_fault: Option<Fault>,
    goals_fault: Option<Fault>,
    /// The right column's tab, and its daily task list's read and whether its line of tasks
    /// without a package is open (UI-3f1); its switches' read, and each account's presses of them
    /// (UI-3f2), which a restart lets go of (`super::switch::restarted`); and its goals' read, and
    /// each account's writes of them (Workflow #455 G2), likewise (`super::goals::restarted`).
    right_tab: RightTab,
    tasks: TasksSlice,
    tasks_fold_open: bool,
    packs: PacksSlice,
    switches: Switches,
    /// Each account's daily task list and its switches, and its goals, as last read in this owner
    /// epoch, kept as the right column follows another account, by alias: coming back to one
    /// shows them again at once, said to be refreshing until a read of them lands, instead of
    /// a reading line for the seconds the Runtime takes to answer. Another epoch lets go of them.
    tasks_kept: BTreeMap<String, (TasksSlice, PacksSlice)>,
    goals_kept: BTreeMap<String, GoalsSlice>,
    /// Each account's lifts of held tasks (`super::lift`), which a restart lets go of.
    lifts: Lifts,
    goals: GoalsSlice,
    goal_writes: Writes,
    /// What the records entries' pickers read (Workflow #455 RR4b), for the run.
    goal_picks: Picks,
    /// The lines the log got about codes the cards have no words for: once each.
    told_codes: BTreeSet<String>,
    /// #524 509j: by account, the pools its goal needs name that no resource entry of its Goals
    /// page shows, as the log last heard them.
    needs_unshown: BTreeMap<(String, &'static str), Vec<String>>,
    actions: Actions,
    /// Picked on the top bar, or by `--page` at the start.
    page: Page,
    autostart: Autostart,
    /// How many runs of `watchdog status` were asked for.
    autostart_asks: u64,
    /// Whether the root does without the Lab's entries for agents, as the newest `op status`
    /// said (it runs after `alive`, as the settings page is gone to); `None` before one answered
    /// and after one failed: not known.
    lab_entries: Option<LabEntries>,
    /// #524 510a: who asked the Runtime to shut down, and when, as a watchdog report that came
    /// while it was not running says (`last_shutdown`); none once the link changes, so a report
    /// of an earlier stop never speaks for a later one.
    stopped_by: Option<LastShutdown>,
    /// Which account's picture the right column shows, and what the picture thread found.
    pictures: Pictures,
    /// Each account's operations of its device, and the confirmation asked (UI-3e1-a).
    rescue: Rescue,
    /// Each account's stop of its run, beside them (UI-3e2): kept while no Runtime answers, and
    /// judged again by the next `Status` read online (`stops_reviewed`).
    stops: Stops,
    /// The ledger's committed head as the newest `Status` stated it, while online: where the
    /// picture's lookup starts down from.
    ledger_head: Option<u64>,
    /// Whether the rules panel shows in the picture's place (UI-3e1-b), of whichever account's
    /// picture shows: it stays so across accounts and pages, and shows only while that
    /// account's rescue bar does (`rules_view`).
    rules_open: bool,
    /// The pauses the top bar and the cards offer no resume for, by the settings file: fixed
    /// for the run.
    resume_elsewhere: ResumeElsewhere,
    /// The panel "add an instance" (Workflow #492 C2): whether it shows, what it read, and what a
    /// person picked on it (`super::add`).
    add: AddPanel,
    /// The Settings page's section of this machine's external runners (External runners E2): the
    /// read out, the newest that came, and the runners whose every file shows (`super::runners`).
    runners: RunnersPanel,
    /// Workflow #526 standby: the rules panel's section of the package its application rests by:
    /// the application it shows, the read and the change out, and what each came to
    /// (`super::standby`).
    standby: StandbyPanel,
    /// Settings' phone page. Closing it discards its snapshot and any pending read.
    pub(super) phones: Option<super::phones::Panel>,
    /// #524 509r2: the device whose page the right column shows, its row on the left rail picked:
    /// the picture of the instance using it (`pick_device`) and a tile for each of its instances.
    /// None: the picked instance's own page. A card picked leaves it.
    device_page: Option<String>,
    /// #524 509r2: what the panel's lane read of each account (`super::panel`), and that lane's
    /// fault, as for the others.
    panel: Panel,
    panel_fault: Option<Fault>,
}

/// The panel under the live view (#524 509r2), as `Model::panel_view` leaves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelView {
    Hidden,
    /// `device`: a device's page, a tile for each account; else the rows of its one account.
    Shown { device: bool, accounts: Vec<PanelAccount>, fault: Option<Fault> },
}

/// One account of the panel: its readings, and whether it uses its device now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelAccount {
    pub alias: String,
    pub readings: Readings,
    pub in_use: bool,
}

/// What of an account's device is out from here (`Model::device_busy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceBusy {
    /// An operation of it, from its rescue bar (`rescue`).
    Rescue(DeviceOp),
    /// A switch of its backends from the settings page, out or with its answer lost while no
    /// `Status` has shown it over (`Actions::switching`).
    BackendSwitch,
    /// A refresh of its picture (`refresh`).
    Refresh,
}

/// What a `Status` read changed, for what the event loop does next.
pub struct LiveLanded {
    pub previous: Link,
    /// `link` became `Online`.
    pub connected: bool,
    /// `link` names another owner epoch than the last one online, or the first.
    pub epoch_changed: bool,
    /// The task names are to be read again: let go with that epoch, or, kept meanwhile, since
    /// the instances this read lists are not those of the read they were last asked at.
    pub names_stale: bool,
    /// The thread's fault is over.
    pub fault_cleared: bool,
    /// The alias `--account` named, which no account this read lists has: the first
    /// one's picture shows instead.
    pub unknown_account: Option<String>,
    /// It showed an unconfirmed switch of a device's backends over: the writes are counted
    /// once more, so that the snapshot that judges it is read after this.
    pub switch_over: bool,
}

/// What a schedule explanation read changed, for what the event loop does next.
pub struct ExplainLanded {
    pub news: News<ClientFailure>,
    /// The read's fault is over.
    pub fault_cleared: bool,
}

/// What a task list's read changed, for what the event loop does next.
pub struct TasksLanded {
    pub news: News<ClientFailure>,
    /// The read's fault is over.
    pub fault_cleared: bool,
}

/// What a read of the list's switches changed, for what the event loop does next.
pub struct PacksLanded {
    pub news: News<ClientFailure>,
    /// The read's fault is over.
    pub fault_cleared: bool,
    /// It said that its Runtime has no switches, for the first time in this owner epoch or again,
    /// as a read that asked once more (`Switches::probe`): that epoch, the code that said so, and
    /// whether again. The view is read no more from now.
    pub unsupported: Option<(String, &'static str, bool)>,
    /// It showed the switches of a Runtime that said before, in this owner epoch, that it has none:
    /// that word is let go.
    pub supported: bool,
    /// It named no version of the account's own scope.
    pub unversioned: bool,
}

/// What a read of the goals changed, for what the event loop does next.
pub struct GoalsLanded {
    pub news: News<ClientFailure>,
    /// The read's fault is over.
    pub fault_cleared: bool,
    /// It said that its Runtime has no such read: that owner epoch, and the code that said so.
    /// The goals are read no more until the tab is shown anew.
    pub unsupported: Option<(String, &'static str)>,
    /// It is of the account the tab follows and of the owner epoch online, and it answered.
    pub counted: bool,
    /// Workflow #455 RR4b, of its records: a failure and its end, as of the view; that its Runtime
    /// has no such read (that owner epoch and the code); that they moved again as they were read,
    /// so that what was read before stays.
    pub records_news: News<ClientFailure>,
    pub records_unsupported: Option<(String, &'static str)>,
    pub records_moved: bool,
}

/// What a fact snapshot read changed, for what the event loop does next.
pub struct ConfigLanded {
    pub news: News<ClientFailure>,
    /// Of the performance presets in what it read.
    pub preset: News<PresetProblem>,
    /// The read's fault is over.
    pub fault_cleared: bool,
    /// #524 509k: of the instances' servers read beside it (`ConfigRead::servers`).
    pub servers: News<ClientFailure>,
}

/// What the log gets about a slow read: only a change, so a failure that repeats is
/// one line, and its end another.
pub enum News<F> {
    Nothing,
    Failed(F),
    Recovered,
}

impl Model {
    pub fn new(resume_elsewhere: ResumeElsewhere) -> Self {
        Self {
            link: Link::Unknown,
            instances: Vec::new(),
            global_pause: None,
            standby_answer: StandbyAnswer::NotAsked,
            host: None,
            seen_aliases: Vec::new(),
            explain: Slice::empty(),
            explain_asked_at: None,
            config: Slice::empty(),
            servers_failed: None,
            start: StartSlice::default(),
            names: Names::NotAsked,
            displays: None,
            names_listed: None,
            shown: true,
            epoch: None,
            live_fault: None,
            status_at: None,
            slow_fault: None,
            config_fault: None,
            tasks_fault: None,
            packs_fault: None,
            goals_fault: None,
            right_tab: RightTab::Picture,
            tasks: TasksSlice::default(),
            tasks_fold_open: false,
            packs: PacksSlice::default(),
            switches: Switches::default(),
            tasks_kept: BTreeMap::new(),
            goals_kept: BTreeMap::new(),
            lifts: Lifts::default(),
            goals: GoalsSlice::default(),
            goal_writes: Writes::default(),
            goal_picks: Picks::default(),
            told_codes: BTreeSet::new(),
            needs_unshown: BTreeMap::new(),
            actions: Actions::default(),
            page: Page::Main,
            autostart: Autostart::NotAsked,
            autostart_asks: 0,
            lab_entries: None,
            stopped_by: None,
            pictures: Pictures::default(),
            rescue: Rescue::default(),
            stops: Stops::default(),
            ledger_head: None,
            rules_open: false,
            resume_elsewhere,
            add: AddPanel::default(),
            runners: RunnersPanel::default(),
            standby: StandbyPanel::default(),
            phones: None,
            device_page: None,
            panel: Panel::default(),
            panel_fault: None,
        }
    }

    pub fn link(&self) -> &Link {
        &self.link
    }

    /// The owner epoch online, as the wire spells it.
    pub fn online_epoch(&self) -> Option<&str> {
        match &self.link {
            Link::Online { epoch, .. } => Some(epoch.as_str()),
            Link::Unknown
            | Link::Absent(_)
            | Link::NoAnswer(_)
            | Link::Trouble(_)
            | Link::NotThisRoot
            | Link::ThreadFailed => None,
        }
    }

    /// The page shown, or to be shown once the window is up.
    pub fn page(&self) -> Page {
        self.page
    }

    /// A confirmation asked on the page left goes with it (`rescue`), and so do the rules panel's
    /// form and confirmation (`Actions::rules_reset`), and the panel itself closes: back on the
    /// main page it is shut, so "auto rules" opens it at the first press, not the second.
    pub fn set_page(&mut self, page: Page) {
        if self.page != page {
            self.rescue.unconfirm();
            self.actions.rules_reset();
            self.rules_open = false;
        }
        self.page = page;
    }

    /// The top bar's writes as they stand.
    pub fn actions_view(&self) -> ActionsView {
        actions::view(
            &self.link,
            self.global_pause.as_ref(),
            &self.instances,
            &self.actions,
            self.config.value.as_ref(),
            self.config_failed(),
            &self.resume_elsewhere,
        )
    }

    /// The top bar's performance preset.
    /// #524 509z: where the emulator host program runs and where its next start belongs, of the
    /// newest `Status`; none while no Runtime answers, or when it says none.
    pub fn host_desk(&self) -> Option<&HostDesk> {
        self.host.as_ref()
    }

    pub fn preset_view(&self) -> PresetView {
        actions::preset_view(
            &self.link,
            self.config.value.as_ref(),
            self.config_failed(),
            &self.actions,
        )
    }

    /// The settings page's rows of the Runtime's settings, and its field of the one it changes;
    /// each device's group of its backends by what else of the device is out (`device_busy`).
    pub fn settings_view(&self) -> SettingsView {
        let read = self.config.value.as_ref();
        let busy = |alias: &str| self.device_busy(alias);
        let failed = self.config_failed();
        settings::view(&self.link, read, failed, &self.instances, &self.actions, &busy)
    }

    /// What this owner epoch's start report says of the settings.
    pub fn start_view(&self) -> StartView {
        let start = &self.start;
        let gave_up = start.failures >= acui_model::tuning::get().start_report_tries();
        let read = start.read.as_ref();
        settings::start_view(&self.link, read, gave_up, start.acknowledged, &self.instances)
    }

    /// Whether the start report is to be asked for now: online, and none of this epoch read
    /// or out, with tries left.
    pub fn start_due(&self) -> bool {
        matches!(self.link, Link::Online { .. })
            && self.start.read.is_none()
            && !self.start.asked
            && self.start.failures < acui_model::tuning::get().start_report_tries()
    }

    pub fn start_asked(&mut self) {
        self.start.asked = true;
    }

    /// A start report read: whether it counts, which one of another epoch does not (the epoch
    /// it is of asks its own when `Status` sees it).
    pub fn apply_start(&mut self, read: StartRead) -> bool {
        if self.epoch.as_deref() != Some(read.epoch.as_str()) {
            return false;
        }
        self.start.asked = false;
        self.start.read = Some(read);
        true
    }

    /// The start report asked for failed: how many of this epoch's tries are gone. A failure
    /// names no epoch, so one of a read out across a restart counts for the new epoch.
    pub fn start_failed(&mut self) -> u8 {
        self.start.asked = false;
        self.start.failures = self.start.failures.saturating_add(1);
        self.start.failures
    }

    /// The notice of the settings this start reset was read: it goes, for this epoch.
    pub fn start_acknowledged(&mut self) {
        self.start.acknowledged = true;
    }

    /// What the settings page says of the Runtime being started again when it is gone.
    pub fn autostart_view(&self) -> AutostartView {
        match &self.autostart {
            Autostart::NotAsked | Autostart::Asked(_) => AutostartView::Reading,
            Autostart::LetGo => AutostartView::LetGo,
            Autostart::Read(read) => settings::autostart_of(read),
        }
    }

    /// #524 510a: who asked the Runtime to shut down, and when, while it is not running and a
    /// report read since it went says so.
    pub fn stopped_by(&self) -> Option<&LastShutdown> {
        match self.link {
            Link::Absent(_) => self.stopped_by.as_ref(),
            _ => None,
        }
    }

    /// #524 510a: the link changed: what a report said of an earlier stop goes.
    pub fn forget_stopped_by(&mut self) {
        self.stopped_by = None;
    }

    /// What the newest `op status` said of the Lab's entries for agents; `None` when it failed.
    pub fn apply_lab_entries(&mut self, entries: Option<LabEntries>) {
        self.lab_entries = entries;
    }

    /// Whether the root does without the Lab's entries for agents; `None`: not known.
    pub fn lab_entries(&self) -> Option<LabEntries> {
        self.lab_entries
    }

    /// Whether a run of `watchdog status` may be asked for, the settings page being gone to:
    /// not while one is out, whose answer is on its way.
    pub fn autostart_due(&self) -> bool {
        !matches!(self.autostart, Autostart::Asked(_))
    }

    /// A run of it was asked for: the number of the ask.
    pub fn autostart_asked(&mut self) -> u64 {
        self.autostart_asks += 1;
        self.autostart = Autostart::Asked(self.autostart_asks);
        self.autostart_asks
    }

    /// The run asked for under `ask` is over: whether it counts, which it does only while it is
    /// the one out.
    pub fn apply_autostart(&mut self, ask: u64, read: WatchdogRead) -> bool {
        if !matches!(self.autostart, Autostart::Asked(out) if out == ask) {
            return false;
        }
        // #524 510a: what it says of who stopped the Runtime counts only while it is down.
        if let (WatchdogRead::Report(report), Link::Absent(_)) = (&read, &self.link) {
            self.stopped_by = report.last_shutdown.clone();
        }
        self.autostart = Autostart::Read(read);
        true
    }

    /// Whether the fact snapshot reads since the last that came failed. A thread that does
    /// not read counts as a read that failed, as it does for the schedule (`schedule`).
    fn config_failed(&self) -> bool {
        self.config.error.is_some()
            || self.config_fault.is_some()
            || matches!(self.slow_fault, Some(Fault::NoThread(_)))
    }

    /// The newest fact snapshot of this owner epoch.
    pub fn config_read(&self) -> Option<&ConfigRead> {
        self.config.value.as_ref()
    }

    /// Match both parts of the application identity; an alias may have been reused.
    pub(super) fn phone_instance(&self, alias: &str, id: &str) -> Option<&InstanceLive> {
        self.instances.iter().find(|item| item.alias == alias && item.instance_id == id)
    }

    /// Workflow #526 standby read: what the newest `Status` said of the standbys, while it is of a
    /// Runtime online and no older than `status_fresh_seconds` of the settings file, and while the
    /// window shows; `None` then and while it did not ask them.
    pub(super) fn standby_answer(&self) -> Option<StandbyAnswer> {
        let fresh = self.shown
            && self.online_epoch().is_some()
            && self.status_at.and_then(|at| Instant::now().checked_duration_since(at))
                .is_some_and(|age| age < acui_model::tuning::get().status_fresh());
        (fresh && self.standby_answer != StandbyAnswer::NotAsked).then_some(self.standby_answer)
    }

    /// Whether every application's scheduling is paused, as the newest `Status` said.
    pub(super) fn all_paused(&self) -> bool {
        self.global_pause.is_some()
    }

    pub(super) fn phone_status_current(&self) -> bool {
        self.shown && !self.config_failed() && self.rules_config().is_some()
            && self.status_at.and_then(|at| Instant::now().checked_duration_since(at))
                .is_some_and(|age| age < acui_model::tuning::get().status_fresh())
    }

    pub(super) fn phone_source(&self) -> Option<ScanSource> {
        let Link::Online { pid, epoch } = &self.link else { return None };
        if !self.phone_status_current() {
            return None;
        }
        let config = self.rules_config()?;
        let instances = self.instances.iter().map(|i| {
            let drives = config.drives(&i.instance_id).ok()?;
            Some((i.instance_id.clone(), i.alias.clone(), drives))
        }).collect::<Option<Vec<_>>>()?;
        Some(ScanSource {
            owner: acui_source::RuntimeFacts { pid: *pid, owner_epoch: epoch.clone() },
            instances,
            groups: config.device_groups.clone(),
            version: config.version,
        })
    }

    /// Drop the display proof only; a stale countdown never changes a pause or
    /// who is allowed to resume it.
    pub(super) fn clear_takeovers(&mut self) -> bool {
        let mut changed = false;
        for instance in &mut self.instances {
            changed |= instance.takeover.take().is_some();
        }
        changed
    }

    /// Repaint once more when the last projection ages out. A stalled reader
    /// cannot keep a holder on screen beyond `status_fresh_seconds` of the settings
    /// file (`acui_model::tuning`), two normal status intervals unless it says otherwise.
    pub(super) fn tick_takeovers(&mut self) -> bool {
        if !self.instances.iter().any(|instance| instance.takeover.is_some()) {
            return false;
        }
        if !self.shown || self.live_fault.is_some()
            || self.status_at.is_none_or(|at| at.elapsed() >= acui_model::tuning::get().status_fresh())
        {
            self.clear_takeovers();
        }
        true
    }

    /// Every scheduling pause the newest `Status` shows, the global one without an alias and each
    /// instance's by its alias, with its reason; none while it is not online. What the panel "add
    /// an instance" is told of the Runtime's pauses (Workflow #492, `super::add`).
    pub fn pauses_seen(&self) -> Vec<SeenPause> {
        let global = self
            .global_pause
            .iter()
            .map(|pause| SeenPause { alias: None, reason: pause.reason.clone() });
        let instances = self.instances.iter().filter_map(|instance| {
            let pause = instance.pause.as_ref()?;
            Some(SeenPause { alias: Some(instance.alias.clone()), reason: pause.reason.clone() })
        });
        global.chain(instances).collect()
    }

    /// Every application the newest `Status` lists, and every pause it shows (`pauses_seen`); none
    /// while it is not online. What a release of the applications an add holds is told (Workflow
    /// #492 E2, `super::add`).
    pub fn status_seen(&self) -> SeenStatus {
        SeenStatus {
            listed: self.instances.iter().map(|instance| instance.alias.clone()).collect(),
            pauses: self.pauses_seen(),
        }
    }

    pub fn add_panel(&self) -> &AddPanel {
        &self.add
    }

    pub fn add_panel_mut(&mut self) -> &mut AddPanel {
        &mut self.add
    }

    pub fn runners_panel(&self) -> &RunnersPanel {
        &self.runners
    }

    pub fn runners_panel_mut(&mut self) -> &mut RunnersPanel {
        &mut self.runners
    }

    pub fn standby_panel(&self) -> &StandbyPanel {
        &self.standby
    }

    pub fn standby_panel_mut(&mut self) -> &mut StandbyPanel {
        &mut self.standby
    }

    /// The settings' version a write is based on: of the newest snapshot, or of a write's
    /// answer since. Never a refusal's, which comes without the values.
    pub fn config_version(&self) -> Option<u64> {
        self.config.value.as_ref().and_then(|read| read.version)
    }

    /// A change of settings answered with this version.
    pub fn config_applied(&mut self, version: u64) {
        if let Some(read) = &mut self.config.value {
            if read.version != Some(version) {
                if let Some(phones) = &mut self.phones {
                    phones.expire_read();
                }
            }
            read.version = Some(version);
        }
    }

    pub fn actions_mut(&mut self) -> &mut Actions {
        &mut self.actions
    }

    pub fn faults(&self) -> impl Iterator<Item = &Fault> {
        self.live_fault
            .iter()
            .chain(self.slow_fault.iter())
            .chain(self.config_fault.iter())
            .chain(self.tasks_fault.iter())
            .chain(self.packs_fault.iter())
            .chain(self.goals_fault.iter())
    }

    pub fn accounts_note(&self) -> AccountsNote {
        let unseen = self.seen_aliases.is_empty();
        match &self.link {
            // Nothing of that Runtime is read: the lamp and the red words at the top say why.
            Link::Unknown | Link::NotThisRoot => AccountsNote::Nothing,
            Link::Online { .. } if self.instances.is_empty() => AccountsNote::NoneConfigured,
            Link::Online { .. } => AccountsNote::Nothing,
            Link::Absent(_) if unseen => AccountsNote::NotRunning,
            Link::NoAnswer(_) | Link::Trouble(_) | Link::ThreadFailed if unseen => {
                AccountsNote::Unreachable
            }
            Link::Absent(_) | Link::NoAnswer(_) | Link::Trouble(_) | Link::ThreadFailed => {
                AccountsNote::Nothing
            }
        }
    }

    /// The accounts of the left column: as `Status` listed them while the Runtime
    /// answers; otherwise every alias seen this run, with nothing an earlier answer
    /// said of it. The one whose picture shows is marked.
    pub fn cards(&self, now: Instant) -> Vec<CardView> {
        let picked = self.picture_account();
        match Down::of(&self.link) {
            None => {
                let schedule = self.schedule(now);
                // #524 509k: the server the configuration binds it to, by alias, as read.
                let servers =
                    self.config.value.as_ref().and_then(|read| read.servers.as_ref().ok());
                let global = self.global_pause.as_ref();
                self.instances
                    .iter()
                    .map(|instance| {
                        let server = servers
                            .and_then(|servers| servers.get(&instance.alias))
                            .map(String::as_str);
                        // #524 509r2: on a device's page, its row is the one marked.
                        let selected = picked == Some(instance.alias.as_str())
                            && self.device_page.is_none();
                        let elsewhere = &self.resume_elsewhere;
                        let account = actions::account_view(
                            instance,
                            &self.actions,
                            elsewhere,
                            global.is_some(),
                        );
                        card::card_view(
                            instance, server, global, schedule, selected, elsewhere, account,
                        )
                    })
                    .collect()
            }
            Some(down) => self
                .seen_aliases
                .iter()
                .map(|alias| {
                    let account = actions::account_down_view(alias, &self.actions);
                    card::down_view(alias, down, picked == Some(alias.as_str()), account)
                })
                .collect(),
        }
    }

    /// The left rail (#524 509d): the cards `cards` makes, the accounts of a device group of
    /// several under their device's row, at the place of its first member
    /// ([`groups::places`]). Until a configuration answers on this connection the
    /// cards stand alone: no device row from a previous connection is selectable.
    pub fn rail(&self, now: Instant) -> Vec<RailItem> {
        let cards = self.cards(now);
        let named = match self.rules_config() {
            Some(read) if !self.config_failed() && cards.len() == self.instances.len() => {
                &read.device_groups
            }
            _ => {
                return cards
                    .into_iter()
                    .map(|view| RailItem::Card { view, member: false })
                    .collect();
            }
        };
        let items: Vec<(usize, Option<String>)> = self
            .instances
            .iter()
            .enumerate()
            .map(|(index, instance)| (index, named.get(&instance.instance_id).cloned()))
            .collect();
        let mut cards: Vec<Option<CardView>> = cards.into_iter().map(Some).collect();
        let mut rail = Vec::new();
        for place in groups::places(&items) {
            match place {
                Place::Alone(index) => {
                    if let Some(view) = cards[index].take() {
                        rail.push(RailItem::Card { view, member: false });
                    }
                }
                Place::Device { name, members } => {
                    let pairs: Vec<(&InstanceLive, &CardView)> = members
                        .iter()
                        .filter_map(|&index| {
                            Some((self.instances.get(index)?, cards.get(index)?.as_ref()?))
                        })
                        .collect();
                    let device = card::device_view(&name, &pairs, &self.resume_elsewhere);
                    rail.push(RailItem::Device(device));
                    for index in members {
                        if let Some(view) = cards[index].take() {
                            rail.push(RailItem::Card { view, member: true });
                        }
                    }
                }
            }
        }
        rail
    }

    /// The accounts of the newest `Status` whose entry names the device group `name`, in its
    /// order: whom a device row's own button sends for.
    pub fn device_members(&self, name: &str) -> Vec<String> {
        let Some(read) = self.config.value.as_ref() else {
            return Vec::new();
        };
        self.instances
            .iter()
            .filter(|instance| {
                read.device_groups.get(&instance.instance_id).map(String::as_str) == Some(name)
            })
            .map(|instance| instance.alias.clone())
            .collect()
    }

    /// The own button of the card of `alias` now: none while no `Status` answers, or while the
    /// newest does not list it.
    pub fn account_entry(&self, alias: &str) -> Option<AccountEntry> {
        if !matches!(self.link, Link::Online { .. }) {
            return None;
        }
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        let global = self.global_pause.is_some();
        Some(actions::account_view(instance, &self.actions, &self.resume_elsewhere, global).entry)
    }

    /// The account whose picture the right column shows, of the cards `cards` lists:
    /// the one picked while it is among them, else the first; none while there is none.
    pub fn picture_account(&self) -> Option<&str> {
        let aliases: Vec<&str> = match Down::of(&self.link) {
            None => self.instances.iter().map(|instance| instance.alias.as_str()).collect(),
            Some(_) => self.seen_aliases.iter().map(String::as_str).collect(),
        };
        self.pictures.account(&aliases)
    }

    /// `--account`, before the window is up: that account's picture shows once a `Status`
    /// lists it.
    pub fn name_account(&mut self, alias: String) {
        self.pictures.name(alias);
    }

    /// An account picked on its card: whether that changed whose picture shows. A confirmation
    /// asked goes when it did (`rescue`), and so do the rules panel's form and confirmation; the
    /// panel itself stays open or closed.
    pub fn pick_account(&mut self, alias: &str) -> bool {
        // A press left over from a removed card is not a pick of the first remaining card.
        let key = self.instances.iter().find(|i| i.alias == alias).map(|i| i.key);
        if self.online_epoch().is_some() && key.is_none() {
            return false;
        }
        let before = self.picture_account().map(str::to_owned);
        self.pictures.pick(alias, key);
        let changed = self.picture_account() != before.as_deref();
        if changed {
            self.rescue.unconfirm();
            self.actions.rules_reset();
        }
        // #524 509r2: an instance's card leaves its device's page, its picture the same or not.
        self.device_page.take().is_some() || changed
    }

    /// #524 509r2: the row of the device `name` picked on the left rail: the right column shows
    /// its page, the live view under its own tab with the picture of the instance using the device
    /// now (the first the newest `Status` names an activity of, as its row says), else of its
    /// first, and under it a tile for each of its instances. A click left over from an older
    /// list cannot open a device that is no longer shared or whose membership is incomplete.
    pub fn pick_device(&mut self, name: &str) -> bool {
        let Some(read) = self.rules_config().filter(|_| !self.config_failed()) else {
            return false;
        };
        let members = self.device_members(name);
        let named = read.device_groups.values().filter(|group| group.as_str() == name).count();
        if members.len() < 2 || members.len() != named {
            return false;
        }
        let busy = members.iter().find(|alias| {
            self.instances.iter().any(|instance| {
                instance.alias == **alias && instance.activity.is_some()
            })
        });
        let Some(shown) = busy.or(members.first()).cloned() else {
            return false;
        };
        let changed = self.pick_account(&shown);
        self.pictures.forget_pick();
        let tab = self.pick_tab(RightTab::Picture);
        let was = self.device_page.replace(name.to_owned());
        changed || tab || was.as_deref() != Some(name)
    }

    /// The device whose page the right column shows (#524 509r2).
    pub fn device_page(&self) -> Option<&str> {
        self.device_page.as_deref()
    }

    /// The last configuration may still be useful for display after a brief disconnect.
    /// Opening a device or editing rules needs a read since the connection came back.
    fn rules_config(&self) -> Option<&ConfigRead> {
        let epoch = self.online_epoch()?;
        self.config_read().filter(|read| {
            self.live_fault.is_none() && self.config.read_at.is_some() && read.epoch == epoch
        })
    }

    /// Check before replacing Status or the configuration. Pictures can fall back to the
    /// first alias, but an open device page and an unfinished edit must never follow it.
    /// A group keeps its identity only while all its ids and aliases still match.
    fn keeps_focus(&self, next: &[InstanceLive], config: Option<&ConfigRead>) -> bool {
        if self.device_page.is_none() && !self.rules_open {
            return true;
        }
        let Some(alias) = self.picture_account() else {
            return false;
        };
        fn identities(items: &[InstanceLive]) -> impl Iterator<Item = (&str, &str)> + Clone {
            items.iter().map(|item| (item.instance_id.as_str(), item.alias.as_str()))
        }
        groups::keeps_focus(
            alias,
            self.device_page(),
            identities(&self.instances),
            identities(next),
            self.rules_config().map(|read| &read.device_groups),
            config.map(|read| &read.device_groups),
        )
    }

    /// No replacement member is selected here. Keep any write already out on its ticket.
    fn withdraw_focus(&mut self) {
        if self.device_page.take().is_some() || self.rules_open {
            self.rescue.unconfirm();
            self.rules_open = false;
            self.actions.rules_follow(None);
        }
    }

    /// Whether the newest `Status` names an activity of the account whose picture shows: it uses
    /// its device now (#524 509r2).
    pub fn picture_in_use(&self) -> bool {
        let Some(alias) = self.picture_account() else {
            return false;
        };
        self.instances.iter().any(|instance| instance.alias == alias && instance.activity.is_some())
    }

    /// #524 509r2: the accounts whose resource readings the panel's lane is to read now, if any:
    /// while the live view shows, online, the instances of the device whose page shows, or the one
    /// whose picture shows, while the newest `Status` lists it.
    pub fn panel_wanted(&self) -> Option<Vec<String>> {
        if !self.picture_tab_shows() {
            return None;
        }
        self.online_epoch()?;
        if let Some(name) = &self.device_page {
            let members = self.device_members(name);
            return (!members.is_empty()).then_some(members);
        }
        let alias = self.picture_account()?;
        self.instances.iter().any(|instance| instance.alias == alias).then(|| vec![alias.to_owned()])
    }

    /// What one read of the panel's lane came to (#524 509r2): its fault is over.
    pub fn panel_landed(&mut self, reads: Vec<(String, Result<PanelRead, ClientFailure>)>) {
        self.panel_fault = None;
        for (alias, read) in reads {
            self.panel.landed(&alias, read);
        }
    }

    /// The panel under the live view (#524 509r2): nothing while it is not read, or the readings
    /// of each account it reads, with its fault while its lane has one.
    pub fn panel_view(&self, language: Language) -> PanelView {
        let Some(aliases) = self.panel_wanted() else {
            return PanelView::Hidden;
        };
        let accounts = aliases
            .into_iter()
            .map(|alias| {
                let readings = self.panel.readings(&alias, language);
                let in_use = self
                    .instances
                    .iter()
                    .any(|instance| instance.alias == alias && instance.activity.is_some());
                PanelAccount { alias, readings, in_use }
            })
            .collect();
        PanelView::Shown {
            device: self.device_page.is_some(),
            accounts,
            fault: self.panel_fault.clone(),
        }
    }

    /// The right column's tab (UI-3f1).
    pub fn right_tab(&self) -> RightTab {
        self.right_tab
    }

    /// A tab picked: whether that changed which shows. A confirmation asked under the live view
    /// goes with it, as with the page (`set_page`), and so do the rules panel's form and
    /// confirmation; the panel itself stays open or closed.
    pub fn pick_tab(&mut self, tab: RightTab) -> bool {
        if self.right_tab == tab {
            return false;
        }
        // #524 509r2: a device's page has only the live view; another tab is its instance's.
        if tab != RightTab::Picture {
            self.device_page = None;
        }
        self.right_tab = tab;
        self.rescue.unconfirm();
        self.actions.rules_reset();
        true
    }

    /// The main page shows its live view, in a window not minimized.
    fn picture_tab_shows(&self) -> bool {
        self.page == Page::Main && self.shown && self.right_tab == RightTab::Picture
    }

    /// The account whose daily task list the slow thread is to read now (UI-3f1), if any: the one
    /// whose picture the right column names, on the main page of a window not minimized under the
    /// list's tab, while the Runtime answers and lists it.
    pub fn tasks_wanted(&self) -> Option<String> {
        if self.page != Page::Main || !self.shown || self.right_tab != RightTab::Tasks {
            return None;
        }
        self.online_epoch()?;
        let alias = self.picture_account()?;
        self.instances.iter().any(|instance| instance.alias == alias).then(|| alias.to_owned())
    }

    /// Whether the list's switches are read beside it (UI-3f2): online, but for an owner epoch whose
    /// Runtime said it has none, while no read asks it once more (`packs_probe`).
    pub fn packs_wanted(&self) -> bool {
        self.online_epoch().is_some_and(|epoch| !self.switches.unsupported(epoch))
    }

    /// The list is shown anew at `now`, its tab opened or another account's: whether its switches
    /// are read once more, the Runtime online having said a while ago that it has none
    /// (`Switches::probe`).
    pub fn packs_probe(&mut self, now: Instant) -> bool {
        let Some(epoch) = self.online_epoch().map(str::to_owned) else {
            return false;
        };
        self.switches.probe(&epoch, now)
    }

    /// The slow thread is told to read the list of `wanted` from now on, or none: whether that
    /// changed. A change lets go of all that was read, its switches' too, so the list says it is
    /// reading until an answer of that account comes, and closes its line of tasks without a
    /// package. What each press of a switch came to is not let go by the list hidden and shown
    /// again, only by its showing another account than it last did (`Switches::follow`).
    pub fn tasks_follow(&mut self, wanted: Option<&str>) -> bool {
        if self.tasks.of.as_deref() == wanted {
            return false;
        }
        // What was read of the account left is kept, while it is of this owner epoch and read;
        // what was kept of the account come back to is shown again, said to be refreshing.
        let epoch = self.online_epoch().map(str::to_owned);
        let of_epoch = |read_epoch: &str| epoch.as_deref() == Some(read_epoch);
        let left = (mem::take(&mut self.tasks), mem::take(&mut self.packs));
        if let Some(of) = left.0.of.clone() {
            if left.0.error.is_none() && left.0.value.as_ref().is_some_and(|read| of_epoch(read.epoch.as_str())) {
                self.tasks_kept.insert(of, left);
            }
        }
        let kept = wanted
            .and_then(|alias| self.tasks_kept.remove(alias))
            .filter(|(tasks, _)| tasks.value.as_ref().is_some_and(|read| of_epoch(read.epoch.as_str())));
        let (tasks, packs) = match kept {
            Some((tasks, packs)) => {
                let tasks = TasksSlice { kept: true, asked_at: None, ..tasks };
                let packs = match packs.value.as_ref() {
                    Some(read) if packs.error.is_none() && of_epoch(read.epoch.as_str()) => {
                        PacksSlice { kept: true, asked_at: None, ..packs }
                    }
                    _ => PacksSlice { of: wanted.map(str::to_owned), ..PacksSlice::default() },
                };
                (tasks, packs)
            }
            None => (
                TasksSlice { of: wanted.map(str::to_owned), ..TasksSlice::default() },
                PacksSlice { of: wanted.map(str::to_owned), ..PacksSlice::default() },
            ),
        };
        self.tasks = tasks;
        self.packs = packs;
        self.tasks_fold_open = false;
        self.switches.follow(wanted);
        self.lifts.follow(wanted);
        true
    }

    /// The slow thread was told to read the list now.
    pub fn tasks_asked(&mut self, now: Instant) {
        self.tasks.asked_at = Some(now);
    }

    /// The slow thread was told to read its switches now.
    pub fn packs_asked(&mut self, now: Instant) {
        self.packs.asked_at = Some(now);
    }

    /// The list's line of tasks without a package opened, or closed.
    pub fn tasks_fold_toggled(&mut self) {
        self.tasks_fold_open = !self.tasks_fold_open;
    }

    /// One read of the list of `alias`, held to the account it follows and the owner epoch
    /// online, as `Slice::take` holds a read to the epoch: one of another account, or of none,
    /// says nothing, and one of another epoch neither.
    pub fn apply_tasks(
        &mut self,
        alias: &str,
        read: Result<TasksRead, ClientFailure>,
        now: Instant,
    ) -> TasksLanded {
        let fault_cleared = self.tasks_fault.take().is_some();
        let Link::Online { epoch, .. } = &self.link else {
            return TasksLanded { news: News::Nothing, fault_cleared };
        };
        let slice = &mut self.tasks;
        if slice.of.as_deref() != Some(alias) {
            return TasksLanded { news: News::Nothing, fault_cleared };
        }
        let news = match read {
            Ok(read) if read.epoch != *epoch || read.alias != alias => News::Nothing,
            Ok(read) => {
                let recovered = slice.error.take().is_some();
                slice.value = Some(read);
                slice.read_at = Some(now);
                slice.kept = false;
                if recovered {
                    News::Recovered
                } else {
                    News::Nothing
                }
            }
            Err(failure) if slice.error.as_ref() == Some(&failure) => News::Nothing,
            Err(failure) => {
                slice.error = Some(failure.clone());
                News::Failed(failure)
            }
        };
        TasksLanded { news, fault_cleared }
    }

    /// Nothing new of the list for too long, while the window shows: what was read is not what
    /// the schedule says now.
    fn tasks_late(&self, now: Instant) -> bool {
        let since = self.tasks.read_at.max(self.tasks.asked_at);
        self.shown
            && since.is_some_and(|since| now.saturating_duration_since(since) > acui_model::tuning::get().explain_too_old())
    }

    /// One read of the switches of `alias` (UI-3f2), held to the account the list follows and the
    /// owner epoch online as a read of the list is. One that counts is the read a press's answer
    /// waited for (`Switches::read`); one that says its Runtime has none keeps that for its epoch
    /// (`Switches::view_unsupported`), and one that shows the switches lets go of having said so
    /// (`Switches::view_supported`).
    pub fn apply_packs(
        &mut self,
        alias: &str,
        read: Result<PacksRead, ClientFailure>,
        now: Instant,
    ) -> PacksLanded {
        let fault_cleared = self.packs_fault.take().is_some();
        let mut landed = PacksLanded {
            news: News::Nothing,
            fault_cleared,
            unsupported: None,
            supported: false,
            unversioned: false,
        };
        let Link::Online { epoch, .. } = &self.link else {
            return landed;
        };
        let slice = &mut self.packs;
        if slice.of.as_deref() != Some(alias) {
            return landed;
        }
        let news = match read {
            Ok(read) if read.epoch != *epoch || read.alias != alias => News::Nothing,
            Ok(read) => {
                match &read.answer {
                    PacksAnswer::Unsupported { code } => {
                        if let Some(again) = self.switches.view_unsupported(epoch, now) {
                            landed.unsupported = Some((epoch.clone(), *code, again));
                        }
                    }
                    PacksAnswer::Read(states) => {
                        landed.unversioned = states.version.is_none();
                        landed.supported = self.switches.view_supported(epoch);
                    }
                }
                self.switches.read(alias);
                let recovered = slice.error.take().is_some();
                slice.kept = false;
                slice.value = Some(read);
                slice.read_at = Some(now);
                if recovered {
                    News::Recovered
                } else {
                    News::Nothing
                }
            }
            Err(failure) if slice.error.as_ref() == Some(&failure) => News::Nothing,
            Err(failure) => {
                slice.error = Some(failure.clone());
                News::Failed(failure)
            }
        };
        landed.news = news;
        landed
    }

    /// Nothing new of the switches for too long, while the window shows: what was read is not
    /// what holds now.
    fn packs_late(&self, now: Instant) -> bool {
        let since = self.packs.read_at.max(self.packs.asked_at);
        self.shown
            && since.is_some_and(|since| now.saturating_duration_since(since) > acui_model::tuning::get().packs_too_old())
    }

    /// What the reads leave of the switches of `alias`, whose list shows, at `now`: none while no
    /// answer of this account and epoch has come, nor after a failure, a panic or a thread gone, or
    /// for too long; none in an owner epoch whose Runtime has none; else the answer, each switch
    /// off while a press of the account is out or its answer waits for a read
    /// (`Switches::busy`), and what each press came to.
    fn switches_now(&self, alias: &str, now: Instant) -> SwitchesNow<'_> {
        if self.online_epoch().is_some_and(|epoch| self.switches.unsupported(epoch)) {
            return SwitchesNow::Unsupported;
        }
        let thread_gone = matches!(self.slow_fault, Some(Fault::NoThread(_)));
        if self.packs_fault.is_some() || thread_gone || self.packs_late(now) {
            return SwitchesNow::Unreadable;
        }
        let ours = self.packs.of.as_deref() == Some(alias);
        match (&self.packs.error, &self.packs.value) {
            (Some(_), _) if ours => SwitchesNow::Unreadable,
            (None, Some(read)) if ours => match &read.answer {
                PacksAnswer::Unsupported { .. } => SwitchesNow::Unsupported,
                PacksAnswer::Read(states) if states.version.is_none() => SwitchesNow::Unreadable,
                PacksAnswer::Read(states) => SwitchesNow::Read {
                    states,
                    enabled: !self.switches.busy(alias) && !self.packs.kept,
                    said: self.switches.said(alias),
                },
            },
            _ => SwitchesNow::Reading,
        }
    }

    /// What a press of the switch of `package` to `on` would write now (UI-3f2), on the list of
    /// the account it shows, while it shows: none but while the switches drawn can be pressed
    /// (`switches_now`) and the press writes something (`pack::switch`), with the version of the
    /// account's own scope they were read at.
    fn switch_target(
        &self,
        package: &str,
        on: bool,
        now: Instant,
    ) -> Option<(String, SwitchTarget)> {
        let alias = self.tasks_wanted()?;
        let epoch = self.online_epoch()?.to_owned();
        let SwitchesNow::Read { states, enabled: true, .. } = self.switches_now(&alias, now) else {
            return None;
        };
        let expected = states.version?;
        let state = states.packages.iter().find(|state| state.package_id == package)?;
        let change = pack::switch(state, on)?;
        let target = SwitchTarget { package: package.to_owned(), change, expected, epoch };
        Some((alias, target))
    }

    /// The switch of `package` pressed to `on`: the account and the request to send, none when it
    /// cannot be pressed now (`switch_target`) or one of the account is out.
    pub fn switch_pressed(&mut self, package: &str, on: bool) -> Option<(String, Request)> {
        let (alias, target) = self.switch_target(package, on, Instant::now())?;
        let request = self.switches.press(&alias, target)?;
        Some((alias, request))
    }

    pub fn switches_mut(&mut self) -> &mut Switches {
        &mut self.switches
    }

    /// "Release (Checked)" of `package` held, on the list of the account it shows, while it shows:
    /// the account and the request to send; none when the newest read of its list holds no task of
    /// that package paused, or a press of the account is out (`Lifts::press`).
    pub fn lift_pressed(&mut self, package: &str) -> Option<(String, LiftRequest)> {
        // A list kept from before is not pressed on until a read of it lands.
        if self.tasks.kept {
            return None;
        }
        let alias = self.tasks_wanted()?;
        let epoch = self.online_epoch()?.to_owned();
        let tasks = self.held_tasks(&alias, package);
        let request = self.lifts.press(&alias, package, tasks, epoch)?;
        Some((alias, request))
    }

    /// The tasks of `package` the newest read of `alias`'s list says a failure holds paused, in the
    /// Runtime's order, by the names' table of the newest `packs` answer. Runtime 0.12.198: where
    /// that read holds the Runtime's own list of held tasks (`runtime-client` 45), the tasks of it the
    /// catalog in use still has, by the same table as the list's rows (`tasks::package_of`, none
    /// without one); a held task whose package is not known, alone, by its key
    /// (`lift::paused_task_of_key`).
    fn held_tasks(&self, alias: &str, package: &str) -> Vec<String> {
        if self.tasks.of.as_deref() != Some(alias) || self.tasks.error.is_some() {
            return Vec::new();
        }
        let packs = match &self.names {
            Names::Ready { packs, .. } => Some(packs),
            Names::NotAsked | Names::Unreadable => None,
        };
        if let Some(paused) = self.tasks.value.as_ref().and_then(|read| read.paused.as_ref()) {
            let held = acui_source::workbench::lift::held_tasks(paused, |task| {
                tasks::package_of(packs, task).map(str::to_owned)
            });
            if let Some(task) = super::lift::paused_task_of_key(package) {
                return held
                    .unplaced
                    .iter()
                    .filter(|row| row.in_catalog && row.task_id == task)
                    .map(|row| row.task_id.clone())
                    .collect();
            }
            return held.packages.get(package).map(|of| of.offered.clone()).unwrap_or_default();
        }
        let Some(packs) = packs else {
            return Vec::new();
        };
        let Some(entry) = self.tasks.value.as_ref().and_then(|read| read.entry.as_ref()) else {
            return Vec::new();
        };
        entry
            .rows
            .iter()
            .filter(|row| acui_source::workbench::lift::offered(&row.task_id, &row.why))
            .filter(|row| tasks::package_of(Some(packs), &row.task_id) == Some(package))
            .map(|row| row.task_id.clone())
            .collect()
    }

    pub fn lifts_mut(&mut self) -> &mut Lifts {
        &mut self.lifts
    }

    /// External runners L1: the lifts, for the tasks a finished change of a runner names
    /// (`super::runners`).
    pub fn lifts(&self) -> &Lifts {
        &self.lifts
    }

    /// The daily task list of the account whose picture the right column names (UI-3f1), as the
    /// reads leave it at `now`: no row of an answer that is not of this account and epoch, or not
    /// new, or after a failure. Above its rows the account's pause or fence as its card says it.
    /// Rows that no display part orders (of a game root's `pack-catalog.json`, `ui.json` before
    /// Runtime 0.12.68: the one the Lab's `packs` answers under `ui`) go by their names in
    /// `language`. Each package's switch as the switches' read leaves it (`switches_now`, UI-3f2),
    /// which the rows do not wait for.
    pub fn tasks_view(&self, now: Instant, language: Language) -> TasksView {
        if let Some(down) = Down::of(&self.link) {
            return TasksView::Down(down);
        }
        let Some(instance) = self
            .picture_account()
            .and_then(|alias| self.instances.iter().find(|instance| instance.alias == alias))
        else {
            return TasksView::NoAccount;
        };
        let ours = self.tasks.of.as_deref() == Some(instance.alias.as_str());
        let thread_gone = matches!(self.slow_fault, Some(Fault::NoThread(_)));
        let read = if self.tasks_fault.is_some() || thread_gone || self.tasks_late(now) {
            TasksNow::Failed(None)
        } else {
            match (&self.tasks.error, &self.tasks.value) {
                (Some(failure), _) if ours => TasksNow::Failed(Some(failure)),
                (None, Some(read)) if ours => TasksNow::Read(read),
                _ => TasksNow::Reading,
            }
        };
        let global = self.global_pause.as_ref();
        let schedule = self.schedule(now);
        let (_, main, notes) = card::said(instance, global, schedule, &self.resume_elsewhere);
        let (names, packs) = match &self.names {
            Names::Ready { names, packs } => (Some(names), Some(packs)),
            Names::NotAsked | Names::Unreadable => (None, None),
        };
        tasks::view(Listing {
            instance,
            paused: instance.pause.is_some() || global.is_some(),
            held: tasks::held(main, notes),
            read,
            names,
            packs,
            names_unreadable: self.names_unreadable(),
            fold_open: self.tasks_fold_open,
            language,
            switches: self.switches_now(&instance.alias, now),
            refreshing: self.tasks.kept,
            lifts: self.lifts.now(&instance.alias),
        })
    }

    /// The account whose goals the slow thread is to read now (Workflow #455 T1-C), if any: the one
    /// whose picture the right column names, on the main page of a window not minimized under the
    /// Goals tab, while the Runtime answers and lists it, as for the daily task list.
    pub fn goals_wanted(&self) -> Option<String> {
        if self.page != Page::Main || !self.shown || self.right_tab != RightTab::Goals {
            return None;
        }
        self.online_epoch()?;
        let alias = self.picture_account()?;
        self.instances.iter().any(|instance| instance.alias == alias).then(|| alias.to_owned())
    }

    /// Whether the goals the tab follows are read on their clock: not once its Runtime said it has
    /// no such read, which holds until the tab is shown anew (`goals_follow`) or the owner epoch
    /// changes.
    pub fn goals_read_wanted(&self) -> bool {
        !matches!(
            &self.goals.value,
            Some(GoalsRead { answer: GoalsAnswer::Unsupported { .. }, .. })
        )
    }

    /// The slow thread is told to read the goals of `wanted` from now on, or none: whether that
    /// changed. A change lets go of all that was read, so the tab says it is reading until an
    /// answer of that account comes. What each write came to is not let go by the tab hidden and
    /// shown again, only by its showing another account than it last did (`Writes::follow`).
    pub fn goals_follow(&mut self, wanted: Option<&str>) -> bool {
        if self.goals.of.as_deref() == wanted {
            return false;
        }
        // As the list's (`tasks_follow`): the page read of the account left is kept, and the page
        // kept of the account come back to is shown again, said to be refreshing.
        let epoch = self.online_epoch().map(str::to_owned);
        let read_of_epoch = |slice: &GoalsSlice| {
            slice.error.is_none()
                && matches!(
                    &slice.value,
                    Some(GoalsRead { answer: GoalsAnswer::Read(_), epoch: read_epoch, .. })
                        if epoch.as_deref() == Some(read_epoch.as_str())
                )
        };
        let left = mem::take(&mut self.goals);
        if let Some(of) = left.of.clone() {
            if read_of_epoch(&left) {
                self.goals_kept.insert(of, left);
            }
        }
        let kept = wanted.and_then(|alias| self.goals_kept.remove(alias)).filter(read_of_epoch);
        self.goals = match kept {
            Some(kept) => GoalsSlice { kept: true, asked_at: None, ..kept },
            None => GoalsSlice { of: wanted.map(str::to_owned), ..GoalsSlice::default() },
        };
        self.goal_writes.follow(wanted);
        true
    }

    /// The slow thread was told to read the goals now.
    pub fn goals_asked(&mut self, now: Instant) {
        self.goals.asked_at = Some(now);
    }

    /// One read of the goals of `alias`, held to the account the tab follows and the owner epoch
    /// online as a read of the list is. One that says its Runtime has no such read says so
    /// (`GoalsLanded::unsupported`), and is kept as the answer. Workflow #455 RR4b: of its records
    /// (`records_landed`), what it read takes the place of what was read before, but for records
    /// that moved again as they were read, which leave it; what the pickers kept under a tables'
    /// sha256 the declaration moved from is let go of.
    pub fn apply_goals(
        &mut self,
        alias: &str,
        read: Result<GoalsRead, ClientFailure>,
        now: Instant,
    ) -> GoalsLanded {
        let fault_cleared = self.goals_fault.take().is_some();
        let mut landed = GoalsLanded {
            news: News::Nothing,
            fault_cleared,
            unsupported: None,
            counted: false,
            records_news: News::Nothing,
            records_unsupported: None,
            records_moved: false,
        };
        let Link::Online { epoch, .. } = &self.link else {
            return landed;
        };
        let slice = &mut self.goals;
        if slice.of.as_deref() != Some(alias) {
            return landed;
        }
        let mut dropped: Option<String> = None;
        landed.news = match read {
            Ok(read) if read.epoch != *epoch || read.alias != alias => News::Nothing,
            Ok(mut read) => {
                if let GoalsAnswer::Unsupported { code } = &read.answer {
                    landed.unsupported = Some((epoch.clone(), *code));
                }
                landed.counted = true;
                // The read a write's answer waited for.
                self.goal_writes.read(alias);
                let recovered = slice.error.take().is_some();
                if let Some(records) = read.records.take() {
                    dropped = records.dropped.clone();
                    records_landed(slice, records, epoch, &mut landed);
                } else {
                    slice.records = None;
                    slice.records_error = None;
                }
                let mut bars_failed = None;
                match read.needs.take() {
                    Some(needs) => part_landed(&mut slice.needs, needs, &mut bars_failed),
                    None => slice.needs = None,
                }
                match read.lines.take() {
                    Some(lines) => part_landed(&mut slice.lines, lines, &mut bars_failed),
                    None => slice.lines = None,
                }
                match read.items.take() {
                    Some(items) => part_landed(&mut slice.items, items, &mut bars_failed),
                    None => slice.items = None,
                }
                slice.bars_failed = bars_failed;
                slice.value = Some(read);
                slice.read_at = Some(now);
                slice.kept = false;
                if recovered {
                    News::Recovered
                } else {
                    News::Nothing
                }
            }
            Err(failure) if slice.error.as_ref() == Some(&failure) => News::Nothing,
            Err(failure) => {
                slice.error = Some(failure.clone());
                News::Failed(failure)
            }
        };
        if let Some(sha) = dropped {
            self.goal_picks.drop_moved(&sha);
        }
        landed
    }

    /// Nothing new of the goals for too long, while the window shows: what was read is not what
    /// holds now.
    fn goals_late(&self, now: Instant) -> bool {
        let since = self.goals.read_at.max(self.goals.asked_at);
        self.shown
            && since.is_some_and(|since| now.saturating_duration_since(since) > acui_model::tuning::get().goals_too_old())
    }

    /// The Goals tab of the account whose picture the right column names (Workflow #455, #463 V3),
    /// as the reads leave it at `now`: no row of an answer that is not of this account and epoch,
    /// or not new, or after a failure, which is said with its codes. A Runtime that has no such
    /// read is said so, and no clock makes that late: nothing reads the goals then. The page's
    /// lines are made here, in `language`, each group of variables no entry places titled by its
    /// package's task name as the Lab's `packs` last gave it.
    pub fn goals_view(&self, now: Instant, language: Language) -> GoalsView {
        if let Some(down) = Down::of(&self.link) {
            return GoalsView::Down(down);
        }
        let Some(instance) = self
            .picture_account()
            .and_then(|alias| self.instances.iter().find(|instance| instance.alias == alias))
        else {
            return GoalsView::NoAccount;
        };
        if let Some(fault) = &self.goals_fault {
            return GoalsView::Fault(fault.clone());
        }
        if let Some(fault @ Fault::NoThread(_)) = &self.slow_fault {
            return GoalsView::Fault(fault.clone());
        }
        if self.goals.of.as_deref() != Some(instance.alias.as_str()) {
            return GoalsView::Reading;
        }
        if let Some(failure) = &self.goals.error {
            return GoalsView::Failed(failure.clone());
        }
        match &self.goals.value {
            Some(GoalsRead { answer: GoalsAnswer::Unsupported { code }, .. }) => {
                GoalsView::Unsupported(*code)
            }
            _ if self.goals_late(now) => GoalsView::Late,
            Some(GoalsRead { answer: GoalsAnswer::Read(loaded), epoch, .. }) => {
                let pack_title =
                    |package: &str| self.task_title(package, language).map(str::to_owned);
                let records = self.goals.records.as_ref();
                let page = loaded.page(language.outcome_tongue(), &pack_title, records);
                let mut writes = self.goal_writes.now(&instance.alias, epoch, page.writable());
                // A page kept from before, until a read of it lands: said to be refreshing,
                // nothing on it pressable (`goals_page_now`).
                if self.goals.kept {
                    writes.enabled = false;
                    writes.refreshing = true;
                }
                // #524 509j: each resource entry's pool, by which its bar and badge find their
                // rows.
                let pools = page
                    .lines
                    .iter()
                    .filter_map(|line| match line {
                        GoalLine::Resource(resource) => loaded
                            .pool_of(&resource.name)
                            .map(|pool| (resource.name.clone(), pool.to_owned())),
                        _ => None,
                    })
                    .collect();
                let others = other_needs(
                    self.goals.needs.as_ref(),
                    self.goals.items.as_ref(),
                    &pools,
                    language.outcome_tongue(),
                );
                let bars = GoalBars {
                    needs: self.goals.needs.clone(),
                    lines: self.goals.lines.clone(),
                    pools,
                    failed: self.goals.bars_failed.clone(),
                    others,
                };
                GoalsView::Read(page, writes, self.goals.records_error.clone(), bars)
            }
            None => GoalsView::Reading,
        }
    }

    /// The page the Goals tab shows now, of the account and owner epoch its newest read is of, as a
    /// press reads it: none but while `goals_view` shows its lines. It is made as `goals_view`
    /// makes it, in `language` with the packages' names, since a question a press asks says what it
    /// loses in the page's words (an option's title, a number's unit).
    fn goals_page_now(
        &self,
        now: Instant,
        language: Language,
    ) -> Option<(String, String, GoalsPage)> {
        let alias = self.goals_wanted()?;
        let epoch = self.online_epoch()?.to_owned();
        let thread_gone = matches!(self.slow_fault, Some(Fault::NoThread(_)));
        if self.goals_fault.is_some() || thread_gone || self.goals.error.is_some() {
            return None;
        }
        // A page kept from before is not pressed on until a read of it lands.
        if self.goals.of.as_deref() != Some(alias.as_str()) || self.goals_late(now) || self.goals.kept {
            return None;
        }
        let Some(GoalsRead { answer: GoalsAnswer::Read(loaded), epoch: read_epoch, .. }) =
            &self.goals.value
        else {
            return None;
        };
        if *read_epoch != epoch {
            return None;
        }
        let pack_title = |package: &str| self.task_title(package, language).map(str::to_owned);
        let records = self.goals.records.as_ref();
        let page = loaded.page(language.outcome_tongue(), &pack_title, records);
        Some((alias, epoch, page))
    }

    /// A press `act` on the line `key` of the Goals tab (Workflow #455 G2), shown in `language`:
    /// what it writes, of the page shown while its controls can be pressed (`Writes::now`), as
    /// `goals::press_on` decides it, naming the page's version (Workflow #455 RR4b: the records
    /// read's, of a records entry's line or a record's, `GoalsPage::version_of`); asked first when
    /// it loses what the page cannot set back.
    pub fn goal_pressed(&mut self, key: &str, act: &GoalAct, language: Language) -> GoalPressed {
        let Some((alias, epoch, page)) = self.goals_page_now(Instant::now(), language) else {
            return GoalPressed::Nothing;
        };
        if !self.goal_writes.now(&alias, &epoch, page.writable()).enabled {
            return GoalPressed::Nothing;
        }
        let Some(line) = page.line(key) else {
            return GoalPressed::Nothing;
        };
        let expected = page.version_of(line);
        let Some(press) = goals::press_on(&page, key, act) else {
            return GoalPressed::Nothing;
        };
        let target = WriteTarget { key: key.to_owned(), write: press.write, expected, epoch };
        match press.asks {
            Some(loses) => {
                self.goal_writes.ask(&alias, target, act.clone(), loses);
                GoalPressed::Asked
            }
            None => match self.goal_writes.press(&alias, target) {
                Some(request) => GoalPressed::Send(alias, request),
                None => GoalPressed::Nothing,
            },
        }
    }

    /// The question on the Goals tab confirmed, shown in `language`: the account and the request to
    /// send, none when there is none to send now (`Writes::confirm`). Its press is reckoned again
    /// here on the newest page read, made as a press reads it, of the same line: none while that
    /// page does not show or takes no writes, nor of a list's save whose draft was begun on other
    /// keys than the next run reads now (changed elsewhere since, `goal_order_draft`), else what
    /// `goals::press` says of it now, with that page's version.
    pub fn goal_confirmed(&mut self, language: Language) -> Option<(String, GoalRequest)> {
        let alias = self.goals_wanted()?;
        let epoch = self.online_epoch()?.to_owned();
        let again = self.goals_page_now(Instant::now(), language).and_then(|(_, _, page)| {
            if !page.writable() {
                return None;
            }
            let (key, act) = self.goal_writes.question(&alias)?;
            let line = page.line(key)?;
            if matches!(act, GoalAct::Order(_)) {
                let fresh = match (line, self.goal_writes.order(&alias, key)) {
                    (GoalLine::Variable(variable), Some(draft)) => matches!(
                        &variable.control,
                        ValueControl::Ordered { chosen, .. } if *chosen == draft.from
                    ),
                    _ => false,
                };
                if !fresh {
                    return None;
                }
            }
            let press = goals::press_on(&page, key, act)?;
            Some((press, page.version_of(line)))
        });
        let request = self.goal_writes.confirm(&alias, &epoch, again)?;
        Some((alias, request))
    }

    /// The question on the Goals tab cancelled.
    pub fn goal_cancelled(&mut self) {
        if let Some(alias) = self.goals_wanted() {
            self.goal_writes.cancel(&alias);
        }
    }

    /// The amount or number typed on the resource or `integer` line `key` of the Goals tab.
    pub fn goal_amount(&self, key: &str) -> String {
        self.goals_wanted().map_or_else(String::new, |alias| self.goal_writes.amount(&alias, key))
    }

    /// The amount or number on the resource or `integer` line `key` of the Goals tab typed as
    /// `text`.
    pub fn goal_amount_edited(&mut self, key: &str, text: &str) {
        if let Some(alias) = self.goals_wanted() {
            self.goal_writes.amount_edited(&alias, key, text);
        }
    }

    /// The `ordered` line `key` of the page the Goals tab shows now, shown in `language`, while
    /// its controls can be pressed (`Writes::now`) and it does not ask to confirm a press: the
    /// account, its rule and the keys the next run reads, and its draft. None of a line that is no
    /// such list, or no list a value can be set on now.
    fn goal_order_line(
        &self,
        key: &str,
        language: Language,
    ) -> Option<(String, OrderRule, Vec<String>, Option<OrderDraft>)> {
        let (alias, epoch, page) = self.goals_page_now(Instant::now(), language)?;
        let now = self.goal_writes.now(&alias, &epoch, page.writable());
        let asking = now.asking.as_ref().is_some_and(|(asking, _)| asking == key);
        if !now.enabled || asking {
            return None;
        }
        let Some(GoalLine::Variable(line)) = page.line(key) else {
            return None;
        };
        if !line.settable() {
            return None;
        }
        let ValueControl::Ordered { rule, chosen } = &line.control else {
            return None;
        };
        let draft = self.goal_writes.order(&alias, key);
        Some((alias, rule.clone(), chosen.clone(), draft))
    }

    /// One edit of the draft of the `ordered` line `key` of the Goals tab (Workflow #455 G3), shown
    /// in `language`: whether it was made. Only while the line takes a value now and does not ask
    /// to confirm a press (`goal_order_line`), and only of a draft not begun on other keys than
    /// the next run reads now (changed elsewhere since), which is only discarded. A draft whose
    /// keys are those the next run reads is none: the edit starts from those keys, and a draft
    /// that comes back to them is let go.
    pub fn goal_order_edit(&mut self, key: &str, edit: &OrderEdit, language: Language) -> bool {
        let Some((alias, rule, chosen, draft)) = self.goal_order_line(key, language) else {
            return false;
        };
        let start = match draft {
            Some(draft) if draft.keys == chosen => chosen.clone(),
            Some(draft) if draft.from != chosen => return false,
            Some(draft) => draft.keys,
            None => chosen.clone(),
        };
        let Some(keys) = goals::order_edit(&rule, &start, edit) else {
            return false;
        };
        let next = (keys != chosen).then(|| OrderDraft { from: chosen, keys });
        self.goal_writes.set_order(&alias, key, next);
        true
    }

    /// The draft of the `ordered` line `key` of the Goals tab discarded, shown in `language`,
    /// stale or not: whether there was one. Not while the line asks to confirm a press (a save,
    /// whose question holds the draft it asked about and is reckoned again by it as it is
    /// confirmed, or a back to the default).
    pub fn goal_order_discard(&mut self, key: &str, language: Language) -> bool {
        let Some((alias, _, _, draft)) = self.goal_order_line(key, language) else {
            return false;
        };
        self.goal_writes.set_order(&alias, key, None);
        draft.is_some()
    }

    /// The keys of the draft of the `ordered` line `key` of the Goals tab to save, shown in
    /// `language`: none without a draft, of one begun on other keys than the next run reads now,
    /// or of one that is those keys.
    pub fn goal_order_draft(&self, key: &str, language: Language) -> Option<Vec<String>> {
        let (_, _, chosen, draft) = self.goal_order_line(key, language)?;
        let draft = draft?;
        (draft.from == chosen && draft.keys != chosen).then_some(draft.keys)
    }

    /// The search field of the `ordered` line `key` of the Goals tab typed as `text`: it writes
    /// nothing, so it is kept whatever the page's writes are doing.
    pub fn goal_searched(&mut self, key: &str, text: &str) {
        if let Some(alias) = self.goals_wanted() {
            self.goal_writes.searched(&alias, key, text);
        }
    }

    /// The picker of a records entry opened on the line `at` of the Goals tab (Workflow #455
    /// RR4b), shown in `language`, at `now_ms`: "add a character" on an entry's line with room for
    /// one, "change" on a record's line that can be changed, of the page shown while its controls
    /// can be pressed; its character chosen at once for "change". It reads under the tables'
    /// sha256 of the records read, options kept whose lists have expired being let go of; what its
    /// last read came to goes. The read it needs now, if any (`Picks::next`).
    pub fn goal_picker_open(
        &mut self,
        at: &str,
        language: Language,
        now_ms: u64,
    ) -> Option<PickRequest> {
        let (alias, epoch, page) = self.goals_page_now(Instant::now(), language)?;
        if !self.goal_writes.now(&alias, &epoch, page.writable()).enabled {
            return None;
        }
        let (entry, key) = match page.line(at)? {
            GoalLine::Records(line) if line.room == Room::Open => (line.name.clone(), None),
            GoalLine::Record(line) if line.changeable => {
                (line.entry.clone(), Some(line.key.clone()))
            }
            _ => return None,
        };
        let Some(GoalLine::Records(block)) = page.line(&records_key(&entry)) else {
            return None;
        };
        let table = block.table_name().to_owned();
        let records = self.goals.records.as_ref();
        let sha = records.and_then(RecordsLoaded::tables_sha256).map(str::to_owned);
        self.goal_picks.forget_stale(&alias, &entry, &sha, now_ms);
        self.goal_picks.forget_said(&alias);
        let picker = Picker {
            at: at.to_owned(),
            entry,
            table,
            sha,
            search: String::new(),
            all: false,
            key,
            choices: BTreeMap::new(),
            moves: 0,
        };
        self.goal_writes.set_picker(&alias, Some(picker));
        self.goal_pick_next()
    }

    /// The read the picker of the account the Goals tab follows needs now, if any.
    fn goal_pick_next(&mut self) -> Option<PickRequest> {
        let alias = self.goals_wanted()?;
        let picker = self.goal_writes.picker(&alias)?;
        self.goal_picks.next(&alias, picker)
    }

    /// The picker of the account the Goals tab follows changed by `edit`, while it is open: what is
    /// typed, the switch of every character, a lane's choice, another character. It writes nothing.
    pub fn goal_picker_edit(&mut self, edit: impl FnOnce(&mut Picker)) {
        if let Some(alias) = self.goals_wanted() {
            if let Some(picker) = self.goal_writes.picker_mut(&alias) {
                edit(picker);
            }
        }
    }

    /// The picker of the account the Goals tab follows closed.
    pub fn goal_picker_close(&mut self) {
        if let Some(alias) = self.goals_wanted() {
            self.goal_writes.set_picker(&alias, None);
        }
    }

    /// The character at `index` among those the picker lists now (`key_matches`, in `language`)
    /// chosen: its lanes' choices start anew, what the last read came to goes, and the read it
    /// needs now, if any.
    pub fn goal_picker_key(&mut self, index: usize, language: Language) -> Option<PickRequest> {
        let alias = self.goals_wanted()?;
        let picker = self.goal_writes.picker(&alias)?;
        let options = self.goal_picks.options(&alias, &picker.entry, &picker.sha)?;
        let table = options.table(&picker.table, language.outcome_tongue());
        let (found, _) = key_matches(&table.keys, &picker.search, picker.all);
        let key = table.keys.get(*found.get(index)?)?.key.clone();
        let picker = self.goal_writes.picker_mut(&alias)?;
        picker.key = Some(key);
        picker.choices.clear();
        self.goal_picks.forget_said(&alias);
        self.goal_pick_next()
    }

    /// A picker's read under `ticket` landed with `answer`: kept, or said on its picker
    /// (`Picks::take`); the request it answered and the log's lines of it, and the read the picker
    /// shown needs next. None when it is not the read out.
    pub fn goal_pick_landed(
        &mut self,
        ticket: u64,
        answer: PickAnswer,
    ) -> Option<(PickRequest, Vec<String>, Option<PickRequest>)> {
        let alias = self.goal_picks.out_alias(ticket)?;
        let picker = self.goal_writes.picker_mut(&alias);
        let (request, lines) = self.goal_picks.take(ticket, answer, picker)?;
        let next = self.goal_pick_next();
        Some((request, lines, next))
    }

    /// The picker of the account the Goals tab follows, as it shows on the page shown now, in
    /// `language` (`goals::picker_view`): none while the page does not show, or no picker is open
    /// on a records entry it has.
    pub fn goal_picker_view(&self, language: Language) -> Option<PickerView> {
        let (alias, epoch, page) = self.goals_page_now(Instant::now(), language)?;
        let picker = self.goal_writes.picker(&alias)?;
        let Some(GoalLine::Records(block)) = page.line(&records_key(&picker.entry)) else {
            return None;
        };
        let enabled = self.goal_writes.now(&alias, &epoch, page.writable()).enabled;
        let tongue = language.outcome_tongue();
        Some(picker_view(picker, block, &self.goal_picks, &alias, enabled, tongue))
    }

    /// What the picker's "save" presses, on the line it shows under, while it makes a record.
    pub fn goal_picker_put(&self, language: Language) -> Option<(String, GoalAct)> {
        let view = self.goal_picker_view(language)?;
        if view.unchanged {
            return None;
        }
        Some((view.at, view.put?))
    }

    pub fn goal_picks_mut(&mut self) -> &mut Picks {
        &mut self.goal_picks
    }

    pub fn goal_writes_mut(&mut self) -> &mut Writes {
        &mut self.goal_writes
    }

    pub fn pictures(&self) -> &Pictures {
        &self.pictures
    }

    pub fn pictures_mut(&mut self) -> &mut Pictures {
        &mut self.pictures
    }

    pub fn rescue_mut(&mut self) -> &mut Rescue {
        &mut self.rescue
    }

    pub fn stops_mut(&mut self) -> &mut Stops {
        &mut self.stops
    }

    /// What a press of "stop this run", or of "close this task", on `alias`'s bar would do now
    /// (UI-3e2, UI-3e3, UI-3e2b): while its rescue bar offers that button, the run the newest
    /// `Status` names for the account, its package, whether the scheduler dispatched it, so that a
    /// press closes its task first, and the owner epoch online; none while it cannot be pressed,
    /// nor of a scheduled run that names no package, whose task a close would have no name for.
    pub fn stop_target(&self, alias: &str) -> Option<StopTarget> {
        let Some(RescueView::Online(rows)) = self.rescue_view(alias) else {
            return None;
        };
        if !rows.close.is_some_and(|row| row.offered) {
            return None;
        }
        let epoch = self.online_epoch()?.to_owned();
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        let activity = instance.activity.as_ref()?;
        let scheduled = activity.kind == ActivityKind::PolicyRun;
        if scheduled && activity.package_id.is_none() {
            return None;
        }
        Some(StopTarget {
            run: activity.run?,
            package: activity.package_id.clone(),
            scheduled,
            epoch,
        })
    }

    /// The run the newest `Status` names for `alias`, if any; none while no Runtime answers.
    pub fn account_run(&self, alias: &str) -> Option<RunKey> {
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        instance.activity.as_ref()?.run
    }

    /// What each account's stop waits for, judged by the newest `Status` when it is a read online
    /// at `at_ms`, and only then: one that does not come online changes nothing (`stop`). A
    /// follow-up's ticket is of the same count as the device's operations'.
    pub fn stops_reviewed(&mut self, at_ms: u64) -> Review {
        let Link::Online { epoch, .. } = &self.link else {
            return Review::default();
        };
        self.stops.reviewed(epoch, &self.instances, &mut self.rescue, at_ms)
    }

    /// Which of its device's works out from here holds `alias`'s device, if any: an operation of
    /// it, a switch of its backends, a refresh of its picture, said in that order. The one place
    /// where each of them keeps the others from going out for an account: the Runtime names none
    /// of them while it waits its turn in the instance's queue, nor a game's operation at all,
    /// and a `Status` comes every few seconds. One account's work holds no other's.
    pub fn device_busy(&self, alias: &str) -> Option<DeviceBusy> {
        if let Some(op) = self.rescue.out(alias) {
            return Some(DeviceBusy::Rescue(op));
        }
        // The switch names its device by instance id: this `Status` gives the account's.
        let id = self
            .instances
            .iter()
            .find(|instance| instance.alias == alias)
            .map(|instance| instance.instance_id.as_str());
        if id.is_some() && self.actions.switching() == id {
            return Some(DeviceBusy::BackendSwitch);
        }
        if self.pictures.refresh_out(alias) {
            return Some(DeviceBusy::Refresh);
        }
        None
    }

    /// Whether the picture may read `alias` now. UI-3d writes this from the account's player
    /// hold and its own ask for the device; nothing that asks it changes then.
    pub fn preview_gate(&self, alias: &str) -> PreviewGate {
        if self.pictures.halted(alias) {
            PreviewGate::Freeze { since_ms: None }
        } else {
            PreviewGate::Open
        }
    }

    /// The account the picture thread is to follow now, if any: the one `picture_target` names,
    /// unless the console's live view shows frames of it: then the stored picture, whose frames
    /// are on the disk, is not followed (the coordinator's rulings of 12-20, item 6).
    pub fn preview_target(&self) -> Option<Target> {
        self.picture_target().filter(|target| !self.pictures.live_shows(&target.alias))
    }

    /// The account whose picture is to be read now, if any: the one whose picture shows, on the
    /// main page of a window not minimized under the live view's tab, while the Runtime answers
    /// and lists it, and its gate is open. Fast while it runs a task or its recovery ladder climbs.
    /// A refresh goes by this, live view or not.
    fn picture_target(&self) -> Option<Target> {
        if !self.picture_tab_shows() {
            return None;
        }
        let Link::Online { epoch, .. } = &self.link else {
            return None;
        };
        let alias = self.picture_account()?;
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        if self.preview_gate(alias) != PreviewGate::Open {
            return None;
        }
        let fast = instance.activity.as_ref().is_some_and(|activity| {
            matches!(
                activity.kind,
                ActivityKind::PolicyRun
                    | ActivityKind::DirectRun
                    | ActivityKind::HostRun
                    | ActivityKind::Ladder
            )
        });
        Some(Target {
            alias: alias.to_owned(),
            key: instance.key,
            instance_id: instance.instance_id.clone(),
            epoch: epoch.clone(),
            head: self.ledger_head,
            status_started: self.status_at,
            fast,
        })
    }

    /// The application whose device's live view is to show now, if any: as for the picture
    /// thread (`preview_target`), the one whose picture shows, on the main page of a window not
    /// minimized, while the Runtime answers and lists it and its gate is open.
    pub fn live_target(&self) -> Option<String> {
        if !self.picture_tab_shows() {
            return None;
        }
        let Link::Online { .. } = &self.link else {
            return None;
        };
        let alias = self.picture_account()?;
        self.instances.iter().find(|instance| instance.alias == alias)?;
        (self.preview_gate(alias) == PreviewGate::Open).then(|| alias.to_owned())
    }

    /// Pin the identity from the very Status whose picture is selected. Later card or
    /// group selections change only the workbench's preview.
    pub(crate) fn window_target(&self) -> Option<crate::device_window::Target> {
        let alias = self.live_target()?;
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        Some(crate::device_window::Target {
            alias,
            key: instance.key,
            epoch: self.online_epoch()?.to_owned(),
        })
    }

    /// The empty button is for one explicitly selected, currently known device.
    /// A status that has not been refreshed for a whole preview lease cannot qualify it.
    pub(crate) fn empty_window(
        &self,
    ) -> Option<(crate::device_window::Target, super::picture::EmptyStamp)> {
        let Link::Online { pid, .. } = &self.link else { return None };
        let target = self.window_target()?;
        if self.rules_open || self.device_page.is_some() || self.config_failed()
            || self.status_at?.elapsed().as_millis() >= u128::from(TTL_MS)
            || self.device_busy(&target.alias).is_some()
        {
            return None;
        }
        let mut matches = self.instances.iter()
            .filter(|item| item.alias == target.alias || item.key == target.key);
        let item = matches.next()?;
        if matches.next().is_some() || item.fence.is_some() || item.ladder_busy
            || item.emulator_off.is_some() || item.unstated.provenance || item.activity.is_some()
        {
            return None;
        }
        let backends = self.rules_config()?.backends.get(&item.instance_id)?;
        if !window_device(*backends.kind.as_ref().ok()?, item.physical, item.emulator_on.is_some()) {
            return None;
        }
        let stamp = self.pictures.empty_stamp(&target, *pid)?;
        Some((target, stamp))
    }

    /// What the picture thread is to do now (`preview::sync`).
    pub fn preview_sync(&mut self, now: Instant) -> Option<Order> {
        let target = self.preview_target();
        let account = self.picture_account().map(str::to_owned);
        let withdrawn = account
            .as_deref()
            .is_some_and(|alias| self.preview_gate(alias) == PreviewGate::Withdrawn);
        self.pictures.sync(account.as_deref(), target, withdrawn, now)
    }

    /// What the picture area shows at `now_ms`.
    pub fn picture_view(&self, now_ms: u64) -> PictureView {
        let account = self.picture_account();
        let link = match &self.link {
            Link::Unknown => LinkNow::Pending,
            Link::Online { epoch, .. } => LinkNow::Online(epoch.as_str()),
            Link::Absent(_) => LinkNow::Offline(Offline::NotRunning),
            Link::NotThisRoot => LinkNow::Offline(Offline::NotThisRoot),
            Link::NoAnswer(_) | Link::Trouble(_) | Link::ThreadFailed => {
                LinkNow::Offline(Offline::Unreachable)
            }
        };
        let gate = account.map_or(PreviewGate::Open, |alias| self.preview_gate(alias));
        // The proportions the account's game declares, while `Status` names its game.
        let ratios = account
            .and_then(|alias| self.instances.iter().find(|instance| instance.alias == alias))
            .and_then(|instance| instance.game_id.as_deref())
            .and_then(|game| self.displays.as_ref()?.ratios(game));
        self.pictures.view(account, link, gate, ratios, now_ms)
    }

    /// What the refresh under the picture offers now (UI-3c-2): none while no account's picture
    /// shows, when there is no button.
    pub fn refresh_view(&self) -> Option<RefreshView> {
        let alias = self.picture_account()?;
        Some(self.pictures.refresh_view(alias, self.refresh_hold(alias)))
    }

    /// Why `alias`, whose picture shows, cannot be refreshed now, as the reads say: the first of
    /// these that does not hold. Its picture is followed (`preview_target`): the Runtime answers
    /// and lists it, and its gate is open. No operation of its device, nor a switch of its
    /// backends, is out from here (`device_busy`). It does nothing the Runtime names, whatever
    /// that is. Its emulator was not last read as off: a reading of `unknown` lets it, and one of
    /// `off` may be stale. It is not fenced, and its ladder does not hold. A pause holds nothing
    /// back: a refresh under one takes the device a moment, which the cost under the button says.
    fn refresh_hold(&self, alias: &str) -> Option<RefreshHold> {
        if self.picture_target().is_none() {
            let hold = if !self.picture_tab_shows() {
                RefreshHold::Hidden
            } else if self.online_epoch().is_none() {
                RefreshHold::NotOnline
            } else {
                // Online, the picture is of an account `Status` lists: its gate is shut.
                RefreshHold::GateShut
            };
            return Some(hold);
        }
        let Some(instance) = self.instances.iter().find(|instance| instance.alias == alias) else {
            return Some(RefreshHold::NotOnline);
        };
        if matches!(
            self.device_busy(alias),
            Some(DeviceBusy::Rescue(_) | DeviceBusy::BackendSwitch)
        ) {
            return Some(RefreshHold::Busy(Doing::OperatingDevice));
        }
        if let Some(activity) = &instance.activity {
            let hold = match activity.kind {
                ActivityKind::PolicyRun | ActivityKind::DirectRun | ActivityKind::HostRun => {
                    RefreshHold::Running
                }
                ActivityKind::Reconnect => RefreshHold::Busy(Doing::Reconnecting),
                ActivityKind::Selfcheck => RefreshHold::Busy(Doing::SelfChecking),
                ActivityKind::EmulatorControl => RefreshHold::Busy(Doing::ControllingEmulator),
                ActivityKind::Ladder => RefreshHold::Busy(Doing::Climbing),
            };
            return Some(hold);
        }
        if let Some(at_ms) = instance.emulator_off {
            return Some(RefreshHold::EmulatorOff { at_ms });
        }
        if instance.fence.is_some() || instance.ladder_busy {
            return Some(RefreshHold::Fault);
        }
        None
    }

    /// What `alias`'s rescue bar offers now (UI-3e1-a), as the reads and the account's own
    /// presses leave it: none while the main page does not show, or its live view's tab, the
    /// window is minimized, no `Status` has answered yet, or the one online does not list the
    /// account; while no Runtime answers, only that no device can be operated. Its "stop this
    /// run" or "close this task" and what the account's last stop came to are its stops' (`stop`),
    /// which the account's switches hold back while one of them is out (`Switches::writing`), and
    /// which a Runtime that does not answer leaves as they were, to be judged and drawn once one
    /// does; only a stop out or awaited as the reading thread ended is drawn over that line, how it
    /// goes and what it came to, since then no read online comes again (`Stops::unread`).
    pub fn rescue_view(&self, alias: &str) -> Option<RescueView> {
        if !self.picture_tab_shows() {
            return None;
        }
        let epoch = match &self.link {
            Link::Online { epoch, .. } => epoch.as_str(),
            // Nothing of that Runtime is read, and no device of it is offered.
            Link::Unknown | Link::NotThisRoot => return None,
            Link::Absent(_) | Link::NoAnswer(_) | Link::Trouble(_) | Link::ThreadFailed => {
                let stop = self.stops.unread(alias);
                return Some(RescueView::Offline { stop });
            }
        };
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        let gate = self.preview_gate(alias);
        let hold = self.rescue_hold(instance, gate);
        let watch = self.watch(instance);
        let file_value = self.file_value_lifts(instance);
        let withdrawn = gate == PreviewGate::Withdrawn;
        let close = self.stops.row(instance, epoch, &self.switches);
        let stop = self.stops.said(alias);
        let rows = self.rescue.view(instance, withdrawn, hold, watch, file_value, close, stop);
        Some(RescueView::Online(rows))
    }

    /// Whether "Use the file's value" of `instance`'s device backends group would lift its fence
    /// (#402 HS-5c, Runtime 0.12.40): the fence's cause is the instance's own backend open that
    /// failed, which a switch goes through, and in the newest snapshot of this epoch the group
    /// offers to clear an online value back to a file's value that switches that very backend
    /// (`actions::file_value_switches`). Not while the rows are behind a change of settings taken
    /// since, which may have just cleared it.
    fn file_value_lifts(&self, instance: &InstanceLive) -> bool {
        let Some(failed) = instance.fence.as_ref().and_then(FenceFact::failed_open) else {
            return false;
        };
        if self.actions.rows_behind() {
            return false;
        }
        self.config
            .value
            .as_ref()
            .and_then(|read| read.backends.get(&instance.instance_id))
            .is_some_and(|backends| actions::file_value_switches(backends, &failed))
    }

    /// Whether the emulator's watch would start `instance`'s emulator again once it is stopped,
    /// as the newest snapshot of this epoch has `start_emulator` in effect: the instance's own
    /// pause holds the watch whatever that is; no snapshot, or no settings in it, does not read,
    /// nor do rows behind a change of settings taken since, which may have just turned it on or
    /// off from the rules panel (D-20).
    fn watch(&self, instance: &InstanceLive) -> Watch {
        if instance.pause.is_some() {
            return Watch::Stays;
        }
        if self.actions.rows_behind() {
            return Watch::Unknown;
        }
        let on = self
            .config
            .value
            .as_ref()
            .and_then(|read| read.settings.as_ref())
            .and_then(|settings| settings.start_emulator(&instance.instance_id));
        match on {
            Some(true) => Watch::Restarts,
            Some(false) => Watch::Stays,
            None => Watch::Unknown,
        }
    }

    /// Why every device button of `instance`, which the newest `Status` lists, is off now, under
    /// its gate `gate`: the first of these that holds. Its gate is shut. Its device's work is out
    /// from here (`device_busy`): an operation, a refresh of its picture, a switch of its
    /// backends. Its last operation cools down. It runs a task. Its recovery ladder climbs or
    /// holds. It does something else the Runtime names: claiming the device now would only wait
    /// in its queue and be refused. A pause holds nothing back, whoever's, nor a quiet time, nor
    /// a change of settings out.
    fn rescue_hold(&self, instance: &InstanceLive, gate: PreviewGate) -> Option<RescueHold> {
        if matches!(gate, PreviewGate::Freeze { .. }) {
            return Some(RescueHold::GateShut);
        }
        match self.device_busy(&instance.alias) {
            Some(DeviceBusy::Rescue(op)) => return Some(RescueHold::Out(op)),
            Some(DeviceBusy::Refresh) => return Some(RescueHold::Refreshing),
            Some(DeviceBusy::BackendSwitch) => return Some(RescueHold::Switching),
            None => {}
        }
        if self.rescue.cooling(&instance.alias) {
            return Some(RescueHold::CoolingDown);
        }
        let kind = instance.activity.as_ref().map(|activity| activity.kind);
        let hold = match kind {
            Some(ActivityKind::PolicyRun | ActivityKind::DirectRun | ActivityKind::HostRun) => {
                RescueHold::Running
            }
            Some(ActivityKind::Ladder) => RescueHold::Recovering,
            _ if instance.ladder_busy => RescueHold::Recovering,
            Some(ActivityKind::Reconnect) => RescueHold::Busy(Doing::Reconnecting),
            Some(ActivityKind::Selfcheck) => RescueHold::Busy(Doing::SelfChecking),
            Some(ActivityKind::EmulatorControl) => RescueHold::Busy(Doing::ControllingEmulator),
            None => return None,
        };
        Some(hold)
    }

    /// The confirmation asked goes for good once its button cannot be pressed, as a `Status` read
    /// leaves it, the window minimized included: one that came back later would ask about what
    /// may no longer hold.
    fn rescue_reviewed(&mut self) {
        let Some((alias, op)) = self.rescue.asked() else {
            return;
        };
        let offered = self.rescue_view(alias).is_some_and(|view| view.offers(op));
        if !offered {
            self.rescue.unconfirm();
        }
    }

    /// Whether the rules panel is open, which it shows only while the rescue bar does. Another
    /// page closes it (`set_page`).
    pub fn rules_open(&self) -> bool {
        self.rules_open
    }

    /// The rescue bar's "auto rules": the panel opens, or closes, and then its form and its
    /// confirmation asked go.
    pub fn rules_toggled(&mut self) {
        self.rules_open = !self.rules_open;
        if !self.rules_open {
            self.actions.rules_reset();
        }
    }

    /// What `alias`'s rules panel shows now (UI-3e1-b), as the reads and the presses leave it: none
    /// while its rescue bar has no rows (`rescue_view`), which is also while no Runtime answers.
    /// Nothing of the account's device holds its rules back, nor its gate, its doing or a pause:
    /// only another change of settings, and rows behind one taken (`actions::rules_view`).
    pub fn rules_view(&self, alias: &str) -> Option<RulesView> {
        if !self.picture_tab_shows() || self.online_epoch().is_none() {
            return None;
        }
        let instance = self.instances.iter().find(|instance| instance.alias == alias)?;
        let paused = instance.pause.is_some() || self.global_pause.is_some();
        Some(actions::rules_view(
            self.rules_config(),
            self.config_failed(),
            instance,
            &self.instances,
            paused,
            &self.actions,
        ))
    }

    /// A settings edit must not use a cached or previous owner's device membership.
    pub fn rest_group(
        &self,
        id: &str,
    ) -> Result<
        Option<acui_source::workbench::rest_member::Group>,
        acui_source::workbench::rest_member::Problem,
    > {
        let Some(read) = self.rules_config() else {
            return Ok(None);
        };
        if self.actions.rows_behind() || self.config_failed() {
            return Ok(None);
        }
        acui_source::workbench::rest_member::group(read, &self.instances, id)
    }

    /// The rules panel's form and confirmation are of the account whose picture shows, which a
    /// `Status` may have changed: those of another go. The confirmation goes for good, too, once
    /// "delete all" cannot be pressed, as a read leaves it: one that came back later would ask
    /// about what may no longer hold. So does that of every account's quiet times on the settings
    /// page (UI-3e1-c), once its own "delete all" cannot be pressed. And so does what was typed of
    /// how long the account has no task before it rests at home, once a read shows that its idle
    /// action no longer uses it (Workflow #526).
    fn rules_reviewed(&mut self) {
        let shown = self
            .picture_account()
            .and_then(|alias| self.instances.iter().find(|instance| instance.alias == alias))
            .map(|instance| (instance.alias.clone(), instance.instance_id.clone()));
        self.actions.rules_follow(shown.as_ref().map(|(_, id)| id.as_str()));
        let gap_unused = self.actions.gap_drafted()
            && shown.as_ref().is_some_and(|(alias, _)| {
                matches!(
                    self.rules_view(alias),
                    Some(RulesView::Read(rules)) if rules.gap.is_none()
                )
            });
        if gap_unused {
            self.actions.gap_undraft();
        }
        if self.actions.host_confirm() {
            let offered = matches!(
                self.settings_view(),
                SettingsView::Read { host_quiet, .. } if host_quiet.quiet.confirming
            );
            if !offered {
                self.actions.host_unconfirm();
            }
        }
        if self.actions.rules_confirm().is_none() {
            return;
        }
        let offered = shown.is_some_and(|(alias, _)| match self.rules_view(&alias) {
            Some(RulesView::Read(rules)) => rules.quiet.confirming,
            Some(RulesView::Reading | RulesView::ReadFailed { .. } | RulesView::Unreported)
            | None => false,
        });
        if !offered {
            self.actions.rules_unconfirm();
        }
    }

    /// What the schedule explanation reads leave now. A thread that does not read
    /// counts as a read that failed: with no value and no failure the card would
    /// otherwise say there is no explanation yet.
    fn schedule(&self, now: Instant) -> Schedule<'_> {
        if self.explain.error.is_some() || self.slow_fault.is_some() || self.explain_late(now) {
            return Schedule::Unreadable;
        }
        match &self.explain.value {
            Some(read) if read.evaluated => Schedule::Evaluated(&read.rows),
            Some(_) | None => Schedule::NotEvaluated,
        }
    }

    fn explain_late(&self, now: Instant) -> bool {
        let since = self.explain.read_at.max(self.explain_asked_at);
        self.shown
            && since.is_some_and(|since| now.saturating_duration_since(since) > acui_model::tuning::get().explain_too_old())
    }

    /// The slow thread was told to read now.
    pub fn explain_asked(&mut self, now: Instant) {
        self.explain_asked_at = Some(now);
    }

    /// Whether the workbench is not minimized, as last looked at: whether that changed.
    pub fn set_shown(&mut self, shown: bool) -> bool {
        mem::replace(&mut self.shown, shown) != shown
    }

    /// Whether the log has yet to hear `line`; it has from now on.
    pub fn first_told(&mut self, line: &str) -> bool {
        self.told_codes.insert(line.to_owned())
    }

    /// #524 509j: the pools the goal needs of `alias` name that its Goals page does not show, as
    /// newly read: whether they differ from what the log last heard of it, and whether that held
    /// any. The log has heard them from now on.
    pub fn needs_unshown_news(
        &mut self,
        alias: &str,
        what: &'static str,
        pools: &[String],
    ) -> (bool, bool) {
        let before = self.needs_unshown.insert((alias.to_owned(), what), pools.to_vec());
        let held = before.as_ref().is_some_and(|before| !before.is_empty());
        (before.as_deref() != Some(pools), held)
    }

    /// The package the newest `packs` answer puts `task` to, while it gave one
    /// (`tasks::package_of`).
    pub fn package_of_task(&self, task: &str) -> Option<&str> {
        match &self.names {
            Names::Ready { packs, .. } => packs.package_of(task),
            Names::NotAsked | Names::Unreadable => None,
        }
    }

    /// `package`'s task name in `language`, when the names have one.
    pub fn task_title(&self, package: &str, language: Language) -> Option<&str> {
        match &self.names {
            Names::Ready { names, .. } => names.title(package, language.outcome_tongue()),
            Names::NotAsked | Names::Unreadable => None,
        }
    }

    /// `package`'s summary in `language`, when the display part of its game root's
    /// `pack-catalog.json` (`ui.json` before Runtime 0.12.68), the one the Lab's `packs` answers
    /// under `ui`, gives one (UI-3f1).
    pub fn pack_summary(&self, package: &str, language: Language) -> Option<&str> {
        let Names::Ready { packs, .. } = &self.names else {
            return None;
        };
        packs.pack(package)?.ui.as_ref()?.summary(language.outcome_tongue())
    }

    /// The title in `language` of `game`'s group `group` of the display part of its game root's
    /// `pack-catalog.json` (`ui.json` before Runtime 0.12.68), the one the Lab's `packs` answers
    /// under `ui` (UI-3f1).
    pub fn group_title(&self, game: &str, group: &str, language: Language) -> Option<&str> {
        let Names::Ready { packs, .. } = &self.names else {
            return None;
        };
        packs.group_title(game, group, language.outcome_tongue())
    }

    /// Whether names are missing for a reason other than the file not having them.
    pub fn names_unreadable(&self) -> bool {
        matches!(self.names, Names::Unreadable)
    }

    /// One run of the Lab's `packs`: the names, with the packages' table of the daily task list,
    /// and the picture proportions, which its warnings do not take away (`NamesRead::Table`).
    pub fn apply_names(&mut self, read: NamesRead) {
        let (names, displays) = match read {
            NamesRead::Table { table, packs, displays, warnings } if warnings.is_empty() => {
                (Names::Ready { names: table, packs }, Some(displays))
            }
            NamesRead::Table { displays, .. } => (Names::Unreadable, Some(displays)),
            NamesRead::NoTool(_) | NamesRead::Failed(_) => (Names::Unreadable, None),
        };
        self.names = names;
        self.displays = displays;
    }

    /// One `Status` read: a new owner epoch lets go of everything read of the old
    /// one, but not of the aliases seen.
    pub fn apply_live(&mut self, read: LiveRead) -> LiveLanded {
        let fault_cleared = self.live_fault.take().is_some();
        let down = match read {
            LiveRead::Read(snapshot) => return self.online(*snapshot, fault_cleared),
            LiveRead::NotConnected(failure) => Link::Absent(failure),
            LiveRead::NoAnswer(failure) => Link::NoAnswer(failure),
            LiveRead::Trouble(failure) => Link::Trouble(failure),
            LiveRead::NotThisRoot(_) => Link::NotThisRoot,
        };
        self.leave_online();
        let previous = mem::replace(&mut self.link, down);
        LiveLanded {
            previous,
            connected: false,
            epoch_changed: false,
            names_stale: false,
            fault_cleared,
            unknown_account: None,
            switch_over: false,
        }
    }

    fn online(&mut self, snapshot: LiveSnapshot, fault_cleared: bool) -> LiveLanded {
        let LiveSnapshot { pid, epoch, global_pause, host, mut instances, ledger_head, started, standby } =
            snapshot;
        let was_current = self.phone_status_current();
        self.status_at = Some(started);
        self.ledger_head = ledger_head;
        let epoch_changed = self.epoch.as_deref() != Some(epoch.as_str());
        let owner_changed = epoch_changed
            || matches!(&self.link, Link::Online { pid: old, .. } if *old != pid);
        if owner_changed {
            self.pictures.forget_pick();
        }
        if owner_changed || !self.keeps_focus(&instances, self.rules_config()) {
            self.withdraw_focus();
            // Do not reopen a group on the old identities during the gap between lanes.
            self.config.read_at = None;
        }
        if epoch_changed {
            // Started again, not for the first time this run: what the watchdog said is of
            // before, and a run out now answers for before too. Nothing reads it again until
            // the settings page is next gone to.
            if self.epoch.is_some() && !matches!(self.autostart, Autostart::NotAsked) {
                self.autostart = Autostart::LetGo;
            }
            self.explain = Slice::empty();
            self.config = Slice::empty();
            // Still of the same account: the poke this epoch's first read gives reads it anew, its
            // switches too.
            self.tasks = TasksSlice { of: self.tasks.of.take(), ..TasksSlice::default() };
            self.packs = PacksSlice { of: self.packs.of.take(), ..PacksSlice::default() };
            // The goals likewise, and what an earlier Runtime said of them goes with it.
            self.goals = GoalsSlice { of: self.goals.of.take(), ..GoalsSlice::default() };
            // What was kept of each account is of before.
            self.tasks_kept.clear();
            self.goals_kept.clear();
            self.start = StartSlice::default();
            self.epoch = Some(epoch.clone());
            self.actions.new_epoch();
        }
        for instance in &instances {
            if !self.seen_aliases.contains(&instance.alias) {
                self.seen_aliases.push(instance.alias.clone());
            }
        }
        if let Some(phones) = &mut self.phones {
            if owner_changed || !was_current || started.elapsed() >= acui_model::tuning::get().status_fresh()
                || !self.instances.iter().map(|i| (&i.instance_id, &i.alias))
                    .eq(instances.iter().map(|i| (&i.instance_id, &i.alias)))
            {
                phones.expire_read();
            }
        }
        // An idle check that was busy says nothing of the applications: what was shown stays.
        standby_state::carry(standby, !owner_changed, &self.instances, &mut instances);
        self.standby_answer = standby;
        self.instances = instances;
        self.tick_takeovers();
        let unknown_account = self.pictures.settle(&self.instances);
        self.global_pause = global_pause;
        self.host = host;
        let switch_over =
            self.actions.status_read(self.global_pause.as_ref(), &self.instances, Instant::now());
        let previous = mem::replace(&mut self.link, Link::Online { pid, epoch });
        let connected = !matches!(previous, Link::Online { .. });
        // The run's first answer comes as its first run of `packs` is out or just in:
        // nothing has changed since then.
        let restarted = epoch_changed && previous != Link::Unknown;
        if restarted {
            self.names = Names::NotAsked;
            self.displays = None;
        }
        // Since Runtime 0.12.132 the Lab adds an instance to a running Runtime: the instances
        // change in the same owner epoch, and the composed task ids with them, since a game's
        // second instance suffixes every task id of each copy with its alias (Runtime 0.12.132
        // `crates/policy/src/compose.rs:1238-1246`). So `packs` runs again whenever the instances
        // this read lists are not the ones the names were last asked for, the names read before
        // standing until it answers.
        let listed: BTreeSet<String> =
            self.instances.iter().map(|instance| instance.alias.clone()).collect();
        let instances_changed = self.names_listed.as_ref().is_some_and(|before| *before != listed);
        self.names_listed = Some(listed);
        let names_stale = restarted || instances_changed;
        self.rescue_reviewed();
        self.rules_reviewed();
        LiveLanded {
            previous,
            connected,
            epoch_changed,
            names_stale,
            fault_cleared,
            unknown_account,
            switch_over,
        }
    }

    /// One schedule explanation read. With no epoch to hold it to, a read says
    /// nothing, and a failure neither: `Status` already said why.
    pub fn apply_explain(
        &mut self,
        read: Result<ExplainRead, ClientFailure>,
        now: Instant,
    ) -> ExplainLanded {
        let fault_cleared = self.slow_fault.take().is_some();
        let Link::Online { epoch, .. } = &self.link else {
            return ExplainLanded { news: News::Nothing, fault_cleared };
        };
        let news = self.explain.take(read, |read| read.epoch.as_str(), epoch, now);
        ExplainLanded { news, fault_cleared }
    }

    /// One fact snapshot read, on the same terms.
    pub fn apply_config(
        &mut self,
        read: Result<ConfigRead, ClientFailure>,
        now: Instant,
    ) -> ConfigLanded {
        let fault_cleared = self.config_fault.take().is_some();
        let Link::Online { epoch, .. } = &self.link else {
            return ConfigLanded {
                news: News::Nothing,
                preset: News::Nothing,
                fault_cleared,
                servers: News::Nothing,
            };
        };
        let before = preset_problem(self.config.value.as_ref());
        let counts = matches!(&read, Ok(read) if read.epoch == *epoch);
        if let Some(phones) = &mut self.phones {
            let changed = match (&self.config.value, &read) {
                (_, Err(_)) => true,
                (Some(old), Ok(new)) => old.epoch != new.epoch || old.version != new.version
                    || old.device_groups != new.device_groups
                    || self.instances.iter().any(|i| old.drives(&i.instance_id) != new.drives(&i.instance_id)),
                _ => false,
            };
            if changed {
                phones.expire_read();
            }
        }
        let lost_focus = match &read {
            Ok(snapshot) => counts && !self.keeps_focus(&self.instances, Some(snapshot)),
            Err(_) => self.device_page.is_some(),
        };
        let news = self.config.take(read, |read| read.epoch.as_str(), epoch, now);
        if lost_focus {
            self.withdraw_focus();
        }
        let mut servers = News::Nothing;
        if let (true, Some(read)) = (counts, &self.config.value) {
            self.actions.snapshot_read(read);
            // #524 509k: a failure of the servers' read, and its end, once each.
            servers = match (&read.servers, self.servers_failed.take()) {
                (Err(failure), Some(before)) if *failure == before => {
                    self.servers_failed = Some(before);
                    News::Nothing
                }
                (Err(failure), _) => {
                    self.servers_failed = Some(failure.clone());
                    News::Failed(failure.clone())
                }
                (Ok(_), Some(_)) => News::Recovered,
                (Ok(_), None) => News::Nothing,
            };
        }
        let after = preset_problem(self.config.value.as_ref());
        let preset = match after {
            problem if problem == before => News::Nothing,
            Some(problem) => News::Failed(problem),
            None => News::Recovered,
        };
        // A read that failed holds the rules as well as one that came changes them.
        self.rules_reviewed();
        ConfigLanded { news, preset, fault_cleared, servers }
    }

    /// `read` panicked; whether that is news for the log and the window.
    pub fn read_panicked(&mut self, read: Read, message: String) -> bool {
        if matches!(read, Read::Status) {
            self.clear_takeovers();
        }
        if matches!(read, Read::Status | Read::Config) {
            if let Some(phones) = &mut self.phones {
                phones.expire_read();
            }
            self.withdraw_focus();
            self.config.read_at = None;
        }
        let fault = Some(Fault::Panicked(message));
        let slot = match read {
            Read::Status => &mut self.live_fault,
            Read::Explain => &mut self.slow_fault,
            Read::Config => &mut self.config_fault,
            Read::Tasks => &mut self.tasks_fault,
            Read::Packs => &mut self.packs_fault,
            Read::Goals => &mut self.goals_fault,
            Read::Panel => &mut self.panel_fault,
            // A start report's panic is one of its failures (`start_failed`), not a fault
            // of a read that a later one of its kind clears: there is no later one.
            Read::Start => return false,
        };
        let news = *slot != fault;
        *slot = fault;
        news
    }

    /// `lane`'s thread did not start, or is gone.
    pub fn lane_lost(&mut self, lane: Lane, error: String) {
        *self.fault_slot(lane) = Some(Fault::NoThread(error));
        if lane == Lane::Live {
            self.leave_online();
            self.link = Link::ThreadFailed;
        } else if lane == Lane::Slow {
            if let Some(phones) = &mut self.phones {
                phones.expire_read();
            }
            self.withdraw_focus();
        }
    }

    fn fault_slot(&mut self, lane: Lane) -> &mut Option<Fault> {
        match lane {
            Lane::Live => &mut self.live_fault,
            Lane::Slow => &mut self.slow_fault,
            Lane::Panel => &mut self.panel_fault,
        }
    }

    /// What is shown of a Runtime that no longer answers. The last value read
    /// stays, for the same epoch coming back. No device can be operated then, so the
    /// confirmation asked goes; each account's stop of its run stays, for the next read online
    /// to judge (`stops_reviewed`).
    fn leave_online(&mut self) {
        if let Some(phones) = &mut self.phones {
            phones.expire_read();
        }
        self.withdraw_focus();
        self.pictures.forget_pick();
        self.status_at = None;
        self.instances.clear();
        self.global_pause = None;
        self.standby_answer = StandbyAnswer::NotAsked;
        self.host = None;
        self.ledger_head = None;
        self.explain.error = None;
        self.config.read_at = None;
        self.config.error = None;
        self.actions.status_lost();
        self.rescue.unconfirm();
    }
}

fn preset_problem(read: Option<&ConfigRead>) -> Option<PresetProblem> {
    read.and_then(|read| read.preset.as_ref().err().cloned())
}
