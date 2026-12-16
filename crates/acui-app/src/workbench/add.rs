// SPDX-License-Identifier: GPL-3.0-only
//! The console's panel "add an instance" (Workflow #492 slice C2), in the main page's place while
//! it is open: "+ Add Instance" opens it, and it only shows. What it shows is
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
//! pair until a person picks one, checked as they are picked (`backend_problem`). The add itself is
//! the next slice's: its button is off, and says so.

use std::any::Any;
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use acui_source::add_instance::{
    alias_trouble, backend_problem, offered_alias, phones_not_here, read_panel, AddPath, Ask,
    EmulatorRow, GameChoice, Gate, Item, Lang, LeftAdd, Online, Panel, Pending, RuntimeNow, Said,
    Take, CAPTURE_BACKENDS, DEFAULT_BACKEND, TOUCH_BACKENDS,
};
use serde_json::Value;
use slint::SharedString;

use super::model::{Link, Model};
use super::paint::{put_text, sync};
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, outcome_short, Labels, Language};
use crate::ui::Ui;
use crate::{AddChoice, AddPanelData};

/// The thread a read runs on, and what the technical log's lines of the panel are under.
pub const THREAD: &str = "acui-add-instance";

/// The kind of an add's own operation, the one that writes the configuration: the only kind
/// `acui_source::add_instance` takes for an add's.
const ADD_KIND: &str = "config_replace";

/// The panel: whether it shows, the read out and the newest that came, and what a person picked on
/// it. In the workbench's `Model`, beside the rest of what the workbench shows.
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

/// The installation folder this console belongs to: what the panel reads. With none, "+ Add
/// Instance" is off.
fn install_root(ui: &Ui) -> Option<PathBuf> {
    ui.launcher.as_ref().ok()?.root.clone()
}

/// "+ Add Instance": the panel opens, and reads unless a read is out.
pub fn opened(ui: &Ui) {
    if install_root(ui).is_none() {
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

/// A read, on a thread of its own, unless one is out: of the installation folder, with what the
/// console knows of the Runtime now. A thread that does not start is the read's answer, and in the
/// log.
fn ask(ui: &Ui) {
    let Some(root) = install_root(ui) else {
        return;
    };
    let runtime = runtime_now(ui);
    let seq = {
        let mut model = ui.model.borrow_mut();
        let state = model.add_panel_mut();
        if state.out.is_some() {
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
/// journal of each installer operation it names; what was picked and can no longer be goes.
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

/// The panel in the words of `labels`: what the newest read found, with what was picked on it.
fn shown(state: &AddPanel, labels: &Labels) -> Shown {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
    let picks = &state.picks;
    let mut shown = Shown {
        data: AddPanelData {
            open: state.open,
            reading: state.out.is_some(),
            phones: phones_not_here().in_lang(lang).into(),
            advanced_open: picks.advanced,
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
    let panel = state.panel();
    let game = panel.and_then(|panel| game_of(panel, picks.game.as_deref()?));
    if let Some(panel) = panel {
        data.path = match panel.path {
            Some(AddPath::Running) => labels.add_path_running,
            Some(AddPath::Stopped) => labels.add_path_stopped,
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
    let taken = panel.map(Panel::taken).unwrap_or_default();
    let offered = game.zip(picks.emulator).map(|(game, index)| {
        offered_alias(&game.label, &game.game, index, game.alias_limit, &taken)
    });
    shown.alias = picks.alias.clone().or_else(|| offered.clone()).unwrap_or_default();
    if let Some(game) = game.filter(|_| picks.alias.is_some() || offered.is_some()) {
        if let Some(trouble) = alias_trouble(&shown.alias, game.alias_limit, &taken) {
            data.alias_trouble = trouble.in_lang(lang).into();
        }
    }
    data.alias_note = match (&offered, &picks.alias) {
        (None, None) => labels.add_alias_waits.to_owned(),
        (Some(offered), Some(typed)) if typed != offered => fill(labels.add_alias_offered, &[offered]),
        _ => String::new(),
    }
    .into();
    // The backends: as picked, else the game's own pair, else Nemu's.
    let (touch, capture) = game.map_or_else(
        || (DEFAULT_BACKEND.to_owned(), DEFAULT_BACKEND.to_owned()),
        |game| game.backends.clone(),
    );
    let touch = picks.touch.clone().unwrap_or(touch);
    let capture = picks.capture.clone().unwrap_or(capture);
    data.touch_index = index_of(&TOUCH_BACKENDS, &touch);
    data.capture_index = index_of(&CAPTURE_BACKENDS, &capture);
    if let Some(problem) = backend_problem(&touch, &capture) {
        data.backend_trouble = problem.in_lang(lang).into();
    }
    shown
}

/// The panel as it stands, into the window: its words in the language shown, its lists a row at a
/// time, and the name's field only when it holds another name. And "+ Add Instance": off, and why,
/// with no installation folder to read.
pub fn paint(ui: &Ui) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let labels = ui.labels();
    let offered = install_root(ui).is_some();
    window.set_add_offered(offered);
    let unavailable = if offered { "" } else { labels.add_instance_unavailable };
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
