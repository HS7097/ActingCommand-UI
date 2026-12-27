// SPDX-License-Identifier: GPL-3.0-only
//! The console's panel "add an instance" (Workflow #492 slices C2 and D2), in the main page's place
//! while it is open: "+ Add Instance" opens it. What it shows is
//! `acui_source::add_instance::read_panel`'s, read on a thread of its own as the panel opens and as
//! "read again" is pressed, never on a clock, and one read at a time: the window's thread never
//! waits for it, and a panel opened again while a read is out shows that read when it comes. What
//! the console knows of its Runtime goes into the read (`RuntimeNow`): whether this console is
//! starting or unlocking it, else the newest `Status` read, with its pid and every pause it shows,
//! and the idle action in effect of the newest fact snapshot. Each read that fails is in the
//! technical log once (`read_panel` logs it), and so is the journal of each installer operation
//! the panel names, which is where it sends a person to look, with the journal's file.
//!
//! What a person picks stays here, across reads while it can still be picked: the emulator, the
//! game and its server, the game and the server picked before a person does when each is the only
//! one; the name, the one offered (`offered_alias`) until a person types one, checked as it is
//! typed (`alias_trouble`); and under "advanced" the touch and capture backends, the game's own
//! pair until a person picks one, checked as they are picked (`backend_problem`).
//!
//! **The add** (slice D2): its button sends at one press, with no confirmation (#492, the owner's
//! "one press does it"), and beside it is what that press does, by the way the read foretold
//! (`Route`): no restart and the other applications running on; the others held and the Runtime
//! restarted; or the file alone, the new application written to start paused. It can be pressed
//! only on the newest read, with no read out and none since an add was pressed, every prerequisite
//! met (`Panel::blocker`), the idle action passing for the game and server picked
//! (`Panel::idle_gate_for`), and the name and the backends right; and it is sent only while the
//! Runtime's state is still the one the read found, and once this console holds the root's add
//! mutex (`hold_add_mutex`), which another console's read sees, until the add is over. It runs on a
//! thread of its own (`ADD_THREAD`, `acui_source::add_instance::run_add`), with `--like` the
//! sibling `Panel::like_for` names; meanwhile the panel says what it adds, since when, its steps and
//! how long it may take, and reads nothing. What it came to stays until the next press: one plain
//! sentence (`AddResult::said`); for an add not checked (`post_check_failed`) the Lab's own words
//! alone, unless it has a sentence too (the new application not paused yet), and under every other
//! result but an add the Lab's outcome, message and next steps as it wrote them; under an
//! interrupted add, "read again", whose read runs `op status` and names the operation and its
//! journal. The press, the Lab's command line and whole answer, and what it came to are in the
//! technical log.
//!
//! **After an add** (slice E2): what one leaves, dealt with by one button under the lines on an
//! earlier add left unfinished, again at one press with no confirmation, and what it does beside it.
//! Which is offered, one at a time, and when it can be pressed is `acui_source::add_recover`'s, held by
//! its tests:
//!
//! - "Finish the operation" (`acui_source::add_instance::run_finish`): for an add the read found
//!   interrupted (`LeftAdd::Interrupted`); for an add, or a release of an add's hold, that a read
//!   finds stopped half-way or ended and not wrapped up, whoever pressed it and whether this console
//!   was opened again since (`acui_source::add_instance::panel_runs`); and for an operation that an
//!   add, a release or a finish of this run answered interrupted, until a read shows it unfinished
//!   no more. Never for one that runs or may run (`LeftAdd::Running`, `LeftAdd::Unsure`).
//! - "Release the other applications" (`run_release`): for a hold the read found
//!   (`LeftAdd::release`; with the Runtime stopped, the one the add's journal leaves), or that the
//!   add that just ended says stays (`AddResult::release`). Not beside an operation to finish: the
//!   Lab refuses to release beside one.
//!
//! Either can be pressed only on the newest read, with no read and no run out and nothing pressed
//! since (`Recovery::ready`); the release only while the Runtime answers, as it did at that read, and
//! with it stopped the panel says to start it from the top bar first. The newest `Status` at the
//! press (`Model::status_seen`) settles whether the new application is paused before the others are
//! released. It runs as the add does, on a thread of its own (`RECOVER_THREAD`) with the root's add
//! mutex held; meanwhile the panel says what runs and since when, and reads nothing. Afterwards it
//! shows its sentences (`said`) and the Lab's own words under them, whose next steps are shown and
//! never run, and waits for another read. Nothing here undoes an operation, replaces or restores a
//! configuration or starts the Runtime, and the one application it removes is the one its own last
//! add wrote (below).
//!
//! **Undoing an add** (slice E4): once an add of this console ends with the new application in the
//! configuration (`AddResult::in_configuration`), "Hold to Undo This Add" is offered for that
//! application alone, until the panel closes or another add starts (an undo still out keeps it until
//! the next close, so that what it came to is seen). It acts only when held, since it writes, and
//! sends at that hold with no confirmation: `acui_source::add_instance::run_remove`, the Lab's
//! `instance remove` of that application, run as a release is, on a thread of its own
//! (`UNDO_THREAD`) with the root's add mutex held, never ended. When it can be held is
//! `acui_source::add_recover`'s (`Recovery::undo_ready`, held by its tests): on the newest read, with
//! nothing out and nothing pressed since, the Runtime answering now and at that read, and that read's
//! configuration still having the application, with no installer operation unfinished. Under the
//! button, while it runs, what runs and since when; then its sentences (`RemoveRun::said`: every
//! refusal in words, its code beside them) and the Lab's own words, whose next steps (`config
//! replace`, `op resume`, `release-hold`) are shown and never run. One hold sends one run: nothing is
//! retried or followed up, and the panel then reads again by itself.

use std::any::Any;
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use acui_source::add_instance::{
    alias_trouble, backend_problem, hold_add_mutex, offered_alias, phones_not_here, read_panel,
    like_member_said, run_add, run_finish, run_release, run_remove, starts_emulator_said, AddPath,
    AddRequest, AddResult, AddRun, Ask, EmulatorRow, FinishResult, FinishRun, GameChoice, Gate,
    HeldMutex, HoldAfter, Item, LabWords, Lang, LeftAdd, Online, Panel, Pending, Release,
    ReleaseResult, ReleaseRun, RemoveResult, RemoveRun, Route, RuntimeNow, Said, Take, ADD_TIMEOUT,
    CAPTURE_BACKENDS, DEFAULT_BACKEND, TOUCH_BACKENDS,
};
use acui_source::add_recover::{Act, RecoverOff, Recovery};
use acui_source::install_guard::InstallState;
use serde_json::Value;
use slint::SharedString;

use super::model::{Link, Model};
use super::paint::{now_ms, put_text, sync};
use crate::install::ToolIssue;
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, outcome_short, Labels, Language};
use crate::ui::Ui;
use crate::{AddChoice, AddPanelData};

/// The thread a read runs on, and what the technical log's lines of the panel are under.
pub const THREAD: &str = "acui-add-instance";

/// The thread an add runs on (slice D2), and what the technical log's lines of the add are under.
pub const ADD_THREAD: &str = "acui-add-instance-run";

/// The thread a release or a finish runs on (slice E2), and what the technical log's lines of it are
/// under.
pub const RECOVER_THREAD: &str = "acui-add-instance-recover";

/// The thread an undo of an add runs on (slice E4), and what the technical log's lines of it are
/// under.
pub const UNDO_THREAD: &str = "acui-add-instance-undo";

/// The kind of an add's own operation, the one that writes the configuration: the only kind
/// `acui_source::add_instance` takes for an add's.
const ADD_KIND: &str = "config_replace";

/// The panel: whether it shows, the read out and the newest that came, and what a person picked on
/// it; the add, the release or the finish out, and what the last one came to; what it said is left.
/// In the workbench's `Model`, beside the rest of what the workbench shows.
#[derive(Default)]
pub struct AddPanel {
    open: bool,
    /// How many reads were asked for this run: each is told by its number.
    asked: u64,
    /// The read out, by its number: at most one.
    out: Option<u64>,
    /// The newest read that came, or why none did: no thread to read on, or it panicked.
    read: Option<Result<Panel, String>>,
    picks: Picks,
    /// How many times "add", "release" or "finish" was pressed this run: each is told by its number.
    pressed: u64,
    /// The add out: at most one, and never beside a release or a finish. No read is asked while it is.
    adding: Option<Adding>,
    /// The release or the finish out (slice E2), likewise.
    recovering: Option<Recovering>,
    /// What the last of them came to, kept until the next press.
    added: Option<Added>,
    /// One of them was pressed since the newest read came: none can be pressed before another read.
    stale: bool,
    /// The hold that the last add said stays, or that a release was pressed for, until it is off or a
    /// read shows the Runtime without it.
    hold: Option<Release>,
    /// The operation that a run here answered interrupted, or that a finish was pressed for, until it
    /// is finished or a read shows it unfinished no more.
    interrupted: Option<String>,
    /// "Hold to Undo This Add" (slice E4): the application the last add of this console wrote into
    /// the configuration, and what its last hold came to; from that add's end until the panel closes
    /// with no undo out, or another add starts.
    undo: Option<Undo>,
    /// The undo out: at most one, and never beside an add, a release or a finish.
    undoing: Option<Undoing>,
}

/// What "Hold to Undo This Add" takes out of the configuration, and what its last hold came to.
struct Undo {
    alias: String,
    came: Option<UndoCame>,
}

/// An undo out: its number, the application it takes out, and since when.
struct Undoing {
    seq: u64,
    alias: String,
    since_ms: u64,
}

/// What a hold of "Hold to Undo This Add" came to.
enum UndoCame {
    /// Not sent: why, in both languages.
    NotSent(Said),
    /// Sent: what `run_remove` came to.
    Run(RemoveRun),
    /// The thread that ran it panicked: whether it was done is not known.
    Panicked(String),
}

/// An add out: its number, what it adds (the name, the emulator, the game's name), the way it was
/// foretold to go, whether the sibling it copies starts its emulator, and since when.
struct Adding {
    seq: u64,
    alias: String,
    index: u16,
    game: String,
    route: Route,
    starts_emulator: bool,
    since_ms: u64,
}

