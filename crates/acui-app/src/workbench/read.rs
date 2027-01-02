// SPDX-License-Identifier: GPL-3.0-only
//! The workbench's reading threads, and the one table of what they read and how
//! often. The Runtime states no frequency for any of this: the numbers are
//! estimates, and only here.
//!
//! `acui-live` reads `Status` alone, on a connection of its own: the client holds
//! its lock for a whole exchange, `ScheduleExplanation` waits on the policy lock and
//! `RuntimeFactSnapshot` on the fact write gate and the settings' gate, so the
//! Runtime's lamp must not share a connection with them. `acui-slow` reads those two
//! one after the other, and a poke reads both, or the one it names: going to the settings
//! page reads the fact snapshot alone.
//!
//! `acui-slow` also reads the `StartReport`, which only a new start changes: once for each
//! owner epoch, when the event loop names it, and never on a clock of its own. One that
//! fails is named again `start_report_retry_seconds` later, `start_report_tries` times in all for the epoch.
//!
//! And while an account's daily task list shows (UI-3f1), the `ScheduleExplanation` of that
//! one account with its candidate rows, on the explanation's clock: the event loop names the
//! account in a slot of its own (`TasksFor`), which the thread reads when that read comes due,
//! and with the slot empty it never comes due. It waits on the policy lock as the cards' does.
//! Beside it, of the same account named in the same slot, its task switches (UI-3f2,
//! `PackScheduleView`), on a slower clock of their own: they change only as a person presses one,
//! as another tool writes them, or as a row of them ends, and each read holds the fact write gate
//! a moment. Not at all in an owner epoch whose Runtime said it has none, the slot says so, but
//! once more as the list is shown anew `packs_probe_after_seconds` or longer after it said so, until an
//! answer says so again or shows the switches.
//!
//! Or, while that account's Goals tab shows instead (Workflow #455, #463 V3), its `GoalView`, on
//! the switches' clock: it records nothing, but is computed under the policy's locks and the
//! fact write gate, so it is read as seldom. Not after the Runtime said it has no such read,
//! which the slot says too, until the tab is shown anew or the owner epoch changes. Right after
//! each `GoalView` that answered, in the same read and never on a clock of its own, the part
//! `records` of the account's `GoalPageView` (Workflow #455 RR4b), page after page; not in an owner
//! epoch whose Runtime said it has none (`acui_source::workbench::ReadLane::read_goals`). A records
//! entry's picker reads the rest of that view only as a person opens it (`super::goals`).
//!
//! A thread reads what is due, hands each result to the event loop, and sleeps
//! until the next is due or it is poked. It ends once the event loop lets its
//! sender go; nothing joins it, since it may be stuck in a read. A panic in a read
//! costs that read and the connection, is said in red, and the next round goes on.
//!
//! Every read states how many writes had landed when it began (`super::wrote`): one
//! begun before a write landed may say what that write changed, and does not count.
//!
//! `acui-panel` (#524 509r2) reads, while the live view shows, the resource readings of the
//! accounts its slot names (`PanelFor`): the one whose picture shows, or the instances of the
//! device whose page shows. Each waits on the fact gate (Runtime
//! `crates/runtime-host/src/host/instance_fact_read.rs` 49-58 at 7c24ffe8), as the fact snapshot
//! does, so neither on the lamp's connection nor behind the slow thread's longer reads: a
//! connection of its own. Each account's `GoalView`, which names its resources, at most once in
//! ten minutes or as the panel is shown anew (`acui_source::workbench::inventory`).
//!
//! Two lines of the technical log are what a limit on reads is checked by: a read
//! that took long, as it happens, and every read's count and longest time at the
//! end of the run (`Tally`).
//!
//! Every time here is the settings file's to change (`acui_model::tuning`, `every`): each
//! read's clock, its clock after a failure and the status's while minimized, the start report's
//! tries, how long an answer counts, and each connection's io timeout. Unless it says otherwise,
//! they are the numbers this table always had.

use std::any::Any;
use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use acui_source::workbench::goals::GoalsRead;
use acui_source::workbench::inventory::PanelRead;
use acui_source::workbench::pack::PacksRead;
use acui_source::workbench::{ConfigRead, ExplainRead, LiveRead, ReadLane, StartRead, TasksRead};
use acui_source::ClientFailure;

use crate::launcher::spawn_worker;
use crate::report;

/// `READS` has one row for each `Read`, in its order: `Tally` counts by it.
const READ_KINDS: usize = 8;

