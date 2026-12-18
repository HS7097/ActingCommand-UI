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
//! alone, and under every other result but an add the Lab's outcome, message and next steps as it
//! wrote them; under an interrupted add, "read again", whose read runs `op status` and names the
//! operation and its journal. The press, the Lab's command line and whole answer, and what it came
//! to are in the technical log.

use std::any::Any;
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use acui_source::add_instance::{
    alias_trouble, backend_problem, hold_add_mutex, offered_alias, phones_not_here, read_panel,
    like_member_said, run_add, starts_emulator_said, AddPath, AddRequest, AddResult, AddRun, Ask, EmulatorRow,
    GameChoice, Gate, Item, LabWords, Lang, LeftAdd, Online, Panel, Pending, Route, RuntimeNow,
    Said, Take, ADD_TIMEOUT, CAPTURE_BACKENDS, DEFAULT_BACKEND, TOUCH_BACKENDS,
};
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

/// The kind of an add's own operation, the one that writes the configuration: the only kind
/// `acui_source::add_instance` takes for an add's.
const ADD_KIND: &str = "config_replace";

/// The panel: whether it shows, the read out and the newest that came, and what a person picked on
/// it; the add out, and what the last one came to. In the workbench's `Model`, beside the rest of
/// what the workbench shows.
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
    /// How many times "add" was pressed this run: each add is told by its number.
    pressed: u64,
    /// The add out: at most one. No read is asked while it is.
    adding: Option<Adding>,
    /// What the last add came to, kept until the next press.
    added: Option<Added>,
    /// "Add" was pressed since the newest read came: it cannot be pressed again before another.
    stale: bool,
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

/// What the last add came to, and whether the sibling it copied starts its emulator.
struct Added {
    starts_emulator: bool,
    came: Came,
}

enum Came {
    /// Not sent: why, in both languages.
    NotSent(Said),
    /// Sent: what `run_add` came to.
    Run(AddRun),
    /// The thread that ran it panicked: whether it was added is not known.
    Panicked(String),
}