/// Which of the panel's presses that run the Lab on the installation.
#[derive(Clone, Copy)]
enum Kind {
    Add,
    Release,
    Finish,
}

impl Kind {
    /// What the technical log's lines of it are under, and the thread it runs on.
    fn thread(self) -> &'static str {
        match self {
            Self::Add => ADD_THREAD,
            Self::Release | Self::Finish => RECOVER_THREAD,
        }
    }

    /// Its name in the technical log.
    fn word(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Release => "release",
            Self::Finish => "finish",
        }
    }
}

/// Which press `act` is.
fn kind_of(act: &Act) -> Kind {
    match act {
        Act::Release(_) => Kind::Release,
        Act::Finish(_) => Kind::Finish,
    }
}

/// What `act` sends, for the log.
fn act_line(act: &Act) -> String {
    match act {
        Act::Release(release) => format!(
            "the hold {}, the new application {}",
            release.reason,
            release.new_alias.as_deref().unwrap_or("(not known)")
        ),
        Act::Finish(id) => format!("the operation {id}"),
    }
}

/// A release or a finish out: its number, what it does, the new application when it is paused before
/// the others are released, and since when.
struct Recovering {
    seq: u64,
    act: Act,
    pausing: Option<String>,
    since_ms: u64,
}

/// What a release or a finish came to.
enum Recovered {
    Release(ReleaseRun),
    Finish(FinishRun),
}

/// How a result shows: plain, in amber, in red.
#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Plain,
    Warning,
    Failed,
}

impl Recovered {
    /// The console's sentences for it.
    fn said(&self) -> Said {
        match self {
            Self::Release(run) => run.said(),
            Self::Finish(run) => run.said(),
        }
    }

    /// The Lab's own words, when it answered.
    fn lab(&self) -> Option<&LabWords> {
        match self {
            Self::Release(run) => run.lab(),
            Self::Finish(run) => run.lab(),
        }
    }

    /// Plain when nothing is left to look at: the others released, or the operation finished, checked
    /// and holding nothing. Amber for an operation finished all the same: not checked, its hold on or
    /// not told, or the former configuration back in place. Red for every other end.
    fn tone(&self) -> Tone {
        match self {
            Self::Release(ReleaseRun::Ran { result: ReleaseResult::Released { .. }, .. }) => Tone::Plain,
            Self::Release(_) => Tone::Failed,
            Self::Finish(FinishRun::Ran { result, .. }) => match result {
                FinishResult::Finished { unchecked: false, hold: HoldAfter::NotHeld, .. } => Tone::Plain,
                FinishResult::Returned { config_restored: Some(false), .. } => Tone::Failed,
                FinishResult::Finished { .. } | FinishResult::Returned { .. } => Tone::Warning,
                FinishResult::Ended { .. }
                | FinishResult::NotResumed { .. }
                | FinishResult::Interrupted { .. }
                | FinishResult::Unknown { .. } => Tone::Failed,
            },
            Self::Finish(FinishRun::NotRun(_) | FinishRun::LeftRunning { .. }) => Tone::Failed,
        }
    }

    /// Whether it stopped half-way itself.
    fn interrupted(&self) -> bool {
        matches!(
            self,
            Self::Release(ReleaseRun::Ran { result: ReleaseResult::Interrupted { .. }, .. })
                | Self::Finish(FinishRun::Ran { result: FinishResult::Interrupted { .. }, .. })
        )
    }

    /// What it came to, for the log.
    fn line(&self) -> String {
        match self.lab() {
            Some(lab) => format!("{}; the Lab's outcome: {}", self.said(), lab.outcome),
            None => self.said().to_string(),
        }
    }
}

/// What the last press came to: which it was, and for an add whether the sibling it copied starts its
/// emulator.
struct Added {
    kind: Kind,
    starts_emulator: bool,
    came: Came,
}

enum Came {
    /// Not sent: why, in both languages.
    NotSent(Said),
    /// Sent: what `run_add` came to.
    Run(AddRun),
    /// Sent: what `run_release` or `run_finish` came to.
    Recovered(Recovered),
    /// The thread that ran it panicked: whether it was done is not known.
    Panicked(String),
}

impl AddPanel {
    /// The newest read that came, if it came.
    fn panel(&self) -> Option<&Panel> {
        self.read.as_ref()?.as_ref().ok()
    }

    /// Whether an add, a release, a finish or an undo is out.
    fn busy(&self) -> bool {
        self.adding.is_some() || self.recovering.is_some() || self.undoing.is_some()
    }

    /// What `acui_source::add_recover` decides on.
    fn recovery(&self) -> Recovery<'_> {
        Recovery {
            running: self.busy(),
            reading: self.out.is_some(),
            stale: self.stale,
            read: self.panel(),
            hold: self.hold.as_ref(),
            interrupted: self.interrupted.as_deref(),
        }
    }

    /// After a read: the hold goes once the Runtime's pauses show it no more, and the interrupted
    /// operation once it is unfinished no more. A read that cannot tell keeps them.
    fn settle_left(&mut self, panel: &Panel) {
        if let RuntimeNow::Online(Online { pauses: Ok(pauses), .. }) = &panel.runtime {
            let on = |hold: &Release| pauses.iter().any(|pause| pause.reason == hold.reason);
            self.hold = self.hold.take().filter(on);
        }
        let unfinished = match &panel.pending {
            Ok(Pending::None) => None,
            Ok(
                Pending::Running { operation, .. }
                | Pending::MaybeRunning { operation, .. }
                | Pending::StoppedHalfway { operation, .. }
                | Pending::Ended { operation, .. },
            ) => Some(operation.operation_id.as_str()),
            Ok(Pending::Changing) | Err(_) => return,
        };
        if self.interrupted.as_deref() != unfinished {
            self.interrupted = None;
        }
    }

    /// After a release or a finish: what it says is left, or is no more.
    fn left_by(&mut self, run: &Recovered) {
        match run {
            Recovered::Release(ReleaseRun::Ran { result, .. }) => match result {
                ReleaseResult::Released { .. } => self.hold = None,
                ReleaseResult::Interrupted { operation_id: Some(id), .. } => {
                    self.interrupted = Some(id.clone());
                }
                ReleaseResult::Interrupted { operation_id: None, .. }
                | ReleaseResult::StillHeld { .. }
                | ReleaseResult::Unknown { .. } => {}
            },
            // Nothing was released, or whether it was is not known.
            Recovered::Release(_) => {}
            Recovered::Finish(FinishRun::Ran { result, .. }) => {
                if matches!(
                    result,
                    FinishResult::Finished { .. } | FinishResult::Returned { .. } | FinishResult::Ended { .. }
                ) {
                    self.interrupted = None;
                }
                if result.hold() == Some(&HoldAfter::NotHeld) {
                    self.hold = None;
                }
            }
            // Its Lab may still be at work on the operation: no button for it till a read finds it
            // interrupted.
            Recovered::Finish(FinishRun::LeftRunning { .. }) => self.interrupted = None,
            Recovered::Finish(FinishRun::NotRun(_)) => {}
        }
    }
}

/// What a person picked; `None` where nothing is, or what was picked can no longer be.
#[derive(Default)]
struct Picks {
    /// The emulator, by its MuMu index.
    emulator: Option<u16>,
    /// The game, by its folder.
    game: Option<String>,
    /// Its server, by its key.
    server: Option<String>,
    /// The name as typed; `None` until a person types one, while the one offered shows.
    alias: Option<String>,
    /// The backends picked under "advanced"; `None` while the game's own shows.
    touch: Option<String>,
    capture: Option<String>,
    /// "Advanced" is open.
    advanced: bool,
}

impl Picks {
    /// After a read: what was picked and can no longer be is let go, and a game and a server that
    /// are the only ones are picked.
    fn settle(&mut self, panel: &Panel) {
        if !self.emulator.is_some_and(|index| emulator_free(panel, index)) {
            self.emulator = None;
        }
        if self.game.as_deref().and_then(|folder| game_of(panel, folder)).is_none() {
            self.game = panel.only_game().map(|game| game.game.clone());
        }
        self.settle_server(panel);
    }

    /// The server, once the game may have changed: the one picked while the game offers it, else
    /// the game's only one.
    fn settle_server(&mut self, panel: &Panel) {
        let Some(game) = self.game.as_deref().and_then(|folder| game_of(panel, folder)) else {
            self.server = None;
            return;
        };
        let offered = self
            .server
            .as_deref()
            .is_some_and(|server| game.servers.iter().any(|choice| choice.server == server));
        if !offered {
            self.server = game.only_server().map(|choice| choice.server.clone());
        }
    }
}

/// Whether the emulator of MuMu index `index` can be picked: listed, and nobody's.
fn emulator_free(panel: &Panel, index: u16) -> bool {
    panel
        .emulators
        .as_ref()
        .is_ok_and(|rows| rows.iter().any(|row| row.index == index && row.take == Take::Free))
}

/// The game of folder `folder`, when it can be picked.
fn game_of<'a>(panel: &'a Panel, folder: &str) -> Option<&'a GameChoice> {
    let games = panel.games.as_ref().ok()?;
    games.iter().find(|game| game.game == folder && game.blocked.is_none())
}

/// Why there is no installation folder for the panel: the console's settings cannot be read (the
/// red bar above says why), or which check the workbench's tools make of them failed.
enum NoRoot {
    Settings,
    Tools(ToolIssue),
}

/// The installation folder whose Lab the panel reads and adds with: the one the console's paths
/// lead to, as the workbench's tools find it (`Launcher::tool_paths`, which checks the
/// configuration is `<root>\actingd.config.json` and the program is under `<root>\runtime\`): a
/// console opened from an installation folder, or one whose settings name an installation's
/// Runtime and configuration (the owner's console, which the 12-18 walk of #467 found had no
/// folder by the root-mode one alone). Else which check failed: "+ Add Instance" is off, and the
/// note under it says which.
fn install_root(ui: &Ui) -> Result<PathBuf, NoRoot> {
    let launcher = ui.launcher.as_ref().map_err(|_| NoRoot::Settings)?;
    launcher.tool_paths().map(|paths| paths.root).map_err(NoRoot::Tools)
}