#[rustfmt::skip]
static READS: [Cadence; READ_KINDS] = [
    Cadence { read: Read::Status,  lane: Lane::Live },
    Cadence { read: Read::Explain, lane: Lane::Slow },
    Cadence { read: Read::Config,  lane: Lane::Slow },
    // Once for each owner epoch, when the event loop names it.
    Cadence { read: Read::Start,   lane: Lane::Slow },
    // Only while an account's task list shows: the slot names it (`TasksFor`).
    Cadence { read: Read::Tasks,   lane: Lane::Slow },
    // The same list's switches, while the slot names them too (`List::Tasks`).
    Cadence { read: Read::Packs,   lane: Lane::Slow },
    // Only while an account's Goals tab shows, on the switches' clock (`List::Goals`).
    Cadence { read: Read::Goals,   lane: Lane::Slow },
    // Only while the live view shows the accounts its slot names (`PanelFor`).
    Cadence { read: Read::Panel,   lane: Lane::Panel },
];

/// How often `read` is made by its thread's own clock, by the settings file
/// (`acui_model::tuning`): the status every 3 s, 30 s while minimized and 5 s after a failure; the
/// explanation 15 s, 30 s; the fact snapshot 30 s, 30 s; an account's task list 15 s, 30 s; its
/// switches and its goals 60 s, 60 s; the resource readings 30 s, 60 s, unless it says otherwise.
/// `None`: only when a poke names it, the start report's way.
fn every(read: Read) -> Option<Every> {
    let tuned = acui_model::tuning::get();
    let (shown, minimized, failed) = match read {
        Read::Status => (tuned.status_every(), Some(tuned.status_minimized_every()), tuned.status_retry()),
        Read::Explain => (tuned.explain_every(), None, tuned.explain_retry()),
        Read::Config => (tuned.config_every(), None, tuned.config_retry()),
        Read::Start => return None,
        Read::Tasks => (tuned.tasks_every(), None, tuned.tasks_retry()),
        Read::Packs => (tuned.packs_every(), None, tuned.packs_retry()),
        Read::Goals => (tuned.goals_every(), None, tuned.goals_retry()),
        Read::Panel => (tuned.panel_every(), None, tuned.panel_retry()),
    };
    Some(Every { shown, minimized, failed })
}

/// The accounts whose resource readings the panel's lane reads while the live view shows them
/// (#524 509r2), and `anew`, the event loop's count of the times it named others or the view was
/// shown anew, which has each account's `GoalView` read again. Empty, the read is never due.
pub type PanelFor = Arc<Mutex<Option<Paneled>>>;

/// What the panel's slot names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paneled {
    pub aliases: Vec<String>,
    pub anew: u64,
}

/// The account whose daily task list shows, while it does (UI-3f1), and whether its switches are
/// read (UI-3f2); or whose Goals tab shows (Workflow #455 T1-C), and whether they are read: the
/// event loop writes it, and the slow thread reads it as any of those reads comes due. Empty, none
/// is ever due.
pub type TasksFor = Arc<Mutex<Option<Listed>>>;

/// What the slot names: the account, and which of its tabs shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub alias: String,
    pub list: List,
}

/// Which of an account's tabs the slot names. The daily task list, and whether its switches are
/// read beside it, which they are not in an owner epoch whose Runtime said it has none, but while a
/// read asks it once more; or its goals, and whether they are read, which they are not once the
/// Runtime said it has no such read, until the tab is shown anew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Tasks { packs: bool },
    Goals { read: bool },
}

// How many times in one owner epoch the start report is asked for, and how long after a failure
// it is asked again: `start_report_tries` and `start_report_retry_seconds` (3 and 30 s).
//
// A schedule explanation not read again for `explain_too_old_seconds` (60 s), the cards' or an
// account's task list's, no longer counts as what the schedule says now: at least twice its
// read's time, so a read that waits behind a slow one is not called unreadable. An account's
// switches and its goals likewise after `packs_too_old_seconds` and `goals_too_old_seconds`
// (180 s), at least three of their reads' times. How long after a Runtime said it has no
// switches the list shown anew reads its view once more (`Switches::probe`):
// `packs_probe_after_seconds` (60 s), one of their reads' times; what said so may have been a
// connection that ended just before its answer and was made again in the same owner epoch.

/// A read longer than this leaves a line in the technical log.
const LONG_READ: Duration = secs(2);

/// How long a thread with nothing due sleeps: a window coming back pokes it.
const NOTHING_DUE: Duration = secs(3600);

const fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// One read's place in the table; how often it is made is `every`'s.
struct Cadence {
    read: Read,
    lane: Lane,
}