impl AddPanel {
    /// The newest read that came, if it came.
    fn panel(&self) -> Option<&Panel> {
        self.read.as_ref()?.as_ref().ok()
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

/// "Close": what was read and picked stays for the next time it opens, which reads again.
pub fn closed(ui: &Ui) {
    ui.model.borrow_mut().add_panel_mut().open = false;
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

/// A read, on a thread of its own, unless one is out or an add is: of the installation folder, with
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
        if state.out.is_some() || state.adding.is_some() {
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
/// journal of each installer operation it names; what was picked and can no longer be goes; "add"
/// may be pressed again on it.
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
    /// An add is out: the panel says what it does.
    Adding,
    /// No read came, or the newest failed.
    Unread,
    Reading,
    /// "Add" was pressed since the newest read came.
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
/// no add out and none pressed since that read; every prerequisite met; an emulator that is free, a
/// game and its server picked; the name and the backends right; the idle action passing for that
/// game and server; the way foretold and the root's Lab known.
fn readiness(state: &AddPanel, chosen: &Chosen<'_>) -> Result<Ready, Off> {
    if state.adding.is_some() {
        return Err(Off::Adding);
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
        not_sent(ui, seq, Said::new(zh.add_not_sent_runtime, en.add_not_sent_runtime), &line);
        return;
    }
    let held = match hold_add_mutex(&root) {
        Ok(Some(held)) => held,
        Ok(None) => {
            let said = Said::new(zh.add_not_sent_other, en.add_not_sent_other);
            not_sent(ui, seq, said, "another console holds the root's add mutex");
            return;
        }
        Err(why) => {
            let said = Said::new(
                fill(zh.add_not_sent_mutex, &[why.zh.as_str()]),
                fill(en.add_not_sent_mutex, &[why.en.as_str()]),
            );
            not_sent(ui, seq, said, &format!("the root's add mutex was not taken: {why}"));
            return;
        }
    };
    let Ready { request, route, program, game, starts_emulator, .. } = ready;
    {
        let mut model = ui.model.borrow_mut();
        model.add_panel_mut().adding = Some(Adding {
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
        not_sent(ui, seq, said, &format!("no thread to add on: {why}"));
        return;
    }
    paint(ui);
    ui.paint_log_notes();
}

/// A press not sent: why, as what the add came to, and in the log.
fn not_sent(ui: &Ui, seq: u64, why: Said, line: &str) {
    report::log(ADD_THREAD, &format!("add {seq} not sent: {line}"));
    ui.model.borrow_mut().add_panel_mut().added = Some(Added {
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
/// name: they are let go, and the next read offers others.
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
        let starts_emulator = state.adding.take().is_some_and(|adding| adding.starts_emulator);
        if added {
            state.picks.alias = None;
            state.picks.emulator = None;
        }
        state.added = Some(Added {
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

/// The panel in the words of `labels`: what the newest read found, with what was picked on it; the
/// add's button, what it does and why it is off; the add out, and what the last one came to.
fn shown(state: &AddPanel, labels: &Labels) -> Shown {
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
            adding: state.adding.is_some(),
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
    // The add: whether it can be pressed, and why not; what a press does, or the add out.
    match readiness(state, &chosen) {
        Ok(_) => data.add_enabled = true,
        Err(off) => data.add_off = off_text(&off, labels, lang).into(),
    }
    if let Some(adding) = &state.adding {
        data.progress = progress_text(adding, labels).into();
    } else if let Some(panel) = panel {
        data.add_after = after_text(panel, game, picks.server.as_deref(), labels, lang).into();
    }
    if let Some(added) = &state.added {
        let result = result_shown(added, labels, lang);
        data.result = result.text.into();
        data.result_failed = result.failed;
        data.result_warning = result.warning;
        data.result_lab = result.lab.into();
        data.result_reread = result.reread;
    }
    shown
}

/// Why "add" cannot be pressed, in the words of `labels`; nothing while an add is out, which the
/// panel says in its place.
fn off_text(off: &Off, labels: &Labels, lang: Lang) -> String {
    match off {
        Off::Adding => String::new(),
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

/// What the last add came to, as the panel shows it: its sentence, red or amber; the Lab's own words
/// under it; whether "read again" is offered there.
struct ResultShown {
    text: String,
    failed: bool,
    warning: bool,
    lab: String,
    reread: bool,
}

/// What the last add came to, in the words of `labels`. Added: `AddResult::said`, and that the new
/// application's emulator is started once it is resumed when the sibling copied starts its own.
/// Added and not checked: the Lab's own words alone, in amber. Every other end, in red: its sentence
/// (`AddResult::said`, or the console's own for an add not sent, not run, left running or whose
/// thread failed), the Lab's own words under it when it answered, and under an interrupted add
/// "read again".
fn result_shown(added: &Added, labels: &Labels, lang: Lang) -> ResultShown {
    let failed = |text: String| ResultShown { text, failed: true, warning: false, lab: String::new(), reread: false };
    let run = match &added.came {
        Came::NotSent(why) => return failed(why.in_lang(lang).to_owned()),
        Came::Panicked(why) => return failed(fill(labels.add_panicked, &[why.as_str()])),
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
    let lab = result.lab().map(|lab| lab_text(lab, labels, lang)).unwrap_or_default();
    match result {
        AddResult::Added { .. } => {
            let mut lines = vec![sentence];
            if added.starts_emulator {
                lines.push(starts_emulator_said().in_lang(lang).to_owned());
            }
            ResultShown { text: lines.join("\n"), failed: false, warning: false, lab: String::new(), reread: false }
        }
        AddResult::Unchecked { .. } => {
            ResultShown { text: lab, failed: false, warning: true, lab: String::new(), reread: false }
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
/// Lab wrote it, a row of the Lab's as its words, any other as its JSON.
fn lab_text(lab: &LabWords, labels: &Labels, lang: Lang) -> String {
    let mut lines = vec![fill(labels.add_lab_outcome, &[lab.outcome.as_str()])];
    if let Some(message) = &lab.message {
        lines.push(fill(labels.add_lab_message, &[message.as_str()]));
    }
    if !lab.next.is_empty() {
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
    let Shown { data, emulators, games, servers, notes, alias } = {
        let model = ui.model.borrow();
        shown(model.add_panel(), labels)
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