/// The note under an "+ Add Instance" that is off: which of [`NoRoot`].
fn no_root_text(why: &NoRoot, labels: &Labels) -> String {
    match why {
        NoRoot::Settings => labels.add_no_settings.to_owned(),
        NoRoot::Tools(ToolIssue::NoActingdExe) => labels.add_no_exe.to_owned(),
        NoRoot::Tools(ToolIssue::NoActingdConfig) => labels.add_no_config.to_owned(),
        NoRoot::Tools(ToolIssue::NotUnderRuntime(exe)) => {
            fill(labels.add_not_under_runtime, &[&exe.display().to_string()])
        }
        NoRoot::Tools(ToolIssue::OtherConfig { config, expected }) => fill(
            labels.add_other_config,
            &[&config.display().to_string(), &expected.display().to_string()],
        ),
    }
}

/// "+ Add Instance": the panel opens, and reads unless a read is out.
pub fn opened(ui: &Ui) {
    if install_root(ui).is_err() {
        return;
    }
    ui.model.borrow_mut().add_panel_mut().open = true;
    ask(ui);
    paint(ui);
}

/// "Close": what was read and picked stays for the next time it opens, which reads again. "Hold to
/// Undo This Add" goes, unless its undo is still out: then it stays with what that came to until the
/// next close.
pub fn closed(ui: &Ui) {
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        state.open = false;
        if state.undoing.is_none() {
            state.undo = None;
        }
    }
    paint(ui);
}

/// "Read again", unless a read is out.
pub fn reread(ui: &Ui) {
    ask(ui);
    paint(ui);
}

/// An emulator's row picked, by its index: only one that can be.
pub fn emulator_picked(ui: &Ui, key: &str) {
    let Ok(index) = key.parse::<u16>() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if state.panel().is_some_and(|panel| emulator_free(panel, index)) {
            state.picks.emulator = Some(index);
        }
    }
    paint(ui);
}

/// A game's row picked, by its folder: only one that can be. Another game lets its server go.
pub fn game_picked(ui: &Ui, key: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let AddPanel { read, picks, .. } = model.add_panel_mut();
        if let Some(Ok(panel)) = read.as_ref() {
            if game_of(panel, key).is_some() && picks.game.as_deref() != Some(key) {
                picks.game = Some(key.to_owned());
                picks.server = None;
                picks.settle_server(panel);
            }
        }
    }
    paint(ui);
}

/// A server picked, by its key: only one the game picked offers.
pub fn server_picked(ui: &Ui, key: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let AddPanel { read, picks, .. } = model.add_panel_mut();
        if let Some(Ok(panel)) = read.as_ref() {
            let game = picks.game.as_deref().and_then(|folder| game_of(panel, folder));
            if game.is_some_and(|game| game.servers.iter().any(|choice| choice.server == key)) {
                picks.server = Some(key.to_owned());
            }
        }
    }
    paint(ui);
}

/// The name, as typed: checked at once, and kept over the one offered from now on.
pub fn alias_edited(ui: &Ui, text: &str) {
    ui.model.borrow_mut().add_panel_mut().picks.alias = Some(text.to_owned());
    paint(ui);
}

/// "Advanced" opened or closed.
pub fn advanced_toggled(ui: &Ui) {
    {
        let mut model = ui.model.borrow_mut();
        let picks = &mut model.add_panel_mut().picks;
        picks.advanced = !picks.advanced;
    }
    paint(ui);
}

/// A touch backend picked, by its index among those an emulator takes.
pub fn touch_picked(ui: &Ui, index: i32) {
    let Some(backend) = usize::try_from(index).ok().and_then(|at| TOUCH_BACKENDS.get(at)) else {
        return;
    };
    ui.model.borrow_mut().add_panel_mut().picks.touch = Some((*backend).to_owned());
    paint(ui);
}

/// A capture backend picked, likewise.
pub fn capture_picked(ui: &Ui, index: i32) {
    let Some(backend) = usize::try_from(index).ok().and_then(|at| CAPTURE_BACKENDS.get(at)) else {
        return;
    };
    ui.model.borrow_mut().add_panel_mut().picks.capture = Some((*backend).to_owned());
    paint(ui);
}

/// A read, on a thread of its own, unless one is out or a run is: of the installation folder, with
/// what the console knows of the Runtime now. A thread that does not start is the read's answer,
/// and in the log.
fn ask(ui: &Ui) {
    let Ok(root) = install_root(ui) else {
        return;
    };
    let runtime = runtime_now(ui);
    let seq = {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if state.out.is_some() || state.busy() {
            return;
        }
        state.asked += 1;
        state.out = Some(state.asked);
        state.asked
    };
    report::log_quiet(THREAD, &format!("read {seq} asked: {}", runtime_line(&runtime)));
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let asked = Ask { root: &root, runtime, adding_here: false };
        let read = catch_unwind(AssertUnwindSafe(|| {
            read_panel(&asked, &mut |said: Said| report::log(THREAD, &said.to_string()))
        }))
        .map_err(|panic| panic_text(&*panic));
        let took = started.elapsed();
        report::post(THREAD, move || landed(seq, read, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        report::log(THREAD, &format!("read {seq}: no thread to read on: {why}"));
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        state.out = None;
        state.read = Some(Err(why));
    }
}

/// A read is over, on the event loop: the log gets which prerequisite it found first and the
/// journal of each installer operation it names; what was picked and can no longer be goes, and so
/// does what a run said was left and the read shows gone; the panel's buttons may be pressed on it.
fn landed(seq: u64, read: Result<Panel, String>, took: Duration) {
    let Some(ui) = crate::ui::current() else {
        return;
    };
    let ms = took.as_millis();
    let counted = {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        let counted = state.out == Some(seq);
        if counted {
            state.out = None;
        }
        counted
    };
    if !counted {
        report::log_quiet(THREAD, &format!("read {seq} came ({ms} ms) when it was not out: let go"));
        return;
    }
    match &read {
        Ok(panel) => {
            report::log_quiet(THREAD, &format!("read {seq} came ({ms} ms): {}", blocker_line(panel)));
            for named in named_operations(panel) {
                if let Some(journal) = named.journal {
                    let kind = named.kind.unwrap_or("of a kind not read");
                    let line = format!(
                        "installer operation {} ({kind}) is not wrapped up; its journal: {journal}",
                        named.id
                    );
                    report::log(THREAD, &line);
                }
            }
        }
        Err(why) => report::log(THREAD, &format!("read {seq} panicked ({ms} ms): {why}")),
    }
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if let Ok(panel) = &read {
            state.picks.settle(panel);
            state.settle_left(panel);
        }
        state.read = Some(read);
        state.stale = false;
    }
    paint(&ui);
    ui.paint_log_notes();
}

/// What the console knows of its Runtime now, for a read.
fn runtime_now(ui: &Ui) -> RuntimeNow {
    let busy = ui
        .launcher
        .as_ref()
        .is_ok_and(|launcher| launcher.starting() || launcher.unlocking());
    if busy {
        return RuntimeNow::Starting;
    }
    let model = ui.model.borrow();
    match model.link() {
        Link::Unknown => RuntimeNow::Unknown,
        Link::Online { pid, .. } => RuntimeNow::Online(Online {
            pid: *pid,
            idle_action: idle_in_effect(&model),
            pauses: Ok(model.pauses_seen()),
        }),
        Link::Absent(_) => RuntimeNow::Stopped,
        Link::NoAnswer(_) => RuntimeNow::NoAnswer,
        Link::Trouble(_) => RuntimeNow::Trouble,
        Link::NotThisRoot => RuntimeNow::NotThisRoot,
        Link::ThreadFailed => RuntimeNow::ThreadFailed,
    }
}

/// The section's idle action in effect, by the newest fact snapshot of this owner epoch; why it is
/// not known otherwise, in both languages, as the read says it.
fn idle_in_effect(model: &Model) -> Result<String, Said> {
    let (zh, en) = (Language::Zh.labels(), Language::En.labels());
    let read = model
        .config_read()
        .ok_or_else(|| Said::new(zh.add_idle_unread, en.add_idle_unread))?;
    read.idle_action
        .clone()
        .ok_or_else(|| Said::new(zh.add_idle_unreported, en.add_idle_unreported))
}

/// What a read was told of the Runtime, for the log.
fn runtime_line(runtime: &RuntimeNow) -> String {
    let RuntimeNow::Online(online) = runtime else {
        return format!("the Runtime {runtime:?}");
    };
    let idle = match &online.idle_action {
        Ok(action) => action.clone(),
        Err(why) => format!("not known ({why})"),
    };
    let pauses = online.pauses.as_ref().map_or(0, Vec::len);
    format!("the Runtime online, pid {}, idle action {idle}, {pauses} pause(s)", online.pid)
}

/// The first prerequisite a read found not met, for the log.
fn blocker_line(panel: &Panel) -> String {
    match panel.blocker() {
        Some((item, gate)) => {
            let said = gate.said().map(ToString::to_string).unwrap_or_default();
            format!("the first prerequisite not met is {item:?}: {said}")
        }
        None => "every prerequisite is met".to_owned(),
    }
}

fn panic_text(panic: &(dyn Any + Send)) -> String {
    if let Some(text) = panic.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = panic.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with no message".to_owned()
    }
}

/// What a press sends: the request, the way foretold, the root's Lab, the game's name, whether the
/// sibling it copies (`--like`) starts its emulator, and the way the read found the Runtime in.
struct Ready {
    request: AddRequest,
    route: Route,
    program: PathBuf,
    game: String,
    starts_emulator: bool,
    path: Option<AddPath>,
}

/// Why "add" cannot be pressed.
enum Off {
    /// An add, a release or a finish is out: the panel says what it does.
    Running,
    /// No read came, or the newest failed.
    Unread,
    Reading,
    /// One of the panel's buttons was pressed since the newest read came.
    Stale,
    /// A prerequisite is not met: the panel names it.
    Blocked,
    /// An emulator, a game or its server is not picked.
    Choose,
    /// The name or the backends are wrong: the panel says so in red.
    Fix,
    /// The idle action, judged by the game and the server picked: its sentence.
    Idle(Said),
}