/// How often a read is made by its thread's own clock.
struct Every {
    /// While the workbench is not minimized.
    shown: Duration,
    /// While it is; `None`: not at all, until a window coming back pokes the thread.
    minimized: Option<Duration>,
    /// How soon after a failed read, while the workbench is not minimized.
    failed: Duration,
}

/// One kind of read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    Status,
    Explain,
    Config,
    Start,
    /// An account's daily task list (UI-3f1).
    Tasks,
    /// That list's switches (UI-3f2).
    Packs,
    /// An account's goals (Workflow #455 T1-C).
    Goals,
    /// The resource readings under the live view (#524 509r2), of every account the slot names.
    Panel,
}

impl Read {
    fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Explain => "schedule explanation",
            Self::Config => "fact snapshot",
            Self::Start => "start report",
            Self::Tasks => "task list",
            Self::Packs => "pack schedule",
            Self::Goals => "goal view",
            Self::Panel => "resource readings",
        }
    }

    /// The thread that makes this read.
    pub fn lane(self) -> Lane {
        READS[self as usize].lane
    }
}

/// One reading thread, with its connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Live,
    Slow,
    Panel,
}

impl Lane {
    /// The thread's name, also what its lines in the technical log are under.
    pub fn name(self) -> &'static str {
        match self {
            Self::Live => "acui-live",
            Self::Slow => "acui-slow",
            Self::Panel => "acui-panel",
        }
    }

    /// The connection's io timeout. The resource readings' is the picture's (`PREVIEW_IO`): on
    /// 12-25 a handset's `PoolView` took 10 to 14 s nine times while the Runtime answered slowly,
    /// and at 10 s each was cut off as `runtime_receipt_header_failed`, its socket's read timing
    /// out before the receipt's deadline (runtime-client b621056f `ipc.rs:245-272`). By the
    /// settings file (`acui_model::tuning`): `io_live_seconds`, `io_slow_seconds` and
    /// `io_panel_seconds`, 5, 20 and 20 s unless it says otherwise.
    fn io(self) -> Duration {
        let tuned = acui_model::tuning::get();
        match self {
            Self::Live => tuned.io_live(),
            Self::Slow => tuned.io_slow(),
            Self::Panel => tuned.io_panel(),
        }
    }
}

/// Reads now, without waiting for their time: every read of the thread its clock makes, only
/// the one named, or an account's tab shown anew: its task list and its switches, or its goals,
/// whichever the slot names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Poke {
    All,
    Only(Read),
    List,
}

impl Poke {
    /// Whether it asks for `read`. The start report is asked for by name only.
    pub fn asks(self, read: Read) -> bool {
        match self {
            Self::All => every(read).is_some(),
            Self::Only(only) => only == read,
            Self::List => matches!(read, Read::Tasks | Read::Packs | Read::Goals),
        }
    }
}

/// What a read came to, for the event loop.
pub enum Landing {
    Live(LiveRead),
    Explain(Result<ExplainRead, ClientFailure>),
    Config(Result<ConfigRead, ClientFailure>),
    Start(Result<StartRead, ClientFailure>),
    /// Of the account the slot named: a failure says which, as an answer does.
    Tasks { alias: String, read: Result<TasksRead, ClientFailure> },
    /// The same account's switches, likewise.
    Packs { alias: String, read: Result<PacksRead, ClientFailure> },
    /// The goals of the account the slot named, likewise.
    Goals { alias: String, read: Result<GoalsRead, ClientFailure> },
    /// The resource readings of each account the panel's slot named, in its order.
    Panel(Vec<(String, Result<PanelRead, ClientFailure>)>),
    /// The read panicked: the panic's message, for the log.
    Panicked { read: Read, message: String },
}

impl Landing {
    fn failed(&self) -> bool {
        if let Self::Panel(reads) = self {
            return reads.iter().any(|(_, read)| read.is_err());
        }
        !matches!(
            self,
            Self::Live(LiveRead::Read(_))
                | Self::Explain(Ok(_))
                | Self::Config(Ok(_))
                | Self::Start(Ok(_))
                | Self::Tasks { read: Ok(_), .. }
                | Self::Packs { read: Ok(_), .. }
                | Self::Goals { read: Ok(_), .. }
        )
    }
}

/// How many of each read this run made, and the longest each took.
#[derive(Default)]
pub struct Tally {
    reads: [ReadTally; READ_KINDS],
}

#[derive(Default)]
struct ReadTally {
    count: AtomicU64,
    longest_ms: AtomicU64,
    /// #524 509r2: all of them, for their mean.
    total_ms: AtomicU64,
}

impl Tally {
    fn note(&self, read: Read, took: Duration) {
        let tally = &self.reads[read as usize];
        tally.count.fetch_add(1, Ordering::SeqCst);
        let took = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
        tally.longest_ms.fetch_max(took, Ordering::SeqCst);
        tally.total_ms.fetch_add(took, Ordering::SeqCst);
    }

    /// The line the technical log gets at the end of the run.
    pub fn line(&self) -> String {
        let reads: Vec<String> = READS
            .iter()
            .map(|cadence| {
                let tally = &self.reads[cadence.read as usize];
                let count = tally.count.load(Ordering::SeqCst);
                let mean = tally.total_ms.load(Ordering::SeqCst).checked_div(count).unwrap_or(0);
                format!(
                    "{}: {} reads, longest {} ms, mean {} ms",
                    cadence.read.name(),
                    count,
                    tally.longest_ms.load(Ordering::SeqCst),
                    mean,
                )
            })
            .collect();
        reads.join("; ")
    }
}

/// One read's clock on its thread.
struct Due {
    cadence: &'static Cadence,
    last: Option<Instant>,
    failed: bool,
    poked: bool,
}

impl Due {
    /// When this read is next due; `None` while the table stops it. A poke waits
    /// out a stop: the window coming back reads it anyway. One without a clock is due
    /// only when poked, minimized or not. The task list's is never due while no account's
    /// list shows (`listed`), poked or not: it waits for one; nor are its switches' while the
    /// slot does not name them, nor an account's goals while the slot does not name them, nor the
    /// resource readings while the panel's slot names no account (`paneled`).
    fn at(
        &self,
        shown: bool,
        listed: Option<&Listed>,
        paneled: bool,
        now: Instant,
    ) -> Option<Instant> {
        let named = |list: List| listed.is_some_and(|listed| listed.list == list);
        let waits = match self.cadence.read {
            Read::Tasks => !listed.is_some_and(|listed| matches!(listed.list, List::Tasks { .. })),
            Read::Packs => !named(List::Tasks { packs: true }),
            Read::Goals => !named(List::Goals { read: true }),
            Read::Panel => !paneled,
            Read::Status | Read::Explain | Read::Config | Read::Start => false,
        };
        if waits {
            return None;
        }
        let Some(clock) = every(self.cadence.read) else {
            return self.poked.then_some(now);
        };
        let pace = match (shown, self.failed) {
            (true, false) => clock.shown,
            (true, true) => clock.failed,
            (false, _) => clock.minimized?,
        };
        match self.last {
            Some(last) if !self.poked => Some(last + pace),
            _ => Some(now),
        }
    }
}

/// `lane`'s thread: the sender is what keeps it reading.
/// What a reading thread is handed: the installation folder this run checks its Runtime against
/// (`Launcher::checked_root`: in root mode the root, from acui.toml a standard pair's; only its
/// own manifest lets the status ask the pause deadlines and the standbys), whether the workbench
/// shows, the slots the event loop names accounts in, the reads' tally and the count of writes
/// landed.
pub struct Shared {
    pub checked_root: Option<PathBuf>,
    pub shown: Arc<AtomicBool>,
    pub tasks_for: TasksFor,
    pub panel_for: PanelFor,
    pub tally: Arc<Tally>,
    pub write_gen: Arc<AtomicU64>,
}

pub fn spawn(lane: Lane, root: PathBuf, shared: Shared) -> io::Result<Sender<Poke>> {
    let (sender, commands) = mpsc::channel();
    spawn_worker(lane.name(), move || run(lane, root, &commands, &shared))?;
    Ok(sender)
}