/// What a person picked, with the name and the backends that show for it.
struct Chosen<'a> {
    panel: Option<&'a Panel>,
    game: Option<&'a GameChoice>,
    /// The names in use; none when the configuration did not read.
    taken: BTreeSet<String>,
    /// The name offered for the emulator and the game picked.
    offered: Option<String>,
    /// As typed, else the one offered, else empty.
    alias: String,
    /// As picked, else the game's own pair, else Nemu's.
    touch: String,
    capture: String,
}

fn chosen(state: &AddPanel) -> Chosen<'_> {
    let picks = &state.picks;
    let panel = state.panel();
    let game = panel.and_then(|panel| game_of(panel, picks.game.as_deref()?));
    let taken = panel.map(Panel::taken).unwrap_or_default();
    let offered = game.zip(picks.emulator).map(|(game, index)| {
        offered_alias(&game.label, &game.game, index, game.alias_limit, &taken)
    });
    let alias = picks.alias.clone().or_else(|| offered.clone()).unwrap_or_default();
    let (touch, capture) = game.map_or_else(
        || (DEFAULT_BACKEND.to_owned(), DEFAULT_BACKEND.to_owned()),
        |game| game.backends.clone(),
    );
    Chosen {
        panel,
        game,
        taken,
        offered,
        alias,
        touch: picks.touch.clone().unwrap_or(touch),
        capture: picks.capture.clone().unwrap_or(capture),
    }
}

/// Whether "add" can be pressed now, and what it would send: on the newest read, with no read and
/// no run out and nothing pressed since that read; every prerequisite met; an emulator that is free, a
/// game and its server picked; the name and the backends right; the idle action passing for that
/// game and server; the way foretold and the root's Lab known.
fn readiness(state: &AddPanel, chosen: &Chosen<'_>) -> Result<Ready, Off> {
    if state.busy() {
        return Err(Off::Running);
    }
    if state.out.is_some() {
        return Err(Off::Reading);
    }
    let Some(panel) = chosen.panel else {
        return Err(Off::Unread);
    };
    if state.stale {
        return Err(Off::Stale);
    }
    if panel.blocker().is_some() {
        return Err(Off::Blocked);
    }
    let picks = &state.picks;
    let (Some(game), Some(server), Some(index)) = (chosen.game, picks.server.as_deref(), picks.emulator)
    else {
        return Err(Off::Choose);
    };
    if !emulator_free(panel, index) || !game.servers.iter().any(|choice| choice.server == server) {
        return Err(Off::Choose);
    }
    let alias_wrong = alias_trouble(&chosen.alias, game.alias_limit, &chosen.taken).is_some();
    if alias_wrong || backend_problem(&chosen.touch, &chosen.capture).is_some() {
        return Err(Off::Fix);
    }
    let idle = panel.idle_gate_for(&game.game, server);
    if let Some(said) = idle.said() {
        return Err(Off::Idle(said.clone()));
    }
    let (Some(route), Some(program)) = (panel.route, panel.lab.program()) else {
        return Err(Off::Blocked);
    };
    let like = panel.like_for(&game.game, server);
    Ok(Ready {
        request: AddRequest {
            alias: chosen.alias.clone(),
            game: game.game.clone(),
            server: server.to_owned(),
            mumu_index: index,
            touch_backend: chosen.touch.clone(),
            capture_backend: chosen.capture.clone(),
            like: like.as_ref().map(|sibling| sibling.alias.clone()),
        },
        route,
        program: program.to_path_buf(),
        game: game.label.clone(),
        starts_emulator: like.is_some_and(|sibling| sibling.starts_emulator),
        path: panel.path,
    })
}

/// The way an add goes by the Runtime's state, as `acui_source::add_instance` tells it.
fn path_of(runtime: &RuntimeNow) -> Option<AddPath> {
    match runtime {
        RuntimeNow::Online(_) => Some(AddPath::Running),
        RuntimeNow::Stopped => Some(AddPath::Stopped),
        _ => None,
    }
}

/// The root's add mutex, which a press holds until what it sends is over; else why it is not sent:
/// `other` when another console holds it, `not_taken` (zh, en) filled with why it could not be taken;
/// and the log's line.
fn take_add_mutex(root: &Path, other: Said, not_taken: [&str; 2]) -> Result<HeldMutex, (Said, String)> {
    match hold_add_mutex(root) {
        Ok(Some(held)) => Ok(held),
        Ok(None) => Err((other, "another console holds the root's add mutex".to_owned())),
        Err(why) => {
            let [zh, en] = not_taken;
            let said = Said::new(fill(zh, &[why.zh.as_str()]), fill(en, &[why.en.as_str()]));
            Err((said, format!("the root's add mutex was not taken: {why}")))
        }
    }
}