fn run(lane: Lane, root: PathBuf, commands: &Receiver<Poke>, shared: &Shared) {
    let Shared { checked_root, shown, tasks_for, panel_for, tally, write_gen } = shared;
    let mut connection = ReadLane::new(root.clone(), lane.io());
    let mut plan: Vec<Due> = READS
        .iter()
        .filter(|cadence| cadence.lane == lane)
        .map(|cadence| Due { cadence, last: None, failed: false, poked: false })
        .collect();
    // The account the task list's and its switches' reads are of as they come due; none, they do
    // not come due. Likewise the accounts of the resource readings.
    let listed = || tasks_for.lock().unwrap_or_else(|held| held.into_inner()).clone();
    let paneled = || panel_for.lock().unwrap_or_else(|held| held.into_inner()).clone();
    loop {
        let now = Instant::now();
        let is_shown = shown.load(Ordering::SeqCst);
        let is_listed = listed();
        let is_paneled = paneled().is_some();
        let next = plan
            .iter()
            .filter_map(|due| due.at(is_shown, is_listed.as_ref(), is_paneled, now))
            .min();
        let wait = next.map_or(NOTHING_DUE, |at| at.saturating_duration_since(now));
        match commands.recv_timeout(wait) {
            Ok(poke) => mark(&mut plan, poke),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Pokes queued behind that one ask for their reads in the same round.
        loop {
            match commands.try_recv() {
                Ok(poke) => mark(&mut plan, poke),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        // Each read due at most once a round, the next one picked anew before each: a poke that
        // came while a read went counts in this round, and a poke of the list (its tab shown, an
        // account picked) is read before any other read due, so that the page a person looks at
        // is the first read, not one after the cards' schedule.
        let mut done = vec![false; plan.len()];
        loop {
            loop {
                match commands.try_recv() {
                    Ok(poke) => mark(&mut plan, poke),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            let now = Instant::now();
            let listed_now = listed();
            let paneled_now = paneled();
            let shown_now = shown.load(Ordering::SeqCst);
            let next = (0..plan.len())
                .filter(|&at| !done[at])
                .filter(|&at| {
                    plan[at]
                        .at(shown_now, listed_now.as_ref(), paneled_now.is_some(), now)
                        .is_some_and(|due_at| due_at <= now)
                })
                .min_by_key(|&at| {
                    let first = plan[at].poked && Poke::List.asks(plan[at].cadence.read);
                    (!first, at)
                });
            let Some(at) = next else {
                break;
            };
            done[at] = true;
            let due = &mut plan[at];
            let read = due.cadence.read;
            // Before the read: the event loop lets it go if a write lands meanwhile.
            let generation = write_gen.load(Ordering::SeqCst);
            let asked = listed_now.as_ref().map(|listed| listed.alias.as_str());
            let landing = match catch_unwind(AssertUnwindSafe(|| {
                read_on(read, &mut connection, asked, paneled_now.as_ref(), checked_root.as_deref())
            })) {
                Ok(landing) => landing,
                Err(panic) => {
                    connection = ReadLane::new(root.clone(), lane.io());
                    Landing::Panicked { read, message: panic_message(&*panic) }
                }
            };
            let took = now.elapsed();
            tally.note(read, took);
            if took >= LONG_READ {
                // A goal read says where its time went, step by step.
                let steps = match read {
                    Read::Goals => connection.goal_steps_line(),
                    _ => String::new(),
                };
                let line = format!("{} took {} ms{steps}", read.name(), took.as_millis());
                report::log_quiet(lane.name(), &line);
            }
            due.last = Some(Instant::now());
            due.failed = landing.failed();
            due.poked = false;
            report::post(lane.name(), move || super::landed(landing, generation));
        }
    }
}

/// The reads of `plan` that `poke` asks for are due now.
fn mark(plan: &mut [Due], poke: Poke) {
    for due in plan {
        due.poked |= poke.asks(due.cadence.read);
    }
}

/// `read` on `connection`; the task list's, its switches' and the goals' of the account `listed`
/// names, which it always does when any of those reads is due (`Due::at`): an empty alias would be
/// refused as no alias at all. The resource readings of each account `paneled` names, one after
/// the other.
fn read_on(
    read: Read,
    connection: &mut ReadLane,
    listed: Option<&str>,
    paneled: Option<&Paneled>,
    checked_root: Option<&Path>,
) -> Landing {
    match read {
        Read::Status => Landing::Live(connection.read_live(checked_root, &mut |why| {
            report::log(Lane::Live.name(), why);
        })),
        Read::Explain => Landing::Explain(connection.read_explain()),
        Read::Config => Landing::Config(connection.read_config()),
        Read::Start => Landing::Start(connection.read_start()),
        Read::Tasks => {
            let alias = listed.unwrap_or_default();
            Landing::Tasks { alias: alias.to_owned(), read: connection.read_tasks(alias) }
        }
        Read::Packs => {
            let alias = listed.unwrap_or_default();
            Landing::Packs { alias: alias.to_owned(), read: connection.read_packs(alias) }
        }
        Read::Goals => {
            let alias = listed.unwrap_or_default();
            Landing::Goals { alias: alias.to_owned(), read: connection.read_goals(alias) }
        }
        Read::Panel => Landing::Panel(
            paneled
                .map(|paneled| {
                    let anew = paneled.anew;
                    // #524 509v: one application's pools a tick, in turn, the one in view first.
                    let pools = connection.pools_now(&paneled.aliases);
                    paneled
                        .aliases
                        .iter()
                        .map(|alias| {
                            let asked = pools.as_deref() == Some(alias.as_str());
                            (alias.clone(), connection.read_panel(alias, anew, asked))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        ),
    }
}

/// A panic's message when it gave one as text.
pub fn panic_message(panic: &(dyn Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "-".to_owned())
}