/// "Add", pressed: sent at once, with no confirmation, when the newest read lets it (`readiness`),
/// the Runtime's state is still the one the read found, and no other console holds the root's add
/// mutex, which this one then holds until the add is over. A press that is not sent says why, as
/// what the add came to. Either way the button waits for another read.
pub fn add_pressed(ui: &Ui) {
    let Ok(root) = install_root(ui) else {
        return;
    };
    let runtime = runtime_now(ui);
    let ready = {
        let model = ui.model.borrow();
        let state = model.add_panel();
        let chosen = chosen(state);
        readiness(state, &chosen)
    };
    let Ok(ready) = ready else {
        // The button is off then; a press that comes anyway sends nothing.
        report::log_quiet(ADD_THREAD, "add pressed while it cannot be sent: nothing sent");
        return;
    };
    let seq = {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        state.pressed += 1;
        state.added = None;
        state.stale = true;
        state.pressed
    };
    report::log(ADD_THREAD, &format!("add {seq} pressed: {}; {}", request_line(&ready), runtime_line(&runtime)));
    let (zh, en) = (Language::Zh.labels(), Language::En.labels());
    let now = path_of(&runtime);
    if now != ready.path {
        let line = format!("the Runtime's state changed since the read: read {:?}, now {now:?}", ready.path);
        let said = Said::new(zh.add_not_sent_runtime, en.add_not_sent_runtime);
        not_sent(ui, seq, Kind::Add, said, &line);
        return;
    }
    let other = Said::new(zh.add_not_sent_other, en.add_not_sent_other);
    let held = match take_add_mutex(&root, other, [zh.add_not_sent_mutex, en.add_not_sent_mutex]) {
        Ok(held) => held,
        Err((said, line)) => {
            not_sent(ui, seq, Kind::Add, said, &line);
            return;
        }
    };
    let Ready { request, route, program, game, starts_emulator, .. } = ready;
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        // Another add starts: the last one's undo is no more on offer.
        state.undo = None;
        state.adding = Some(Adding {
            seq,
            alias: request.alias.clone(),
            index: request.mumu_index,
            game,
            route,
            starts_emulator,
            since_ms: now_ms(),
        });
    }
    let spawned = spawn_worker(ADD_THREAD, move || {
        let started = Instant::now();
        let run = catch_unwind(AssertUnwindSafe(|| {
            run_add(&root, &program, &request, &mut |said: Said| {
                report::log(ADD_THREAD, &said.to_string());
            })
        }))
        .map_err(|panic| panic_text(&*panic));
        // Over, or its Lab left running: another console's read may see the add mutex gone now.
        drop(held);
        let took = started.elapsed();
        report::post(ADD_THREAD, move || add_landed(seq, run, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        let said = Said::new(fill(zh.add_no_thread, &[why.as_str()]), fill(en.add_no_thread, &[why.as_str()]));
        ui.model.borrow_mut().add_panel_mut().adding = None;
        not_sent(ui, seq, Kind::Add, said, &format!("no thread to add on: {why}"));
        return;
    }
    paint(ui);
    ui.paint_log_notes();
}

/// A press not sent: why, as what it came to, and in the log.
fn not_sent(ui: &Ui, seq: u64, kind: Kind, why: Said, line: &str) {
    report::log(kind.thread(), &format!("{} {seq} not sent: {line}", kind.word()));
    ui.model.borrow_mut().add_panel_mut().added = Some(Added {
        kind,
        starts_emulator: false,
        came: Came::NotSent(why),
    });
    paint(ui);
    ui.paint_log_notes();
}

/// What a press sends, for the log.
fn request_line(ready: &Ready) -> String {
    let request = &ready.request;
    format!(
        "{} on emulator #{}, game {} ({}), server {}, touch {}, capture {}, like {}, the way foretold {:?}, the Lab {}",
        request.alias,
        request.mumu_index,
        request.game,
        ready.game,
        request.server,
        request.touch_backend,
        request.capture_backend,
        request.like.as_deref().unwrap_or("(none)"),
        ready.route,
        ready.program.display(),
    )
}

/// What `run_add` came to, for the log: the console's sentence, the Lab's outcome, the command.
fn run_line(run: &AddRun) -> String {
    match run {
        AddRun::NotRun(state) => format!("not run: {}", state.describe()),
        AddRun::Refused(why) => format!("not run: {why}"),
        AddRun::Ran { command, result } => {
            let said = result.said().map_or_else(
                || "added, and the checks after it did not pass (post_check_failed)".to_owned(),
                |said| said.to_string(),
            );
            match result.lab() {
                Some(lab) => format!("{said}; the Lab's outcome: {}; ran {command}", lab.outcome),
                None => format!("{said}; ran {command}"),
            }
        }
        AddRun::LeftRunning { command, why } => {
            format!("the Lab still ran at the console's bound and was left running: {why}; ran {command}")
        }
    }
}

/// An add is over, on the event loop: what it came to, in the log first (so that one landing once
/// the window is gone is not lost) and on the panel. An application added takes the emulator and the
/// name: they are let go, and the next read offers others. A hold it says stays, or its own operation
/// interrupted, is what the panel offers to deal with next (`Recovery::offered`).
fn add_landed(seq: u64, run: Result<AddRun, String>, took: Duration) {
    let ms = took.as_millis();
    let line = match &run {
        Ok(run) => run_line(run),
        Err(why) => format!("the thread that ran it panicked: {why}"),
    };
    let text = format!("add {seq} came ({ms} ms): {line}");
    let added = matches!(
        &run,
        Ok(AddRun::Ran { result: AddResult::Added { .. } | AddResult::Unchecked { .. }, .. })
    );
    if matches!(&run, Ok(AddRun::Ran { result: AddResult::Added { .. }, .. })) {
        report::log_quiet(ADD_THREAD, &text);
    } else {
        report::log(ADD_THREAD, &text);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if state.adding.as_ref().map(|adding| adding.seq) != Some(seq) {
            report::log(ADD_THREAD, &format!("add {seq} came when it was not out: let go"));
            return;
        }
        let adding = state.adding.take();
        if let (Some(adding), Ok(AddRun::Ran { result, .. })) = (&adding, &run) {
            state.hold = result.release(&adding.alias);
            state.interrupted = match result {
                AddResult::Interrupted { operation_id, .. } => operation_id.clone(),
                _ => None,
            };
            // Slice E4: an add that ended with its application in the configuration may be undone.
            state.undo = result
                .in_configuration()
                .then(|| Undo { alias: adding.alias.clone(), came: None });
        }
        let starts_emulator = adding.is_some_and(|adding| adding.starts_emulator);
        if added {
            state.picks.alias = None;
            state.picks.emulator = None;
        }
        state.added = Some(Added {
            kind: Kind::Add,
            starts_emulator,
            came: match run {
                Ok(run) => Came::Run(run),
                Err(why) => Came::Panicked(why),
            },
        });
    }
    paint(&ui);
    ui.paint_log_notes();
}

// ---------------------------------------------------------------------------------------------
// What is left to do after an add (slice E2).

/// What the panel offers after an add, pressed: sent at once, with no confirmation, when it can be
/// (`Recovery::ready`) and no other console holds the root's add mutex, which this one then holds until
/// it is over. A press that is not sent says why, as what it came to. Either way the panel's buttons
/// wait for another read.
pub fn recover_pressed(ui: &Ui) {
    let Ok(root) = install_root(ui) else {
        return;
    };
    let runtime = runtime_now(ui);
    let (offer, seen) = {
        let model = ui.model.borrow();
        let state = model.add_panel();
        let recovery = state.recovery();
        let offer = recovery.offered().map(|act| {
            let ready = recovery.ready(&act, &runtime);
            (act, ready)
        });
        (offer, model.status_seen())
    };
    let Some((act, Ok(program))) = offer else {
        // The button is off then; a press that comes anyway sends nothing.
        report::log_quiet(RECOVER_THREAD, "release or finish pressed while it cannot be sent: nothing sent");
        return;
    };
    let kind = kind_of(&act);
    let seq = {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        state.pressed += 1;
        state.added = None;
        state.stale = true;
        match &act {
            Act::Release(release) => state.hold = Some(release.clone()),
            Act::Finish(id) => state.interrupted = Some(id.clone()),
        }
        state.pressed
    };
    let line = format!("{} {seq} pressed: {}; {}", kind.word(), act_line(&act), runtime_line(&runtime));
    report::log(RECOVER_THREAD, &line);
    let (zh, en) = (Language::Zh.labels(), Language::En.labels());
    let other = Said::new(zh.add_recover_not_sent_other, en.add_recover_not_sent_other);
    let not_taken = [zh.add_recover_not_sent_mutex, en.add_recover_not_sent_mutex];
    let held = match take_add_mutex(&root, other, not_taken) {
        Ok(held) => held,
        Err((said, line)) => {
            not_sent(ui, seq, kind, said, &line);
            return;
        }
    };
    let pausing = match &act {
        Act::Release(release) => release.pause_first(&seen).map(str::to_owned),
        Act::Finish(_) => None,
    };
    {
        let mut model = ui.model.borrow_mut();
        model.add_panel_mut().recovering = Some(Recovering { seq, act: act.clone(), pausing, since_ms: now_ms() });
    }
    let spawned = spawn_worker(RECOVER_THREAD, move || {
        let started = Instant::now();
        let mut log = |said: Said| report::log(RECOVER_THREAD, &said.to_string());
        let run = catch_unwind(AssertUnwindSafe(|| match &act {
            Act::Release(release) => Recovered::Release(run_release(&root, &program, release, &seen, &mut log)),
            Act::Finish(id) => Recovered::Finish(run_finish(&root, &program, id, &mut log)),
        }))
        .map_err(|panic| panic_text(&*panic));
        // Over, or its Lab left running: another console's read may see the add mutex gone now.
        drop(held);
        let took = started.elapsed();
        report::post(RECOVER_THREAD, move || recover_landed(seq, kind, run, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        let said = Said::new(
            fill(zh.add_recover_no_thread, &[why.as_str()]),
            fill(en.add_recover_no_thread, &[why.as_str()]),
        );
        ui.model.borrow_mut().add_panel_mut().recovering = None;
        not_sent(ui, seq, kind, said, &format!("no thread to run it on: {why}"));
        return;
    }
    paint(ui);
    ui.paint_log_notes();
}

/// A release or a finish is over, on the event loop: what it came to, in the log first, as an add's
/// is, then on the panel, with what it says is left.
fn recover_landed(seq: u64, kind: Kind, run: Result<Recovered, String>, took: Duration) {
    let ms = took.as_millis();
    let line = match &run {
        Ok(run) => run.line(),
        Err(why) => format!("the thread that ran it panicked: {why}"),
    };
    let text = format!("{} {seq} came ({ms} ms): {line}", kind.word());
    if matches!(&run, Ok(run) if run.tone() == Tone::Plain) {
        report::log_quiet(RECOVER_THREAD, &text);
    } else {
        report::log(RECOVER_THREAD, &text);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if state.recovering.as_ref().map(|recovering| recovering.seq) != Some(seq) {
            let text = format!("{} {seq} came when it was not out: let go", kind.word());
            report::log(RECOVER_THREAD, &text);
            return;
        }
        state.recovering = None;
        if let Ok(run) = &run {
            state.left_by(run);
        }
        state.added = Some(Added {
            kind,
            starts_emulator: false,
            came: match run {
                Ok(run) => Came::Recovered(run),
                Err(why) => Came::Panicked(why),
            },
        });
    }
    paint(&ui);
    ui.paint_log_notes();
}

// ---------------------------------------------------------------------------------------------
// Undoing an add (slice E4).

/// "Hold to Undo This Add", held: sent at once, with no confirmation, when it can be
/// (`Recovery::undo_ready`) and no other console holds the root's add mutex, which this one then
/// holds until it is over. A hold that is not sent says why under the button. Either way the panel's
/// buttons wait for another read, which follows by itself.
pub fn undo_held(ui: &Ui) {
    let Ok(root) = install_root(ui) else {
        return;
    };
    let runtime = runtime_now(ui);
    let offer = {
        let model = ui.model.borrow();
        let state = model.add_panel();
        state
            .undo
            .as_ref()
            .map(|undo| (undo.alias.clone(), state.recovery().undo_ready(&undo.alias, &runtime)))
    };
    let Some((alias, Ok(program))) = offer else {
        // The button is off then; a hold that comes anyway sends nothing.
        report::log_quiet(UNDO_THREAD, "undo held while it cannot be sent: nothing sent");
        return;
    };
    let seq = {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        state.pressed += 1;
        state.stale = true;
        if let Some(undo) = state.undo.as_mut() {
            undo.came = None;
        }
        state.pressed
    };
    report::log(UNDO_THREAD, &format!("undo {seq} held: instance remove {alias}; {}", runtime_line(&runtime)));
    let (zh, en) = (Language::Zh.labels(), Language::En.labels());
    let other = Said::new(zh.add_recover_not_sent_other, en.add_recover_not_sent_other);
    let not_taken = [zh.add_recover_not_sent_mutex, en.add_recover_not_sent_mutex];
    let held = match take_add_mutex(&root, other, not_taken) {
        Ok(held) => held,
        Err((said, line)) => {
            undo_not_sent(ui, seq, said, &line);
            return;
        }
    };
    {
        let mut model = ui.model.borrow_mut();
        model.add_panel_mut().undoing = Some(Undoing { seq, alias: alias.clone(), since_ms: now_ms() });
    }
    let spawned = spawn_worker(UNDO_THREAD, move || {
        let started = Instant::now();
        let run = catch_unwind(AssertUnwindSafe(|| {
            run_remove(&root, &program, &alias, &mut |said: Said| {
                report::log(UNDO_THREAD, &said.to_string());
            })
        }))
        .map_err(|panic| panic_text(&*panic));
        // Over, or its Lab left running: another console's read may see the add mutex gone now.
        drop(held);
        let took = started.elapsed();
        report::post(UNDO_THREAD, move || undo_landed(seq, run, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        let said = Said::new(
            fill(zh.add_recover_no_thread, &[why.as_str()]),
            fill(en.add_recover_no_thread, &[why.as_str()]),
        );
        ui.model.borrow_mut().add_panel_mut().undoing = None;
        undo_not_sent(ui, seq, said, &format!("no thread to run it on: {why}"));
        return;
    }
    paint(ui);
    ui.paint_log_notes();
}

/// A hold of "Hold to Undo This Add" not sent: why, under the button and in the log; then the panel
/// reads again, as after an undo that ran.
fn undo_not_sent(ui: &Ui, seq: u64, why: Said, line: &str) {
    report::log(UNDO_THREAD, &format!("undo {seq} not sent: {line}"));
    if let Some(undo) = ui.model.borrow_mut().add_panel_mut().undo.as_mut() {
        undo.came = Some(UndoCame::NotSent(why));
    }
    ask(ui);
    paint(ui);
    ui.paint_log_notes();
}

/// An undo is over, on the event loop: what it came to, in the log first (so that one landing once
/// the window is gone is not lost), then under the button, kept there whatever was closed meanwhile;
/// then the panel reads again by itself. Nothing else is run after it.
fn undo_landed(seq: u64, run: Result<RemoveRun, String>, took: Duration) {
    let ms = took.as_millis();
    let line = match &run {
        Ok(run) => remove_line(run),
        Err(why) => format!("the thread that ran it panicked: {why}"),
    };
    let text = format!("undo {seq} came ({ms} ms): {line}");
    if matches!(&run, Ok(run) if undo_tone(run) == Tone::Plain) {
        report::log_quiet(UNDO_THREAD, &text);
    } else {
        report::log(UNDO_THREAD, &text);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if state.undoing.as_ref().map(|undoing| undoing.seq) != Some(seq) {
            report::log(UNDO_THREAD, &format!("undo {seq} came when it was not out: let go"));
            return;
        }
        let alias = state.undoing.take().map(|undoing| undoing.alias).unwrap_or_default();
        let came = match run {
            Ok(run) => UndoCame::Run(run),
            Err(why) => UndoCame::Panicked(why),
        };
        state.undo.get_or_insert_with(|| Undo { alias, came: None }).came = Some(came);
    }
    ask(&ui);
    paint(&ui);
    ui.paint_log_notes();
}

/// What `run_remove` came to, for the log: the console's sentences, the Lab's outcome, the command.
fn remove_line(run: &RemoveRun) -> String {
    match run {
        RemoveRun::NotRun(why) => format!("not run: {why}"),
        RemoveRun::Ran { command, .. } => match run.lab() {
            Some(lab) => format!("{}; the Lab's outcome: {}; ran {command}", run.said(), lab.outcome),
            None => format!("{}; ran {command}", run.said()),
        },
        RemoveRun::LeftRunning { command, why } => {
            format!("the Lab still ran at the console's bound and was left running: {why}; ran {command}")
        }
    }
}

/// Plain when the application was taken out and checked; amber when taken out and not checked
/// (`post_check_failed`); red for every other end.
fn undo_tone(run: &RemoveRun) -> Tone {
    match run {
        RemoveRun::Ran { result: RemoveResult::Removed { .. }, .. } => Tone::Plain,
        RemoveRun::Ran { result: RemoveResult::Unchecked { .. }, .. } => Tone::Warning,
        RemoveRun::Ran { .. } | RemoveRun::NotRun(_) | RemoveRun::LeftRunning { .. } => Tone::Failed,
    }
}

/// Under "Hold to Undo This Add", why it cannot be held: a release's words where they fit.
fn undo_off_text(off: &RecoverOff, labels: &Labels) -> &'static str {
    match off {
        RecoverOff::Silent => labels.add_undo_off_silent,
        RecoverOff::Untold => labels.add_undo_off_untold,
        other => recover_off_text(other, labels),
    }
}

/// While an undo runs: which application and since when.
fn undoing_text(undoing: &Undoing, labels: &Labels) -> String {
    let since = acui_rows::format_minute(undoing.since_ms);
    fill(labels.add_undo_running, &[undoing.alias.as_str(), since.as_str()])
}

/// What the last hold of "Hold to Undo This Add" came to, as shown under it: its sentences by its
/// tone (`undo_tone`), and the Lab's own words under them whatever its end.
fn undo_shown(came: &UndoCame, labels: &Labels, lang: Lang, entries: bool) -> ResultShown {
    let failed = |text: String| ResultShown { text, failed: true, warning: false, lab: String::new(), reread: false };
    match came {
        UndoCame::NotSent(why) => failed(why.in_lang(lang).to_owned()),
        UndoCame::Panicked(why) => failed(fill(labels.add_recover_panicked, &[why.as_str()])),
        UndoCame::Run(run) => {
            let tone = undo_tone(run);
            ResultShown {
                text: run.said().in_lang(lang).to_owned(),
                failed: tone == Tone::Failed,
                warning: tone == Tone::Warning,
                lab: run.lab().map(|lab| lab_text(lab, labels, lang, entries)).unwrap_or_default(),
                reread: false,
            }
        }
    }
}

/// Beside the button of `act`, what one press does.
fn act_text(act: &Act, labels: &Labels) -> String {
    match act {
        Act::Release(Release { new_alias: Some(alias), .. }) => {
            fill(labels.add_release_after_new, &[alias.as_str()])
        }
        Act::Release(Release { new_alias: None, .. }) => labels.add_release_after.to_owned(),
        Act::Finish(id) => fill(labels.add_finish_after, &[id.as_str()]),
    }
}

/// Under that button, why it cannot be pressed; nothing while a run is out, which the panel says in
/// its place.
fn recover_off_text(off: &RecoverOff, labels: &Labels) -> &'static str {
    match off {
        RecoverOff::Running => "",
        RecoverOff::Reading => labels.add_recover_off_reading,
        RecoverOff::Starting => labels.add_recover_off_starting,
        RecoverOff::OtherRoot => labels.add_recover_off_other_root,
        RecoverOff::Stopped => labels.add_recover_off_stopped,
        RecoverOff::Silent => labels.add_recover_off_silent,
        RecoverOff::Stale => labels.add_recover_off_stale,
        RecoverOff::Unread => labels.add_recover_off_unread,
        RecoverOff::Changed => labels.add_recover_off_changed,
        RecoverOff::Untold => labels.add_recover_off_untold,
        // The undo's own (slice E4): never a release's or a finish's.
        RecoverOff::Unfinished => labels.add_undo_off_unfinished,
        RecoverOff::Gone => labels.add_undo_off_gone,
    }
}

/// While a release or a finish runs: what runs and since when, and the new application when it is
/// paused first.
fn recovering_text(recovering: &Recovering, labels: &Labels) -> String {
    let since = acui_rows::format_minute(recovering.since_ms);
    match &recovering.act {
        Act::Release(_) => {
            let mut lines = vec![fill(labels.add_release_running, &[since.as_str()])];
            if let Some(alias) = &recovering.pausing {
                lines.push(fill(labels.add_release_pausing, &[alias.as_str()]));
            }
            lines.join("\n")
        }
        Act::Finish(id) => fill(labels.add_finish_running, &[id.as_str(), since.as_str()]),
    }
}

/// An installer operation the panel names: its id; its kind, when it is known; its journal, when
/// the read has it.
struct Named<'a> {
    id: &'a str,
    kind: Option<&'a str>,
    journal: Option<&'a Value>,
}

/// Every installer operation the read names, each once: the unfinished one first, then those of an
/// add left unfinished.
fn named_operations(panel: &Panel) -> Vec<Named<'_>> {
    let mut named = Vec::new();
    match &panel.pending {
        Ok(
            Pending::Running { operation, journal }
            | Pending::MaybeRunning { operation, journal, .. }
            | Pending::StoppedHalfway { operation, journal }
            | Pending::Ended { operation, journal },
        ) => named.push(Named {
            id: operation.operation_id.as_str(),
            kind: Some(operation.kind.as_str()),
            journal: Some(journal),
        }),
        Ok(Pending::None | Pending::Changing) | Err(_) => {}
    }
    match &panel.left {
        Ok(Some(
            LeftAdd::Interrupted { operation_id, journal }
            | LeftAdd::FailedStopped { operation_id, journal }
            | LeftAdd::HotLeft { operation_id, journal, .. },
        )) => named.push(Named {
            id: operation_id.as_str(),
            kind: Some(ADD_KIND),
            journal: Some(journal),
        }),
        Ok(Some(LeftAdd::HoldLeft { add, release, .. })) => {
            if let Some((id, journal)) = add {
                named.push(Named { id: id.as_str(), kind: Some(ADD_KIND), journal: Some(journal) });
            }
            if let Some(release) = release {
                named.push(Named {
                    id: release.operation_id.as_str(),
                    kind: Some(release.kind.as_str()),
                    journal: None,
                });
            }
        }
        Ok(Some(
            LeftAdd::Running { operation_id: Some(id) }
            | LeftAdd::Unsure { operation_id: Some(id), .. },
        )) => named.push(Named { id: id.as_str(), kind: None, journal: None }),
        Ok(Some(LeftAdd::Running { operation_id: None } | LeftAdd::Unsure { operation_id: None, .. }))
        | Ok(None)
        | Err(_) => {}
    }
    let mut seen = BTreeSet::new();
    named.retain(|operation| seen.insert(operation.id));
    named
}

/// Where a person looks at the operation `id`: its journal copied into the technical log as the
/// read had it, and its file; its file alone when the read did not have it.
fn look_text(panel: &Panel, id: &str, labels: &Labels) -> String {
    let logged = named_operations(panel)
        .iter()
        .any(|named| named.id == id && named.journal.is_some());
    let file = panel.root.join("install").join("operations").join(format!("{id}.json"));
    let file = file.display().to_string();
    fill(if logged { labels.add_look_log } else { labels.add_look_file }, &[&file])
}

/// Under the first prerequisite not met, when it is that no operation is out: which operation it
/// names, and where to look.
fn operation_detail(panel: &Panel, labels: &Labels) -> String {
    let named = named_operations(panel);
    let Some(first) = named.first() else {
        return String::new();
    };
    let what = match first.kind {
        Some(kind) => fill(labels.add_operation, &[labels.operation_kind(kind), first.id]),
        None => fill(labels.add_operation_id, &[first.id]),
    };
    format!("{what}\n{}", look_text(panel, first.id, labels))
}

/// The panel's lines on an earlier add left unfinished: its sentence, unless the first
/// prerequisite not met already says it; of a hold left on, that add's operation, the one releasing
/// the hold and whether the new instance is paused; where to look at that add's operation.
fn left_text(left: &LeftAdd, panel: &Panel, blocker: &str, labels: &Labels, lang: Lang) -> String {
    let mut lines = Vec::new();
    let said = left.said();
    let said = said.in_lang(lang);
    if said != blocker {
        lines.push(said.to_owned());
    }
    if let LeftAdd::HoldLeft { add, release, new_paused, .. } = left {
        lines.push(match add {
            Some((id, _)) => fill(labels.add_left_add, &[id.as_str()]),
            None => labels.add_left_add_missing.to_owned(),
        });
        if let Some(release) = release {
            let ended = match &release.result {
                Some(code) => {
                    let words = outcome_short(labels, code).unwrap_or_else(|| code.clone());
                    fill(labels.add_left_ended, &[&words])
                }
                None => labels.add_left_not_ended.to_owned(),
            };
            lines.push(fill(labels.add_left_release, &[&release.operation_id, &ended]));
        }
        match new_paused {
            Some(true) => lines.push(labels.add_left_new_paused.to_owned()),
            Some(false) => lines.push(labels.add_left_new_unpaused.to_owned()),
            None => {}
        }
    }
    let operation = match left {
        LeftAdd::Interrupted { operation_id, .. }
        | LeftAdd::FailedStopped { operation_id, .. }
        | LeftAdd::HotLeft { operation_id, .. } => Some(operation_id.as_str()),
        LeftAdd::HoldLeft { add, .. } => add.as_ref().map(|(id, _)| id.as_str()),
        LeftAdd::Running { operation_id } | LeftAdd::Unsure { operation_id, .. } => {
            operation_id.as_deref()
        }
    };
    if let Some(id) = operation {
        lines.push(look_text(panel, id, labels));
    }
    lines.join("\n")
}

/// An emulator's row: its index and name; running or not, and its Android version; why it cannot
/// be picked, or that it is still starting.
fn emulator_choice(row: &EmulatorRow, picked: Option<u16>, labels: &Labels, lang: Lang) -> AddChoice {
    let index = row.index.to_string();
    let state = if row.running { labels.add_emulator_on } else { labels.add_emulator_off };
    let mut note = vec![state.to_owned()];
    if let Some(version) = &row.android_version {
        note.push(fill(labels.add_emulator_android, &[version]));
    }
    let taken = row.take.said();
    let (why, warning) = match &taken {
        Some(said) => (said.in_lang(lang), false),
        None if row.starting() => (labels.add_emulator_starting, true),
        None => ("", false),
    };
    AddChoice {
        key: index.as_str().into(),
        title: fill(labels.add_emulator_title, &[&index, &row.name]).into(),
        note: note.join(" · ").into(),
        why: why.into(),
        warning,
        enabled: row.take == Take::Free,
        selected: picked == Some(row.index),
    }
}

/// A game's row: its name, how many instances it has now, and why it cannot be picked.
fn game_choice(game: &GameChoice, picked: Option<&str>, labels: &Labels, lang: Lang) -> AddChoice {
    AddChoice {
        key: game.game.as_str().into(),
        title: game.label.as_str().into(),
        note: fill(labels.add_game_note, &[&game.aliases.len().to_string()]).into(),
        why: game.blocked.as_ref().map_or("", |said| said.in_lang(lang)).into(),
        warning: false,
        enabled: game.blocked.is_none(),
        selected: picked == Some(game.game.as_str()),
    }
}

/// A box's choice's index among `choices`; none for one that is not there.
fn index_of(choices: &[&str], choice: &str) -> i32 {
    choices
        .iter()
        .position(|each| *each == choice)
        .and_then(|at| i32::try_from(at).ok())
        .unwrap_or(-1)
}

/// What the window shows of the panel.
struct Shown {
    data: AddPanelData,
    emulators: Vec<AddChoice>,
    games: Vec<AddChoice>,
    servers: Vec<AddChoice>,
    notes: Vec<SharedString>,
    alias: String,
}

/// The panel in the words of `labels`: what the newest read found, with what was picked on it; what
/// is offered after an add, by the Runtime's state now; the add's button, what it does and why it is
/// off; the run out, and what the last one came to.
fn shown(state: &AddPanel, runtime: &RuntimeNow, labels: &Labels, entries: bool) -> Shown {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
    let picks = &state.picks;
    let chosen = chosen(state);
    let mut shown = Shown {
        data: AddPanelData {
            open: state.open,
            reading: state.out.is_some(),
            phones: phones_not_here().in_lang(lang).into(),
            advanced_open: picks.advanced,
            running: state.busy(),
            ..AddPanelData::default()
        },
        emulators: Vec::new(),
        games: Vec::new(),
        servers: Vec::new(),
        notes: Vec::new(),
        alias: String::new(),
    };
    let data = &mut shown.data;
    if state.out.is_some() {
        data.status = labels.add_reading.into();
    } else if let Some(Err(why)) = &state.read {
        data.status = fill(labels.add_read_failed, &[why]).into();
        data.status_failed = true;
    } else if state.stale && !state.busy() && state.panel().is_some() {
        data.status = labels.add_read_before.into();
    }
    let panel = chosen.panel;
    let game = chosen.game;
    if let Some(panel) = panel {
        data.path = match panel.route {
            Some(Route::Hot) => labels.add_path_hot,
            Some(Route::Restart) => labels.add_path_restart,
            Some(Route::Stopped) => labels.add_path_stopped,
            None => "",
        }
        .into();
        match panel.blocker() {
            Some((item, gate)) => {
                data.blocker = gate.said().map_or("", |said| said.in_lang(lang)).into();
                data.blocker_failed = matches!(gate, Gate::Unknown(_));
                if *item == Item::NoOperation {
                    data.blocker_detail = operation_detail(panel, labels).into();
                }
            }
            None => data.blocker = labels.add_all_met.into(),
        }
        match &panel.emulators {
            Ok(rows) => {
                if rows.is_empty() {
                    data.emulators_line = labels.add_no_emulators.into();
                }
                shown.emulators = rows
                    .iter()
                    .map(|row| emulator_choice(row, picks.emulator, labels, lang))
                    .collect();
            }
            Err(why) => {
                data.emulators_line = why.in_lang(lang).into();
                data.emulators_failed = true;
            }
        }
        match &panel.games {
            Ok(games) => {
                shown.games = games
                    .iter()
                    .map(|game| game_choice(game, picks.game.as_deref(), labels, lang))
                    .collect();
            }
            Err(why) => {
                data.games_line = why.in_lang(lang).into();
                data.games_failed = true;
            }
        }
        shown.notes = panel.notes.iter().map(|note| SharedString::from(note.in_lang(lang))).collect();
        match &panel.left {
            Ok(None) => {}
            Ok(Some(left)) => {
                data.left_shown = true;
                data.left = left_text(left, panel, data.blocker.as_str(), labels, lang).into();
            }
            Err(why) => {
                data.left_shown = true;
                data.left = fill(labels.add_left_unknown, &[why.in_lang(lang)]).into();
                data.left_failed = true;
            }
        }
    }
    // The game's servers, the one picked marked.
    if let Some(game) = game {
        shown.servers = game
            .servers
            .iter()
            .map(|choice| AddChoice {
                key: choice.server.as_str().into(),
                title: choice.label.as_str().into(),
                enabled: true,
                selected: picks.server.as_deref() == Some(choice.server.as_str()),
                ..AddChoice::default()
            })
            .collect();
    }
    data.servers_shown = !shown.servers.is_empty();
    // The name: as typed, else the one offered for the emulator and the game picked; checked
    // against the game's limit and the names in use once there is one.
    shown.alias = chosen.alias.clone();
    if let Some(game) = game.filter(|_| picks.alias.is_some() || chosen.offered.is_some()) {
        if let Some(trouble) = alias_trouble(&shown.alias, game.alias_limit, &chosen.taken) {
            data.alias_trouble = trouble.in_lang(lang).into();
        }
    }
    data.alias_note = match (&chosen.offered, &picks.alias) {
        (None, None) => labels.add_alias_waits.to_owned(),
        (Some(offered), Some(typed)) if typed != offered => fill(labels.add_alias_offered, &[offered]),
        _ => String::new(),
    }
    .into();
    // The backends: as picked, else the game's own pair, else Nemu's.
    data.touch_index = index_of(&TOUCH_BACKENDS, &chosen.touch);
    data.capture_index = index_of(&CAPTURE_BACKENDS, &chosen.capture);
    if let Some(problem) = backend_problem(&chosen.touch, &chosen.capture) {
        data.backend_trouble = problem.in_lang(lang).into();
    }
    // After an add: what is offered, what a press does, whether it can be pressed and why not.
    let recovery = state.recovery();
    if let Some(act) = recovery.offered() {
        data.recover_shown = true;
        data.recover_label = match kind_of(&act) {
            Kind::Finish => labels.add_finish,
            Kind::Add | Kind::Release => labels.add_release,
        }
        .into();
        data.recover_after = act_text(&act, labels).into();
        match recovery.ready(&act, runtime) {
            Ok(_) => data.recover_enabled = true,
            Err(off) => data.recover_off = recover_off_text(&off, labels).into(),
        }
    }
    // The add: whether it can be pressed, and why not; what a press does, or the run out.
    match readiness(state, &chosen) {
        Ok(_) => data.add_enabled = true,
        Err(off) => data.add_off = off_text(&off, labels, lang).into(),
    }
    if let Some(adding) = &state.adding {
        data.running_title = labels.add_running_title.into();
        data.progress = progress_text(adding, labels).into();
    } else if let Some(recovering) = &state.recovering {
        data.running_title = match recovering.act {
            Act::Release(_) => labels.add_release_running_title,
            Act::Finish(_) => labels.add_finish_running_title,
        }
        .into();
        data.progress = recovering_text(recovering, labels).into();
    } else if let Some(panel) = panel {
        data.add_after = after_text(panel, game, picks.server.as_deref(), labels, lang).into();
    }
    if let Some(added) = &state.added {
        let result = result_shown(added, labels, lang, entries);
        data.result_title = match added.kind {
            Kind::Add => labels.add_result_title,
            Kind::Release => labels.add_release_result_title,
            Kind::Finish => labels.add_finish_result_title,
        }
        .into();
        data.result = result.text.into();
        data.result_failed = result.failed;
        data.result_warning = result.warning;
        data.result_lab = result.lab.into();
        data.result_reread = result.reread;
    }
    // Slice E4: "Hold to Undo This Add", for the application the last add of this console wrote into
    // the configuration: what one hold does, why it cannot be held now; under it, while it runs, what
    // runs and since when; then what its last hold came to, with the Lab's own words.
    if let Some(undo) = &state.undo {
        data.undo_shown = true;
        data.undo_after = fill(labels.add_undo_after, &[undo.alias.as_str()]).into();
        match recovery.undo_ready(&undo.alias, runtime) {
            Ok(_) => data.undo_enabled = true,
            Err(off) => data.undo_off = undo_off_text(&off, labels).into(),
        }
        if let Some(undoing) = &state.undoing {
            data.undo_progress = undoing_text(undoing, labels).into();
        }
        if let Some(came) = &undo.came {
            let result = undo_shown(came, labels, lang, entries);
            data.undo_result = result.text.into();
            data.undo_result_failed = result.failed;
            data.undo_result_warning = result.warning;
            data.undo_result_lab = result.lab.into();
        }
    }
    shown
}

/// Why "add" cannot be pressed, in the words of `labels`; nothing while a run is out, which the
/// panel says in its place.
fn off_text(off: &Off, labels: &Labels, lang: Lang) -> String {
    match off {
        Off::Running => String::new(),
        Off::Unread => labels.add_off_unread.to_owned(),
        Off::Reading => labels.add_off_reading.to_owned(),
        Off::Stale => labels.add_off_reread.to_owned(),
        Off::Blocked => labels.add_off_blocked.to_owned(),
        Off::Choose => labels.add_off_choose.to_owned(),
        Off::Fix => labels.add_off_fix.to_owned(),
        Off::Idle(said) => said.in_lang(lang).to_owned(),
    }
}

/// Beside the button, what one press does, by the way the read foretold; with a game and a server
/// picked, the sibling the new application copies (`--like`), and when it starts its emulator, that
/// the new one's is started too once it is resumed.
fn after_text(panel: &Panel, game: Option<&GameChoice>, server: Option<&str>, labels: &Labels, lang: Lang) -> String {
    let Some(route) = panel.route else {
        return String::new();
    };
    let mut lines = vec![match route {
        Route::Hot => labels.add_after_hot,
        Route::Restart => labels.add_after_restart,
        Route::Stopped => labels.add_after_stopped,
    }
    .to_owned()];
    if let (Some(game), Some(server)) = (game, server) {
        if let Some(sibling) = panel.like_for(&game.game, server) {
            // Only what its entry has: the 12-16 walk found a sibling with none of them.
            let joiner = match lang {
                Lang::Zh => "、",
                Lang::En => ", ",
            };
            let taken: Vec<String> =
                sibling.takes.iter().map(|member| like_member_said(member).in_lang(lang).to_owned()).collect();
            lines.push(fill(labels.add_like, &[sibling.alias.as_str(), taken.join(joiner).as_str()]));
            if sibling.starts_emulator {
                lines.push(starts_emulator_said().in_lang(lang).to_owned());
            }
        }
    }
    lines.join("\n")
}

/// While an add runs: what it adds and since when; its steps and how long it may take, by the way
/// it was foretold to go; how long the console waits for it at most.
fn progress_text(adding: &Adding, labels: &Labels) -> String {
    let (steps, expect) = match adding.route {
        Route::Hot => (labels.add_steps_hot, labels.add_expect_hot),
        Route::Restart => (labels.add_steps_restart, labels.add_expect_restart),
        Route::Stopped => (labels.add_steps_stopped, labels.add_expect_stopped),
    };
    let index = adding.index.to_string();
    let since = acui_rows::format_minute(adding.since_ms);
    let minutes = (ADD_TIMEOUT.as_secs() / 60).to_string();
    let running = fill(
        labels.add_running,
        &[adding.alias.as_str(), index.as_str(), adding.game.as_str(), since.as_str()],
    );
    [running, steps.to_owned(), expect.to_owned(), fill(labels.add_wait_limit, &[minutes.as_str()])].join("\n")
}

/// What the last press came to, as the panel shows it: its sentence, red or amber; the Lab's own
/// words under it; whether "read again" is offered there.
struct ResultShown {
    text: String,
    failed: bool,
    warning: bool,
    lab: String,
    reread: bool,
}

/// What the last press came to, in the words of `labels`. Added: `AddResult::said`, and that the new
/// application's emulator is started once it is resumed when the sibling copied starts its own.
/// Added and not checked, in amber: the Lab's own words, alone or under the sentence when there is
/// one. Every other end of an add, in red: its sentence (`AddResult::said`, or the console's own for
/// an add not sent, not run, left running or whose thread failed), the Lab's own words under it when
/// it answered, and under an interrupted add "read again". A release or a finish: its sentences by
/// its tone (`Recovered::tone`), the Lab's own words under them whatever its end, and "read again"
/// when it was interrupted itself.
fn result_shown(added: &Added, labels: &Labels, lang: Lang, entries: bool) -> ResultShown {
    let failed = |text: String| ResultShown { text, failed: true, warning: false, lab: String::new(), reread: false };
    let run = match &added.came {
        Came::NotSent(why) => return failed(why.in_lang(lang).to_owned()),
        Came::Panicked(why) => {
            let words = match added.kind {
                Kind::Add => labels.add_panicked,
                Kind::Release | Kind::Finish => labels.add_recover_panicked,
            };
            return failed(fill(words, &[why.as_str()]));
        }
        Came::Recovered(run) => {
            let tone = run.tone();
            return ResultShown {
                text: run.said().in_lang(lang).to_owned(),
                failed: tone == Tone::Failed,
                warning: tone == Tone::Warning,
                lab: run.lab().map(|lab| lab_text(lab, labels, lang, entries)).unwrap_or_default(),
                reread: run.interrupted(),
            };
        }
        Came::Run(run) => run,
    };
    let result = match run {
        AddRun::NotRun(state) => {
            return failed(match state {
                InstallState::Idle | InstallState::Working => labels.add_not_run_working.to_owned(),
                InstallState::Unfinished { .. } => labels.add_not_run_unfinished.to_owned(),
                InstallState::Unreadable(why) => fill(labels.add_not_run_unreadable, &[why.as_str()]),
            })
        }
        AddRun::Refused(why) => return failed(fill(labels.add_refused, &[why.in_lang(lang)])),
        AddRun::LeftRunning { why, .. } => {
            let minutes = (ADD_TIMEOUT.as_secs() / 60).to_string();
            return failed(fill(labels.add_left_running, &[minutes.as_str(), why.in_lang(lang)]));
        }
        AddRun::Ran { result, .. } => result,
    };
    let sentence = result.said().map(|said| said.in_lang(lang).to_owned()).unwrap_or_default();
    let lab = result.lab().map(|lab| lab_text(lab, labels, lang, entries)).unwrap_or_default();
    match result {
        AddResult::Added { .. } => {
            let mut lines = vec![sentence];
            if added.starts_emulator {
                lines.push(starts_emulator_said().in_lang(lang).to_owned());
            }
            ResultShown { text: lines.join("\n"), failed: false, warning: false, lab: String::new(), reread: false }
        }
        AddResult::Unchecked { .. } => {
            let (text, lab) = if sentence.is_empty() { (lab, String::new()) } else { (sentence, lab) };
            ResultShown { text, failed: false, warning: true, lab, reread: false }
        }
        AddResult::Halfway { .. }
        | AddResult::NotAdded { .. }
        | AddResult::RolledBack { .. }
        | AddResult::Interrupted { .. }
        | AddResult::Unknown { .. } => ResultShown {
            text: sentence,
            failed: true,
            warning: false,
            lab,
            reread: matches!(result, AddResult::Interrupted { .. }),
        },
    }
}

/// The Lab's own words of an answer: its outcome on one line, its message, and each next step it
/// gives, by the console's words for it (else its name as the Lab wrote it) with its form as the
/// Lab wrote it, a row of the Lab's as its words, any other as its JSON. The next steps are the
/// Lab's command lines for a person to run, so they show only with `entries`
/// (`Ui::lab_entries_shown`); without, one line says the Lab gave some and where they show.
fn lab_text(lab: &LabWords, labels: &Labels, lang: Lang, entries: bool) -> String {
    let mut lines = vec![fill(labels.add_lab_outcome, &[lab.outcome.as_str()])];
    if let Some(message) = &lab.message {
        lines.push(fill(labels.add_lab_message, &[message.as_str()]));
    }
    if !lab.next.is_empty() && !entries {
        lines.push(labels.add_lab_next_hidden.to_owned());
    } else if !lab.next.is_empty() {
        lines.push(labels.add_lab_next.to_owned());
        for step in &lab.next {
            let form = match &step.lab_words {
                Some(words) => words.join(" "),
                None => step.form.to_string(),
            };
            let name = step.said.as_ref().map_or(step.key.as_str(), |said| said.in_lang(lang));
            lines.push(fill(labels.add_lab_step, &[name, form.as_str()]));
        }
    }
    lines.join("\n")
}

/// The panel as it stands, into the window: its words in the language shown, its lists a row at a
/// time, and the name's field only when it holds another name. And "+ Add Instance": off, and which
/// check failed, with no installation folder to read.
pub fn paint(ui: &Ui) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let labels = ui.labels();
    let root = install_root(ui);
    window.set_add_offered(root.is_ok());
    let unavailable = root.err().map_or_else(String::new, |why| no_root_text(&why, labels));
    window.set_add_unavailable(unavailable.into());
    let runtime = runtime_now(ui);
    let Shown { data, emulators, games, servers, notes, alias } = {
        let model = ui.model.borrow();
        shown(model.add_panel(), &runtime, labels, ui.lab_entries_shown())
    };
    window.set_add(data);
    sync(window.get_add_emulator_rows(), emulators, |rows| window.set_add_emulator_rows(rows));
    sync(window.get_add_game_rows(), games, |rows| window.set_add_game_rows(rows));
    sync(window.get_add_server_rows(), servers, |rows| window.set_add_server_rows(rows));
    sync(window.get_add_notes(), notes, |rows| window.set_add_notes(rows));
    sync(window.get_add_touch_options(), words(&TOUCH_BACKENDS), |rows| {
        window.set_add_touch_options(rows);
    });
    sync(window.get_add_capture_options(), words(&CAPTURE_BACKENDS), |rows| {
        window.set_add_capture_options(rows);
    });
    put_text(window.get_add_alias_text(), &alias, |text| window.set_add_alias_text(text));
}

/// A box's choices, as they are spelled: the backends' own words.
fn words(choices: &[&str]) -> Vec<SharedString> {
    choices.iter().map(|word| SharedString::from(*word)).collect()
}
