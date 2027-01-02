// SPDX-License-Identifier: GPL-3.0-only
//! What the windows of this process share, on the event loop only: the
//! language shown, the text size, the theme, what the settings file holds that
//! this run could not take, the launcher and its view, the workbench's reads and
//! what they left, and the windows themselves — the workbench, which is the main
//! window, and the ledger windows opened from it, at most one per source. A window
//! takes its words from here
//! at the moment it paints, and a language, text size or theme picked in any
//! window is applied to every window at once.
//!
//! `main` holds the one strong reference for the length of the event loop and
//! lets it go once the loop is over, after every window is hidden; the
//! thread-local slot holds a weak one. That is how a worker's result, handed to
//! the event loop, and every window's callback find the shared state without
//! holding it: nothing a window holds keeps it alive.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use acui_model::{agent_harness, developer};
use acui_source::workbench::adb_gate::GateMode;
use acui_model::scheme::{caption_of, caption_shown, CaptionLook};
use acui_rows::LedgerView;
use acui_source::SourceMode;
use slint::{
    CloseRequestResponse, ComponentHandle, Image, PlatformError, Rgba8Pixel, SharedPixelBuffer,
    Timer, TimerMode,
};

use crate::backdrop::{self, Trouble};
use crate::install::InstallIssue;
use crate::launcher::{self, Launcher, LauncherView};
use crate::ledger::paint::shared;
use crate::ledger::resume::ResumeElsewhere;
use crate::ledger::{self, LedgerHandle, OpenArgs};
use crate::report;
use crate::settings::{ColorScheme, Settings, SettingsFile, SettingsIssue, TextSize, Theme};
use crate::skin::{self, Closing, Skins, WindowKey};
use crate::strings::{fill, Labels, Language};
use crate::workbench::model::{AccountsNote, Model};
use crate::workbench::{self, Reading};
use crate::{Feel, LedgerWindow, Look, Scale, Strings, WorkbenchWindow};

/// #524 509l: whether the system shows apps dark, as Windows keeps it now; not where that
/// cannot be read, which shows light there.
pub fn system_dark() -> bool {
    acui_glass::system_dark().unwrap_or(false)
}

/// The shared look on one window, of either kind: the words of the language
/// shown, the text size's factor, the theme's skin, and the three boxes on what
/// is picked. A new window gets it before it shows.
macro_rules! apply_appearance {
    ($window:expr, $ui:expr, $key:expr) => {{
        let (window, ui) = ($window, $ui);
        fill_strings(window.global::<Strings>(), ui.labels());
        let size = ui.text_size.get();
        window.global::<Scale>().set_factor(size.factor());
        window.set_text_size_index(size.index());
        window.set_language_index(language_index(ui.language.get()));
        window.set_theme_index(ui.theme.get().index());
        let scheme = ui.color_scheme.get();
        window.set_scheme_index(scheme.index());
        window.global::<Look>().set_scheme(scheme.index());
        window.global::<Look>().set_shown(scheme.shown(crate::ui::system_dark()).index());
        // #524 509o: the console's windows draw its background and cards; the wizard does not.
        window.global::<Look>().set_with_backdrop(true);
        // #524 509s: and the picture in the gradient's place, while one is loaded.
        let picture = ui.backdrop_picture();
        window.global::<Look>().set_has_picture(picture.is_some());
        window.global::<Look>().set_picture(picture.unwrap_or_default());
        // How a held button and a dropdown handle, by the settings file (`acui_model::tuning`).
        let tuned = acui_model::tuning::get();
        window.global::<Feel>().set_hold(tuned.hold_to_confirm_ms());
        window.global::<Feel>().set_list_rows(tuned.dropdown_rows());
        skin::apply_before_show(window.global::<Look>(), ui, $key);
    }};
}

pub struct Ui {
    pub language: Cell<Language>,
    pub text_size: Cell<TextSize>,
    pub theme: Cell<Theme>,
    /// #524 509l: light or dark in the flat skin.
    pub color_scheme: Cell<ColorScheme>,
    /// The developer declaration as it stands now: the settings file's at the start, then the
    /// settings page's switch ([`Ui::developer_switches_shown`] is its gate).
    pub developer: Cell<bool>,
    /// An agent harness installed, as it stands now: the settings file's at the start, then the
    /// settings page's switch; with the developer declaration the gate of how to use the Lab
    /// directly ([`Ui::lab_entries_shown`]).
    pub agent_harness: Cell<bool>,
    /// Each window's look, by the theme.
    pub skins: Skins,
    /// The settings file the boxes save to.
    pub settings: SettingsFile,
    /// The pauses no window here offers a resume for, by the settings file: each
    /// ledger window takes them as it opens, and the workbench's model has its own.
    resume_elsewhere: ResumeElsewhere,
    pub notices: RefCell<Notices>,
    /// The launcher of this run's state root, or why this run has none: then
    /// the workbench says so in red, and Start and the ledger window are off.
    pub launcher: Result<Launcher, InstallIssue>,
    pub launcher_view: RefCell<LauncherView>,
    /// What the workbench's reads left.
    pub model: RefCell<Model>,
    /// The workbench's reading threads, while they run.
    pub reading: RefCell<Option<Reading>>,
    /// The main window, from just before it shows until the event loop is over.
    workbench: RefCell<Option<WorkbenchWindow>>,
    pub device_windows: crate::device_window::Windows,
    /// The ledger windows open now, by id.
    ledgers: RefCell<BTreeMap<u64, Rc<LedgerHandle>>>,
    /// The id the next ledger window gets.
    next_id: Cell<u64>,
    /// The workbench was asked to close while an unlock ran: it stayed, and
    /// says why until the unlock is over.
    pub close_refused: Cell<bool>,
    /// #524 509p: the title bar each window was last asked for, so that the system is asked
    /// again, and the log hears of it, only when the look changes.
    captions: RefCell<BTreeMap<WindowKey, CaptionLook>>,
    /// #524 509s: the background picture (`crate::backdrop`).
    backdrop: RefCell<BackdropState>,
}

/// #524 509s: the picture the settings file names; the count of reads begun, by which an answer
/// of one a later pick, clear or time-out let go of is dropped; the clock of the read out; the
/// image while one is loaded; and why none shows.
#[derive(Default)]
struct BackdropState {
    path: Option<std::path::PathBuf>,
    generation: u64,
    timer: Option<Timer>,
    picture: Option<Image>,
    trouble: Option<Trouble>,
    /// #524 509w: the dialog is open, on its own thread, and has not answered yet.
    picking: bool,
}

/// The settings file's problems: what it held at the start that this run could
/// not take, and the last save's failure, shown until a save succeeds. Then
/// why the last ledger window asked for could not be made or shown, until one
/// is.
pub struct Notices {
    pub settings: Vec<SettingsIssue>,
    pub save: Option<SettingsIssue>,
    pub window: Option<String>,
}

thread_local! {
    static CURRENT: RefCell<Weak<Ui>> = RefCell::new(Weak::new());
}

impl Ui {
    /// The shared state, with the thread-local slot pointed at it.
    pub fn new(
        language: Language,
        stored: &Settings,
        settings: SettingsFile,
        issues: Vec<SettingsIssue>,
        launcher: Result<Launcher, InstallIssue>,
    ) -> Rc<Self> {
        let checked_root =
            launcher.as_ref().ok().and_then(|launcher| launcher.checked_root.clone());
        let launcher_view = LauncherView::new(launcher.is_ok(), checked_root);
        let ui = Rc::new(Self {
            language: Cell::new(language),
            text_size: Cell::new(stored.text_size),
            theme: Cell::new(stored.theme),
            color_scheme: Cell::new(stored.color_scheme),
            developer: Cell::new(stored.developer),
            agent_harness: Cell::new(stored.agent_harness),
            skins: Skins::detect(),
            settings,
            resume_elsewhere: stored.resume_elsewhere.clone(),
            notices: RefCell::new(Notices { settings: issues, save: None, window: None }),
            launcher,
            launcher_view: RefCell::new(launcher_view),
            model: RefCell::new(Model::new(stored.resume_elsewhere.clone())),
            reading: RefCell::new(None),
            workbench: RefCell::new(None),
            device_windows: crate::device_window::Windows::default(),
            ledgers: RefCell::new(BTreeMap::new()),
            next_id: Cell::new(1),
            close_refused: Cell::new(false),
            captions: RefCell::new(BTreeMap::new()),
            backdrop: RefCell::new(BackdropState {
                path: stored.backdrop_image.clone(),
                ..BackdropState::default()
            }),
        });
        CURRENT.with(|current| *current.borrow_mut() = Rc::downgrade(&ui));
        ui
    }

    /// The table of the language shown now; taken again at every paint.
    pub fn labels(&self) -> &'static Labels {
        self.language.get().labels()
    }

    /// Whether unlock-owner runs now: the workbench does not close meanwhile.
    pub fn unlocking(&self) -> bool {
        self.launcher.as_ref().is_ok_and(|launcher| launcher.unlocking())
    }

    pub fn workbench(&self) -> Option<WorkbenchWindow> {
        self.workbench.borrow().as_ref().map(|window| window.clone_strong())
    }

    /// The ledger window `id`, while it is open.
    pub fn ledger(&self, id: u64) -> Option<Rc<LedgerHandle>> {
        self.ledgers.borrow().get(&id).cloned()
    }

    /// The ledger windows open now, taken out of the registry: nothing holds
    /// the registry while they paint.
    pub fn ledgers(&self) -> Vec<Rc<LedgerHandle>> {
        self.ledgers.borrow().values().cloned().collect()
    }

    /// The main window: its callbacks, the shared look and every line it
    /// shows, then shown.
    pub fn show_workbench(&self, window: WorkbenchWindow) -> Result<(), PlatformError> {
        install_workbench(&window);
        apply_appearance!(&window, self, WindowKey::Workbench);
        window.set_developer_declared(self.developer.get());
        window.set_agent_harness_declared(self.agent_harness.get());
        *self.workbench.borrow_mut() = Some(window.clone_strong());
        self.paint_workbench();
        self.paint_notices();
        launcher::paint(self);
        window.show()?;
        self.skins.after_show(WindowKey::Workbench);
        // #524 509p: its title bar in the look, as soon as it has a native window.
        self.refresh_shown();
        Ok(())
    }

    /// The ledger window of `mode`: the one open is shown again; else a new
    /// one, with the shared look and every line painted before it shows, and
    /// its reader started after, so nothing is read before the window is up.
    /// `tab` is a new window's first tab. A window that cannot be made or
    /// shown is said on the workbench, and in the log. With no state root
    /// there is nothing to open: the entry is off.
    pub fn open_ledger(&self, mode: SourceMode, tab: Option<LedgerView>) {
        let Ok(launcher) = &self.launcher else {
            return;
        };
        // A window closed a moment ago and not out of the registry yet is not
        // shown again: it reads nothing more.
        let open = self
            .ledgers()
            .into_iter()
            .find(|handle| handle.mode() == mode && !handle.is_closed());
        if let Some(open) = open {
            // Slint 1.17 has no call that brings a window to the front.
            open.window.window().set_minimized(false);
            self.window_shown(open.window.show());
            return;
        }
        let window = match LedgerWindow::new() {
            Ok(window) => window,
            Err(error) => {
                self.window_shown(Err(error));
                return;
            }
        };
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let open = OpenArgs {
            state_root: launcher.state_root.clone(),
            mode,
            tab,
            resume_elsewhere: self.resume_elsewhere.clone(),
        };
        let handle = LedgerHandle::new(id, window, open);
        apply_appearance!(&handle.window, self, WindowKey::Ledger(id));
        // The export row's reach as the window opens: `report_export_default` of the settings
        // file (`acui_model::tuning`), the last 24 hours unless it says otherwise.
        handle.window.set_export_window(acui_model::tuning::get().report_export_index());
        ledger::install_callbacks(&handle);
        handle.window.window().on_close_requested(move || match current() {
            Some(ui) => ui.close_ledger(id),
            None => CloseRequestResponse::HideWindow,
        });
        self.ledgers.borrow_mut().insert(id, Rc::clone(&handle));
        self.paint_notices();
        launcher::paint(self);
        handle.refresh(self);
        if let Err(error) = handle.window.show() {
            // Nothing was read: the window goes as it came.
            self.skins.window_closing(WindowKey::Ledger(id));
            let removed = self.ledgers.borrow_mut().remove(&id);
            drop(removed);
            self.window_shown(Err(error));
            return;
        }
        self.skins.after_show(WindowKey::Ledger(id));
        self.window_shown(Ok(()));
        handle.start(None);
        // #524 509p: its title bar in the look, as soon as it has a native window.
        self.refresh_shown();
    }

    /// What became of a ledger window asked for: a failure stays on the
    /// workbench until one shows, and goes to the log.
    pub(crate) fn window_shown(&self, shown: Result<(), PlatformError>) {
        let failure = shown.err().map(|error| error.to_string());
        if let Some(error) = &failure {
            report::log("acui-window", &fill(self.labels().window_failed, &[error]));
        }
        self.notices.borrow_mut().window = failure;
        self.paint_notices();
    }

    /// A ledger window a person closed: its timers stop and its reads in flight
    /// are let go at once (`LedgerHandle::close`), whether or not it fades. A
    /// window with nothing to fade loses its native frame now and hides on this
    /// answer; it leaves the registry once the close has been handled, so the
    /// window is never let go inside its own callback. One with a frame of its
    /// own stays through its fade (`Ui::finish_ledger_close`).
    fn close_ledger(&self, id: u64) -> CloseRequestResponse {
        let key = WindowKey::Ledger(id);
        // A window of this id is never made again; what its bar was asked for goes with it.
        self.captions.borrow_mut().remove(&key);
        let closing = self.skins.begin_close(self, key);
        if matches!(closing, Closing::Underway) {
            return CloseRequestResponse::KeepWindowShown;
        }
        if let Some(handle) = self.ledger(id) {
            handle.close();
        }
        let Closing::FadingFor(fade) = closing else {
            self.skins.window_closing(key);
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(ui) = current() {
                    let removed = ui.ledgers.borrow_mut().remove(&id);
                    drop(removed);
                }
            });
            return CloseRequestResponse::HideWindow;
        };
        Timer::single_shot(fade, move || {
            if let Some(ui) = current() {
                ui.finish_ledger_close(id);
            }
        });
        CloseRequestResponse::KeepWindowShown
    }

    /// A ledger window's fade has run out: hidden, its native frame off, and let
    /// go. A window that does not hide is said in the log.
    fn finish_ledger_close(&self, id: u64) {
        if let Some(handle) = self.ledger(id) {
            if let Err(error) = handle.window.hide() {
                report::log("acui-window", &format!("acui-ledger-{id}: {error}"));
            }
        }
        self.skins.window_closing(WindowKey::Ledger(id));
        let removed = self.ledgers.borrow_mut().remove(&id);
        drop(removed);
    }

    /// After the event loop: the reading threads told to end, every native frame
    /// off, then every window hidden and let go, before the shared state itself
    /// goes. A window that does not hide is said in the log.
    pub fn close_all(&self) {
        workbench::stop(self);
        self.device_windows.close_all();
        self.skins.detach_all();
        let ledgers = std::mem::take(&mut *self.ledgers.borrow_mut());
        for handle in ledgers.values() {
            handle.close();
            if let Err(error) = handle.window.hide() {
                report::log("acui-window", &format!("acui-ledger-{}: {error}", handle.id));
            }
        }
        drop(ledgers);
        let workbench = self.workbench.borrow_mut().take();
        if let Some(window) = workbench {
            if let Err(error) = window.hide() {
                report::log("acui-window", &format!("workbench: {error}"));
            }
        }
    }

    /// A language picked in either kind of window: saved, then shown at once
    /// in every window — the labels each draws, the lines it fills and the
    /// notices, the save's failure among them. A ledger window's repaint holds
    /// its state's lock for the paint only, so it does not wait on a read in
    /// flight. Setting a box's index from here does not call `selected` again.
    pub fn set_language(&self, language: Language) {
        let saved = self.settings.save_language(language);
        self.language.set(language);
        self.device_windows.refresh(self);
        let labels = self.labels();
        let index = language_index(language);
        if let Some(window) = self.workbench() {
            fill_strings(window.global::<Strings>(), labels);
            window.set_language_index(index);
        }
        for handle in self.ledgers() {
            fill_strings(handle.window.global::<Strings>(), labels);
            handle.window.set_language_index(index);
        }
        self.skins.paint_failures(self);
        self.settings_saved(saved);
        self.paint_workbench();
        launcher::paint(self);
        for handle in self.ledgers() {
            handle.refresh(self);
        }
    }

    /// A text size picked in either kind of window: applied now in every
    /// window, through the one scale property. Only the text size is written:
    /// the language is the file's own, or a `--lang` override that this run
    /// must not save over it. A save that fails still leaves the size applied,
    /// and says so at the top. The caption band grows with the text, so a
    /// window's own frame is told its new measures.
    pub fn set_text_size(&self, size: TextSize) {
        let saved = self.settings.save_text_size(size);
        self.text_size.set(size);
        self.device_windows.refresh(self);
        if let Some(window) = self.workbench() {
            window.global::<Scale>().set_factor(size.factor());
            window.set_text_size_index(size.index());
            self.skins.geometry_changed(self, WindowKey::Workbench);
        }
        for handle in self.ledgers() {
            handle.window.global::<Scale>().set_factor(size.factor());
            handle.window.set_text_size_index(size.index());
            self.skins.geometry_changed(self, WindowKey::Ledger(handle.id));
        }
        self.settings_saved(saved);
    }

    /// A theme picked in either kind of window: applied now in every window,
    /// through each window's own look. Only the theme is written, as with the
    /// text size; a save that fails still leaves the theme applied, and says so
    /// at the top.
    pub fn set_theme(&self, theme: Theme) {
        let saved = self.settings.save_theme(theme);
        self.theme.set(theme);
        if let Some(window) = self.workbench() {
            window.set_theme_index(theme.index());
            self.skins.switch(self, WindowKey::Workbench, theme);
        }
        for handle in self.ledgers() {
            handle.window.set_theme_index(theme.index());
            self.skins.switch(self, WindowKey::Ledger(handle.id), theme);
        }
        // #524 509p: the Aero skin's title bar is light, the flat skin's the look's.
        self.refresh_shown();
        // The save rewrote the line a bad value stood on, so the warning the
        // start gave about that line ("kept as it is") is no longer true.
        if saved.is_ok() {
            self.notices.borrow_mut().settings.retain(|issue| {
                !matches!(issue, SettingsIssue::UnknownValue { key: "theme", .. })
            });
        }
        self.settings_saved(saved);
    }

    /// #524 509l, 509o: the look picked in either kind of window's box, or on the workbench's
    /// choice card: applied now in every window, through each window's own look, and saved, as
    /// the theme is; a save that fails still leaves it applied, and says so at the top.
    pub fn set_color_scheme(&self, scheme: ColorScheme) {
        let saved = self.settings.save_color_scheme(scheme);
        self.color_scheme.set(scheme);
        if let Some(window) = self.workbench() {
            window.set_scheme_index(scheme.index());
            window.global::<Look>().set_scheme(scheme.index());
        }
        for handle in self.ledgers() {
            handle.window.set_scheme_index(scheme.index());
            handle.window.global::<Look>().set_scheme(scheme.index());
        }
        self.refresh_shown();
        if saved.is_ok() {
            self.notices.borrow_mut().settings.retain(|issue| {
                !matches!(issue, SettingsIssue::UnknownValue { key: "color_scheme", .. })
            });
        }
        self.settings_saved(saved);
    }

    /// The one gate of the switches only a developer should see: shown when the developer
    /// declaration is made, as the settings page's switch stands now (not as the file was read
    /// at the start), else hidden, each keeping its value. Since Runtime 0.12.197 it holds the
    /// Runtime's settings of the tier `developer` (the adb gate's three) and how the adb gate
    /// stands, on the settings page (`workbench::paint::settings`). Never the warning of a program
    /// the gate turned away, which is for everyone.
    pub fn developer_switches_shown(&self) -> bool {
        self.developer.get()
    }

    /// The developer declaration turned on or off on the settings page: saved (`"yes"`, or the
    /// key's lines removed), and so for the rest of this run whether or not the save went
    /// through, a failure said at the top, as the boxes' are. A gate
    /// ([`Self::developer_switches_shown`]: the developer settings show or go at once), and with
    /// the agent harness the gate of how to use the Lab directly ([`Self::lab_entries_shown`]),
    /// whose words are painted again at once.
    pub fn set_developer(&self, declared: bool) {
        let saved = self.settings.save_developer(declared);
        self.developer.set(declared);
        if let Some(window) = self.workbench() {
            window.set_developer_declared(declared);
        }
        // The save rewrote or removed the line a value not understood stood on.
        if saved.is_ok() {
            self.notices.borrow_mut().settings.retain(|issue| {
                !matches!(issue, SettingsIssue::UnknownValue { key: developer::KEY, .. })
            });
        }
        self.settings_saved(saved);
        self.paint_lab_entries_gate();
        workbench::paint::settings(self);
    }

    /// Whether the console shows a person how to use the Lab directly, the command lines of the
    /// Lab it would have them run (it never runs them itself): when the developer declaration is
    /// made or an agent harness is installed, as the settings page's switches stand now
    /// (`acui_model::agent_harness::lab_entries_shown`). With neither, the setup wizard left the
    /// Lab's entries for agents out, and the console's words say how to see them instead.
    pub fn lab_entries_shown(&self) -> bool {
        agent_harness::lab_entries_shown(self.developer.get(), self.agent_harness.get())
    }

    /// The agent harness turned on or off on the settings page, saved and said as the developer
    /// declaration is ([`Self::set_developer`]).
    pub fn set_agent_harness(&self, installed: bool) {
        let saved = self.settings.save_agent_harness(installed);
        self.agent_harness.set(installed);
        if let Some(window) = self.workbench() {
            window.set_agent_harness_declared(installed);
        }
        if saved.is_ok() {
            self.notices.borrow_mut().settings.retain(|issue| {
                !matches!(issue, SettingsIssue::UnknownValue { key: agent_harness::KEY, .. })
            });
        }
        self.settings_saved(saved);
        self.paint_lab_entries_gate();
    }

    /// Everything [`Self::lab_entries_shown`] gates, painted again: the note of the instances'
    /// card, the cards' reasons, the add panel and the external runners' panel.
    fn paint_lab_entries_gate(&self) {
        self.paint_add_instance_note();
        workbench::paint::cards(self);
        workbench::add::paint(self);
        workbench::runners::paint(self);
    }

    /// The note under "+ Add Application": how an application on a phone is added names the Lab's
    /// command only while [`Self::lab_entries_shown`].
    pub fn paint_add_instance_note(&self) {
        let Some(window) = self.workbench() else {
            return;
        };
        let labels = self.labels();
        let note = if self.lab_entries_shown() { labels.add_instance_note } else { labels.add_instance_note_plain };
        window.global::<Strings>().set_add_instance_note(note.into());
    }

    /// #524 509o: a look picked on the workbench's choice card, by its place there (light, dark,
    /// black); never the system's, which only the box picks. A place the card does not have is
    /// this program's fault: said in the log, and nothing changes.
    pub fn pick_color_scheme(&self, index: i32) {
        match ColorScheme::from_card(index) {
            Some(scheme) => self.set_color_scheme(scheme),
            None => report::log(
                "acui-settings",
                &format!("the choice card of the looks has no choice {index}: nothing changes"),
            ),
        }
    }

    /// #524 509s: the background picture while one is loaded.
    pub fn backdrop_picture(&self) -> Option<Image> {
        self.backdrop.borrow().picture.clone()
    }

    /// #524 509s: reads the picture the settings file names, if any, off this thread: at the
    /// start, and as one is picked or the gradient picked again. The gradient shows until it
    /// lands; one that does not land within `backdrop::load_timeout`, or cannot be had, leaves the
    /// gradient, and says why at the top of the windows and in the log.
    pub fn load_backdrop(&self) {
        let (path, generation) = {
            let mut state = self.backdrop.borrow_mut();
            state.generation += 1;
            state.timer = None;
            state.picture = None;
            state.trouble = None;
            (state.path.clone(), state.generation)
        };
        self.paint_backdrop();
        self.paint_notices();
        let Some(path) = path else {
            return;
        };
        let begun = backdrop::load(path, move |read| {
            report::post(backdrop::THREAD, move || {
                if let Some(ui) = current() {
                    ui.backdrop_landed(generation, read);
                }
            });
        });
        if let Err(trouble) = begun {
            self.backdrop_failed(trouble);
            return;
        }
        let timer = Timer::default();
        timer.start(TimerMode::SingleShot, backdrop::load_timeout(), move || {
            if let Some(ui) = current() {
                ui.backdrop_timed_out(generation);
            }
        });
        self.backdrop.borrow_mut().timer = Some(timer);
    }

    /// What read `generation` came to: shown, or why not; dropped when a later pick, clear or
    /// time-out let it go.
    fn backdrop_landed(
        &self,
        generation: u64,
        read: Result<SharedPixelBuffer<Rgba8Pixel>, Trouble>,
    ) {
        if self.backdrop.borrow().generation != generation {
            report::log_quiet(backdrop::THREAD, "a picture read let go of landed: dropped");
            return;
        }
        match read {
            Ok(pixels) => {
                let line = format!("the background picture shows ({} x {})", pixels.width(), pixels.height());
                {
                    let mut state = self.backdrop.borrow_mut();
                    state.timer = None;
                    state.picture = Some(Image::from_rgba8(pixels));
                }
                report::log_quiet(backdrop::THREAD, &line);
                self.paint_backdrop();
            }
            Err(trouble) => self.backdrop_failed(trouble),
        }
    }

    /// Read `generation` gave no answer in time: let go of, and the gradient stays.
    fn backdrop_timed_out(&self, generation: u64) {
        {
            let mut state = self.backdrop.borrow_mut();
            if state.generation != generation || state.timer.is_none() {
                return;
            }
            state.generation += 1;
        }
        self.backdrop_failed(Trouble::TooSlow);
    }

    fn backdrop_failed(&self, trouble: Trouble) {
        report::log(
            backdrop::THREAD,
            &format!("the background picture is not shown, the gradient is: {trouble}"),
        );
        {
            let mut state = self.backdrop.borrow_mut();
            state.timer = None;
            state.picture = None;
            state.trouble = Some(trouble);
        }
        self.paint_backdrop();
        self.paint_notices();
    }

    /// Every window's background picture as it stands: drawn only in light and dark
    /// (`Look.backdrop`).
    fn paint_backdrop(&self) {
        let picture = self.backdrop_picture();
        if let Some(window) = self.workbench() {
            paint_picture(&window.global::<Look>(), picture.as_ref());
            // The card offers the gradient back while a picture is set, loaded or not.
            window.set_backdrop_picture_set(self.backdrop_set());
        }
        for handle in self.ledgers() {
            paint_picture(&handle.window.global::<Look>(), picture.as_ref());
        }
    }

    /// #524 509s: "choose a background picture" on the choice card: the system's dialog, owned by
    /// the workbench; a file picked is saved as the setting (a save that fails still shows it, and
    /// says so, as any box does) and read. Closing the dialog changes nothing.
    ///
    /// #524 509w: the dialog runs on a thread of its own (`acui_glass::pick_picture`), so this
    /// window's thread goes on drawing and reading while it is open; its answer comes back here
    /// (`picked_backdrop`). One dialog at a time: a second ask while one is open does nothing.
    pub fn pick_backdrop(&self) {
        let Some(window) = self.workbench() else {
            return;
        };
        if std::mem::replace(&mut self.backdrop.borrow_mut().picking, true) {
            return;
        }
        let labels = self.labels();
        let handle = window.window().window_handle();
        let asked = acui_glass::pick_picture(
            &handle,
            labels.backdrop_dialog_title,
            labels.backdrop_kinds,
            |picked| {
                report::post(backdrop::THREAD, move || {
                    if let Some(ui) = current() {
                        ui.picked_backdrop(picked);
                    }
                });
            },
        );
        if let Err(error) = asked {
            self.backdrop.borrow_mut().picking = false;
            self.backdrop_failed(Trouble::Dialog(error));
        }
    }

    /// #524 509w: the dialog's answer, on this window's thread.
    fn picked_backdrop(&self, picked: Result<Option<std::path::PathBuf>, String>) {
        self.backdrop.borrow_mut().picking = false;
        match picked {
            Ok(None) => {}
            Ok(Some(path)) => {
                let saved = self.settings.save_backdrop_image(Some(&path));
                self.backdrop.borrow_mut().path = Some(path);
                self.settings_saved(saved);
                self.load_backdrop();
            }
            Err(error) => self.backdrop_failed(Trouble::Dialog(error)),
        }
    }

    /// #524 509s: "use the default gradient" on the choice card: the setting emptied, and the
    /// gradient back in every window.
    pub fn clear_backdrop(&self) {
        let saved = self.settings.save_backdrop_image(None);
        self.backdrop.borrow_mut().path = None;
        self.settings_saved(saved);
        self.load_backdrop();
    }

    /// Whether a picture is set, loaded or not: the card offers the gradient back only then.
    pub fn backdrop_set(&self) -> bool {
        self.backdrop.borrow().path.is_some()
    }

    /// #524 509l, 509o: every window's look as it shows now: the one picked, the system's read
    /// now from Windows (as the workbench reads the Runtime's status, too), which the choice
    /// card marks and the background is dimmed by.
    pub fn refresh_shown(&self) {
        let shown = self.color_scheme.get().shown(system_dark());
        self.device_windows.refresh(self);
        if let Some(window) = self.workbench() {
            window.global::<Look>().set_shown(shown.index());
        }
        for handle in self.ledgers() {
            handle.window.global::<Look>().set_shown(shown.index());
        }
        // #524 509p: the system's title bar of each window too, in the look showing.
        let look = caption_of(shown, self.theme.get() == Theme::Aero);
        if let Some(window) = self.workbench() {
            self.set_caption(WindowKey::Workbench, window.window(), look);
        }
        for handle in self.ledgers() {
            self.set_caption(WindowKey::Ledger(handle.id), handle.window.window(), look);
        }
    }

    /// #524 509p: asks the system to draw `window`'s title bar as `look` says, when it was last
    /// asked for another. A window with no native handle yet is asked again at the next status
    /// read, and the log hears of it once; an attribute the system refuses is said in the log, by
    /// its name and what the system returned, with what the bar shows instead.
    fn set_caption(&self, key: WindowKey, window: &slint::Window, look: CaptionLook) {
        if self.captions.borrow().get(&key) == Some(&look) {
            return;
        }
        let handle = window.window_handle();
        let set = match acui_glass::set_caption(&handle, look.dark, look.black) {
            Ok(set) => set,
            Err(error) => {
                let line = format!("{key:?}: the title bar was not asked for yet: {error}");
                if self.model.borrow_mut().first_told(&line) {
                    report::log_quiet("acui-window", &line);
                }
                return;
            }
        };
        self.captions.borrow_mut().insert(key, look);
        let refused: Vec<&str> = [&set.dark_mode, &set.color]
            .into_iter()
            .filter_map(|answer| answer.as_ref().err())
            .map(String::as_str)
            .collect();
        if !refused.is_empty() {
            let shows = caption_shown(look, set.color.is_ok());
            let line = format!(
                "{key:?}: the title bar asked {look:?} shows {shows:?}; {}",
                refused.join("; ")
            );
            report::log("acui-window", &line);
        }
    }

    /// A box's save: its failure goes to the log and stays on screen; a save
    /// that worked clears the last failure.
    fn settings_saved(&self, saved: Result<(), SettingsIssue>) {
        let failure = saved.err();
        if let Some(issue) = &failure {
            report::log("settings", &issue.text(self.labels()));
        }
        self.notices.borrow_mut().save = failure;
        self.paint_notices();
    }

    /// The top of every window: the settings file's problems, errors first; on
    /// the workbench, what it could not do itself or read, and in root mode a Runtime up
    /// that it asks nothing, not being the installation folder's; and where the technical
    /// log is. A save's failure stays until a save succeeds; one that only repeats
    /// a problem found at the start is not said twice.
    pub fn paint_notices(&self) {
        let labels = self.labels();
        let (errors, warnings, own) = {
            let notices = self.notices.borrow();
            let fresh = notices.save.as_ref().filter(|issue| !notices.settings.contains(*issue));
            let (mut errors, mut warnings) = (Vec::new(), Vec::new());
            for issue in notices.settings.iter().chain(fresh) {
                let text = issue.text(labels);
                if issue.is_error() {
                    errors.push(text);
                } else {
                    warnings.push(text);
                }
            }
            // #524 509s: why the background picture does not show, while it does not.
            if let Some(trouble) = &self.backdrop.borrow().trouble {
                warnings.push(trouble.text(labels));
            }
            let mut own = Vec::new();
            if let Some(why) = self.launcher_view.borrow().not_this_root_text(labels) {
                own.push(why);
            }
            if let Some(error) = &notices.window {
                own.push(fill(labels.window_failed, &[error]));
            }
            if let Some(warning) = self.device_windows.open_warning(labels) {
                own.push(warning);
            }
            if self.device_windows.close_unconfirmed.get() {
                own.push(labels.device_close_unknown.to_owned());
            }
            if self.device_windows.control_unconfirmed.get() {
                own.push(labels.device_control_unknown.to_owned());
            }
            if self.close_refused.get() {
                own.push(labels.close_unlock_busy.to_owned());
            }
            own.extend(self.model.borrow().faults().map(|fault| fault.text(labels)));
            // Both reading threads failing alike is said once.
            own.dedup();
            (errors.join("\n"), warnings.join("\n"), own.join("\n"))
        };
        if let Some(window) = self.workbench() {
            window.set_settings_errors(errors.as_str().into());
            window.set_settings_warnings(warnings.as_str().into());
            window.set_errors(own.into());
        }
        for handle in self.ledgers() {
            handle.window.set_settings_errors(errors.as_str().into());
            handle.window.set_settings_warnings(warnings.as_str().into());
        }
        self.paint_log_notes();
    }

    /// Where the technical log is, or why it cannot be written, on every
    /// window: by the notices, and by every ledger repaint.
    pub fn paint_log_notes(&self) {
        let (note, failed) = report::log_note(self.labels());
        if let Some(window) = self.workbench() {
            window.set_log_note(note.as_str().into());
            window.set_log_failed(failed);
        }
        for handle in self.ledgers() {
            handle.window.set_log_note(note.as_str().into());
            handle.window.set_log_failed(failed);
        }
    }

    /// The workbench's lines that only the language changes: why this run has
    /// no state root, and the Runtime's configuration file, where an instance
    /// is added by hand for now; on the settings page, the installation folder this
    /// run's paths come from, if any, and the settings file the boxes save to. And
    /// the accounts note, the cards, the live view, the Runtime's
    /// settings and what its start report says of them, which reads change too, and whether
    /// the Runtime is started again when it is gone; and which page shows, which only a press
    /// changes.
    pub fn paint_workbench(&self) {
        let Some(window) = self.workbench() else {
            return;
        };
        let labels = self.labels();
        window.set_open_device_label(labels.device_open.into());
        window.set_open_empty_label(labels.device_open_empty.into());
        let issue = match &self.launcher {
            Ok(_) => String::new(),
            Err(issue) => fill(labels.install_issue, &[&issue.text(labels)]),
        };
        window.set_install_issue(issue.into());
        let config = self.launcher.as_ref().ok().and_then(|launcher| {
            launcher.actingd_config.as_ref()
        });
        // With no paths at all the red bar above says why; only a run that has them but
        // no configuration among them is told to set one up.
        let (path, note) = match (config, self.launcher.is_err()) {
            (Some(path), _) => (path.display().to_string(), ""),
            (None, true) => (String::new(), labels.config_see_issue),
            (None, false) => (String::new(), labels.config_path_missing),
        };
        window.set_config_path(path.into());
        window.set_config_note(note.into());
        let root = self.launcher.as_ref().ok().and_then(|launcher| launcher.root.as_ref());
        let place = match (root, self.settings.path()) {
            (Some(root), Some(file)) => fill(
                labels.place_root_settings,
                &[&root.display().to_string(), &file.display().to_string()],
            ),
            (Some(root), None) => fill(labels.place_root, &[&root.display().to_string()]),
            (None, Some(file)) => fill(labels.place_settings, &[&file.display().to_string()]),
            (None, None) => String::new(),
        };
        window.set_place_note(place.into());
        self.paint_accounts_note();
        self.paint_names_note();
        workbench::paint::page(self);
        workbench::paint::cards(self);
        workbench::paint::picture(self);
        workbench::paint::tasks(self);
        workbench::paint::actions(self);
        workbench::paint::preset(self);
        workbench::paint::settings(self);
        workbench::paint::start(self);
        workbench::paint::autostart(self);
        workbench::paint::lab_entries(self);
        self.paint_add_instance_note();
        workbench::add::paint(self);
        workbench::runners::paint(self);
    }

    /// Why the workbench's left column has no account to show, if it has none.
    pub fn paint_accounts_note(&self) {
        let Some(window) = self.workbench() else {
            return;
        };
        let labels = self.labels();
        let note = match self.model.borrow().accounts_note() {
            AccountsNote::Nothing => "",
            AccountsNote::NoneConfigured => labels.accounts_none,
            AccountsNote::NotRunning => labels.accounts_not_running,
            AccountsNote::Unreachable => labels.accounts_unreachable,
        };
        window.set_accounts_note(note.into());
    }

    /// Under the accounts: the tasks' names could not be read.
    pub fn paint_names_note(&self) {
        let Some(window) = self.workbench() else {
            return;
        };
        let unreadable = self.model.borrow().names_unreadable();
        let note = if unreadable { self.labels().names_unreadable } else { "" };
        window.set_names_note(note.into());
    }
}

/// The shared state, from a job a worker handed to the event loop or from a
/// window's callback; `None` once the process has let it go.
/// #524 509s: one window's background picture, or none.
fn paint_picture(look: &Look<'_>, picture: Option<&Image>) {
    look.set_has_picture(picture.is_some());
    look.set_picture(picture.cloned().unwrap_or_default());
}

pub fn current() -> Option<Rc<Ui>> {
    CURRENT.with(|current| current.borrow().upgrade())
}

/// The language a box's index means.
pub fn language_from_index(index: i32) -> Language {
    if index == 1 {
        Language::En
    } else {
        Language::Zh
    }
}

fn language_index(language: Language) -> i32 {
    match language {
        Language::Zh => 0,
        Language::En => 1,
    }
}

/// The workbench's controls. The top bar's page button switches between the
/// accounts and the settings; a card picked is the account whose picture shows (`workbench`),
/// the right column's three tabs switch between its live view, its daily task list and its goals
/// (Workflow #455), the list being the one whose
/// line of tasks without a package opens and closes (`workbench`, UI-3f1) and whose packages'
/// switches turn them on or off for the account (`workbench::switch`, UI-3f2), the goals' lines
/// being the ones whose controls set or clear one value each, a question's two buttons included
/// (`workbench::goals`, G2),
/// the box beside the picture's title draws on it or not (`workbench::preview`), the
/// button under it refreshes it (`workbench::refresh`), and the rescue bar over it operates
/// that account's device, its confirmation's two buttons included (`workbench::rescue`), and
/// stops its run (`workbench::stop`);
/// Start and Request Shutdown are the launcher's;
/// "troubleshooting and ledger" opens the window of the default source; the
/// write buttons, the evidence days' field, each device's backends' boxes and buttons, the
/// rescue bar's "auto rules" with every control of the rules panel it opens, and the settings
/// page's quiet times of every account, are `workbench::actions`'; "got it"
/// on the start report's notice is `workbench`'s; the three boxes apply to every
/// window. Closing it ends the program, after its fade if it has a frame of its
/// own, unless an unlock runs: then it stays and says why, without fading.
fn install_workbench(window: &WorkbenchWindow) {
    workbench::phones::install(window);
    window.on_page_picked(|page| {
        if let Some(ui) = current() {
            workbench::show_page(&ui, workbench::paint::page_picked(page));
        }
    });
    window.on_account_picked(|alias| {
        if let Some(ui) = current() {
            workbench::account_picked(&ui, &alias);
        }
    });
    window.on_device_picked(|name| {
        if let Some(ui) = current() {
            workbench::device_picked(&ui, &name);
        }
    });
    window.on_account_pause(|alias| {
        if let Some(ui) = current() {
            workbench::actions::account_pause_pressed(&ui, &alias);
        }
    });
    window.on_account_resume(|alias| {
        if let Some(ui) = current() {
            workbench::actions::account_resume_pressed(&ui, &alias);
        }
    });
    // #524 509d: a device row's own button, by the device group's name.
    window.on_device_pause(|name| {
        if let Some(ui) = current() {
            workbench::actions::device_pause_pressed(&ui, &name);
        }
    });
    window.on_device_resume(|name| {
        if let Some(ui) = current() {
            workbench::actions::device_resume_pressed(&ui, &name);
        }
    });
    window.on_open_device(|event, from_empty| {
        if let Some(ui) = current() {
            ui.device_windows.open(&ui, event, from_empty);
        }
    });
    window.on_open_cancelled(|| {
        if let Some(ui) = current() {
            ui.device_windows.cancel_open();
        }
    });
    window.on_picture_overlays_toggled(|on| {
        if let Some(ui) = current() {
            workbench::preview::overlays_toggled(&ui, on);
        }
    });
    window.on_refresh_frame(|| {
        if let Some(ui) = current() {
            workbench::refresh::pressed(&ui);
        }
    });
    window.on_rescue_pressed(|op| {
        if let Some(ui) = current() {
            workbench::rescue::pressed(&ui, workbench::paint::rescue_picked(op));
        }
    });
    window.on_rescue_confirmed(|| {
        if let Some(ui) = current() {
            workbench::rescue::confirmed(&ui);
        }
    });
    window.on_rescue_cancelled(|| {
        if let Some(ui) = current() {
            workbench::rescue::cancelled(&ui);
        }
    });
    window.on_rescue_close_pressed(|| {
        if let Some(ui) = current() {
            workbench::stop::pressed(&ui);
        }
    });
    window.on_right_tab_picked(|tab| {
        if let Some(ui) = current() {
            workbench::tab_picked(&ui, workbench::paint::tab_picked(tab));
        }
    });
    window.on_tasks_fold_toggled(|| {
        if let Some(ui) = current() {
            workbench::tasks_fold_toggled(&ui);
        }
    });
    window.on_task_switch_toggled(|package, on| {
        if let Some(ui) = current() {
            workbench::switch::toggled(&ui, &package, on);
        }
    });
    window.on_task_lift_held(|package| {
        if let Some(ui) = current() {
            workbench::lift::pressed(&ui, &package);
        }
    });
    window.on_goal_amount_edited(|key, text| {
        if let Some(ui) = current() {
            workbench::goals::amount_edited(&ui, &key, &text);
        }
    });
    window.on_goal_set(|key| {
        if let Some(ui) = current() {
            workbench::goals::set_pressed(&ui, &key);
        }
    });
    window.on_goal_picked(|key, index| {
        if let Some(ui) = current() {
            workbench::goals::picked(&ui, &key, index);
        }
    });
    window.on_goal_toggled(|key, on| {
        if let Some(ui) = current() {
            workbench::goals::toggled(&ui, &key, on);
        }
    });
    window.on_goal_clear(|key| {
        if let Some(ui) = current() {
            workbench::goals::clear_pressed(&ui, &key);
        }
    });
    window.on_goal_confirmed(|| {
        if let Some(ui) = current() {
            workbench::goals::confirmed(&ui);
        }
    });
    window.on_goal_cancelled(|| {
        if let Some(ui) = current() {
            workbench::goals::cancelled(&ui);
        }
    });
    // An `ordered` variable's editor on the Goals tab (Workflow #455 G3), each by its line's key:
    // an option added, an item moved (whether it moved, which the list's mark follows), an item
    // removed, "save order", "discard changes", the search field typed in.
    window.on_goal_order_added(|key, value| {
        if let Some(ui) = current() {
            workbench::goals::order_added(&ui, &key, &value);
        }
    });
    window.on_goal_order_moved(|key, from, to| match current() {
        Some(ui) => workbench::goals::order_moved(&ui, &key, from, to),
        None => false,
    });
    window.on_goal_order_removed(|key, place| {
        if let Some(ui) = current() {
            workbench::goals::order_removed(&ui, &key, place);
        }
    });
    window.on_goal_order_saved(|key| {
        if let Some(ui) = current() {
            workbench::goals::order_saved(&ui, &key);
        }
    });
    window.on_goal_order_discarded(|key| {
        if let Some(ui) = current() {
            workbench::goals::order_discarded(&ui, &key);
        }
    });
    window.on_goal_order_searched(|key, text| {
        if let Some(ui) = current() {
            workbench::goals::order_searched(&ui, &key, &text);
        }
    });
    // The records entries (Workflow #455 RR4b), by the line's key: "add a character" and "change"
    // open the picker under their line, "remove" writes at once; then the picker open: its search
    // field, its switch of every character, a character picked, a lane's row picked, "another
    // character", "save", "cancel".
    window.on_goal_records_add(|key| {
        if let Some(ui) = current() {
            workbench::goals::picker_opened(&ui, &key);
        }
    });
    window.on_goal_record_change(|key| {
        if let Some(ui) = current() {
            workbench::goals::picker_opened(&ui, &key);
        }
    });
    window.on_goal_record_remove(|key| {
        if let Some(ui) = current() {
            workbench::goals::record_removed(&ui, &key);
        }
    });
    window.on_goal_picker_searched(|text| {
        if let Some(ui) = current() {
            workbench::goals::picker_searched(&ui, &text);
        }
    });
    window.on_goal_picker_all(|all| {
        if let Some(ui) = current() {
            workbench::goals::picker_all(&ui, all);
        }
    });
    window.on_goal_picker_key(|index| {
        if let Some(ui) = current() {
            workbench::goals::picker_key(&ui, index);
        }
    });
    window.on_goal_picker_lane(|lane, row| {
        if let Some(ui) = current() {
            workbench::goals::picker_lane(&ui, lane, row);
        }
    });
    window.on_goal_picker_back(|| {
        if let Some(ui) = current() {
            workbench::goals::picker_back(&ui);
        }
    });
    window.on_goal_picker_saved(|| {
        if let Some(ui) = current() {
            workbench::goals::picker_saved(&ui);
        }
    });
    window.on_goal_picker_cancelled(|| {
        if let Some(ui) = current() {
            workbench::goals::picker_cancelled(&ui);
        }
    });
    window.on_rules_toggled(|| {
        if let Some(ui) = current() {
            workbench::actions::rules_toggled(&ui);
        }
    });
    // Each control of the quiet times names its editor (UI-3e1-c): an account's own on the rules
    // panel, or every account's on the settings page.
    window.on_quiet_form_opened(|editor| {
        if let Some(ui) = current() {
            workbench::actions::quiet_form_opened(&ui, workbench::paint::quiet_editor(editor));
        }
    });
    window.on_quiet_day_toggled(|editor, day, on| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_day_toggled(&ui, target, day, on);
        }
    });
    window.on_quiet_start_edited(|editor, text| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_start_edited(&ui, target, &text);
        }
    });
    window.on_quiet_end_edited(|editor, text| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_end_edited(&ui, target, &text);
        }
    });
    window.on_quiet_whole_day_toggled(|editor, on| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_whole_day_toggled(&ui, target, on);
        }
    });
    window.on_quiet_add(|editor| {
        if let Some(ui) = current() {
            workbench::actions::quiet_add(&ui, workbench::paint::quiet_editor(editor));
        }
    });
    window.on_quiet_delete(|editor, index| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_delete(&ui, target, index);
        }
    });
    window.on_quiet_clear(|editor| {
        if let Some(ui) = current() {
            workbench::actions::quiet_clear(&ui, workbench::paint::quiet_editor(editor));
        }
    });
    window.on_quiet_clear_confirmed(|editor| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_clear_confirmed(&ui, target);
        }
    });
    window.on_quiet_clear_cancelled(|editor| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_clear_cancelled(&ui, target);
        }
    });
    window.on_quiet_back_to_file(|editor| {
        if let Some(ui) = current() {
            let target = workbench::paint::quiet_editor(editor);
            workbench::actions::quiet_back_to_file(&ui, target);
        }
    });
    window.on_idle_picked(|pick| {
        if let Some(ui) = current() {
            workbench::actions::idle_picked(&ui, workbench::paint::idle_picked(pick));
        }
    });
    window.on_idle_back_to_file(|| {
        if let Some(ui) = current() {
            workbench::actions::idle_back_to_file(&ui);
        }
    });
    window.on_rest_gap_edited(|text| {
        if let Some(ui) = current() {
            workbench::actions::gap_edited(&ui, &text);
        }
    });
    window.on_rest_gap_save(|| {
        if let Some(ui) = current() {
            workbench::actions::gap_save(&ui);
        }
    });
    window.on_rest_gap_back_to_file(|| {
        if let Some(ui) = current() {
            workbench::actions::gap_back_to_file(&ui);
        }
    });
    window.on_start_picked(|on| {
        if let Some(ui) = current() {
            workbench::actions::start_picked(&ui, on);
        }
    });
    window.on_start_back_to_file(|| {
        if let Some(ui) = current() {
            workbench::actions::start_back_to_file(&ui);
        }
    });
    window.on_rest_member_picked(|key| {
        if let Some(ui) = current() {
            workbench::actions::rest_member::picked(&ui, &key);
        }
    });
    window.on_rest_member_confirmed(|| {
        if let Some(ui) = current() {
            workbench::actions::rest_member::confirmed(&ui);
        }
    });
    window.on_rest_member_cancelled(|| {
        if let Some(ui) = current() {
            workbench::actions::rest_member::cancelled(&ui);
        }
    });
    // Workflow #526 standby: the rules panel's section of the package its application rests by:
    // "read again", a package picked (its id), the switch that lists those it may not name too,
    // "use this standby package" and "rest at home".
    window.on_standby_reread(|| {
        if let Some(ui) = current() {
            workbench::standby::ask(&ui);
        }
    });
    window.on_standby_picked(|package| {
        if let Some(ui) = current() {
            workbench::standby::picked(&ui, &package);
        }
    });
    window.on_standby_all_toggled(|on| {
        if let Some(ui) = current() {
            workbench::standby::all_toggled(&ui, on);
        }
    });
    window.on_standby_set_pressed(|| {
        if let Some(ui) = current() {
            workbench::standby::set_pressed(&ui);
        }
    });
    window.on_standby_clear_pressed(|| {
        if let Some(ui) = current() {
            workbench::standby::clear_pressed(&ui);
        }
    });
    window.on_start_runtime(|| {
        if let Some(ui) = current() {
            launcher::start(&ui);
        }
    });
    window.on_pause_all(|| {
        if let Some(ui) = current() {
            workbench::actions::pause_pressed(&ui);
        }
    });
    window.on_resume_all(|| {
        if let Some(ui) = current() {
            workbench::actions::resume_pressed(&ui);
        }
    });
    window.on_resume_all_confirmed(|| {
        if let Some(ui) = current() {
            workbench::actions::resume_confirmed(&ui);
        }
    });
    window.on_preset_picked(|name| {
        if let Some(ui) = current() {
            workbench::actions::preset_pressed(&ui, &name);
        }
    });
    window.on_preset_confirmed(|| {
        if let Some(ui) = current() {
            workbench::actions::preset_confirmed(&ui);
        }
    });
    window.on_preset_back_to_file(|| {
        if let Some(ui) = current() {
            workbench::actions::back_to_file_pressed(&ui);
        }
    });
    // #524 509z: where the emulators run.
    window.on_host_picked(|background| {
        if let Some(ui) = current() {
            workbench::actions::host_picked(&ui, background);
        }
    });
    window.on_concurrency_edited(|text| {
        if let Some(ui) = current() {
            workbench::actions::concurrency_edited(&ui, &text);
        }
    });
    window.on_concurrency_stepped(|step| {
        if let Some(ui) = current() {
            workbench::actions::concurrency_stepped(&ui, step);
        }
    });
    window.on_concurrency_apply(|| {
        if let Some(ui) = current() {
            workbench::actions::concurrency_apply(&ui);
        }
    });
    window.on_concurrency_back_to_file(|| {
        if let Some(ui) = current() {
            workbench::actions::concurrency_back_to_file(&ui);
        }
    });
    window.on_evidence_edited(|text| {
        if let Some(ui) = current() {
            workbench::actions::evidence_edited(&ui, &text);
        }
    });
    window.on_evidence_save(|| {
        if let Some(ui) = current() {
            workbench::actions::evidence_save(&ui);
        }
    });
    // Runtime 0.12.197: the adb gate among the developer settings. A mode by its place among the
    // three; an entry of the list, or a refused program's row, by its index. A mode that loosens
    // the gate goes only by a long press (`GateMode::loosens`): a click names "turn away" alone.
    window.on_gate_mode_picked(|index| {
        let mode = usize::try_from(index).ok().and_then(|at| GateMode::ALL.get(at).copied());
        let mode = mode.filter(|mode| !mode.loosens());
        if let (Some(ui), Some(mode)) = (current(), mode) {
            workbench::actions::gate_mode_picked(&ui, mode);
        }
    });
    window.on_gate_mode_held(|index| {
        let mode = usize::try_from(index).ok().and_then(|at| GateMode::ALL.get(at).copied());
        let mode = mode.filter(|mode| mode.loosens());
        if let (Some(ui), Some(mode)) = (current(), mode) {
            workbench::actions::gate_mode_picked(&ui, mode);
        }
    });
    window.on_gate_mode_back(|| {
        if let Some(ui) = current() {
            workbench::actions::gate_mode_back_to_file(&ui);
        }
    });
    window.on_gate_allow_remove(|index| {
        if let Some(ui) = current() {
            workbench::actions::gate_allow_remove(&ui, index);
        }
    });
    window.on_gate_allow_back(|| {
        if let Some(ui) = current() {
            workbench::actions::gate_allow_back_to_file(&ui);
        }
    });
    window.on_gate_allow_add(|index| {
        if let Some(ui) = current() {
            workbench::actions::gate_allow_add(&ui, index);
        }
    });
    window.on_backend_touch_picked(|instance, index| {
        if let Some(ui) = current() {
            workbench::actions::backend_touch_picked(&ui, &instance, index);
        }
    });
    window.on_backend_capture_picked(|instance, index| {
        if let Some(ui) = current() {
            workbench::actions::backend_capture_picked(&ui, &instance, index);
        }
    });
    window.on_backend_apply(|instance| {
        if let Some(ui) = current() {
            workbench::actions::backend_apply(&ui, &instance);
        }
    });
    window.on_backend_asked(|instance, index| {
        if let Some(ui) = current() {
            workbench::actions::backend_asked(&ui, &instance, index);
        }
    });
    window.on_backend_apply_both(|instance| {
        if let Some(ui) = current() {
            workbench::actions::backend_apply_both(&ui, &instance);
        }
    });
    window.on_backend_cancel(|instance| {
        if let Some(ui) = current() {
            workbench::actions::backend_cancel(&ui, &instance);
        }
    });
    window.on_backend_file_value(|instance, touch_row| {
        if let Some(ui) = current() {
            workbench::actions::backend_file_value(&ui, &instance, touch_row);
        }
    });
    window.on_start_acknowledged(|| {
        if let Some(ui) = current() {
            workbench::start_acknowledged(&ui);
        }
    });
    window.on_request_shutdown(|| {
        if let Some(ui) = current() {
            launcher::shutdown(&ui);
        }
    });
    window.on_open_ledger(|| {
        if let Some(ui) = current() {
            ui.open_ledger(SourceMode::Auto, None);
        }
    });
    // The panel "add an instance" (Workflow #492 C2): "+ Add Instance" opens it; on it "read
    // again" and "close", an emulator, a game or a server picked (by its key), the name as typed,
    // "advanced" opened or closed, and a backend picked (its index).
    window.on_add_opened(|| {
        if let Some(ui) = current() {
            workbench::add::opened(&ui);
        }
    });
    window.on_add_reread(|| {
        if let Some(ui) = current() {
            workbench::add::reread(&ui);
        }
    });
    window.on_add_closed(|| {
        if let Some(ui) = current() {
            workbench::add::closed(&ui);
        }
    });
    window.on_add_emulator_picked(|key| {
        if let Some(ui) = current() {
            workbench::add::emulator_picked(&ui, &key);
        }
    });
    window.on_add_game_picked(|key| {
        if let Some(ui) = current() {
            workbench::add::game_picked(&ui, &key);
        }
    });
    window.on_add_server_picked(|key| {
        if let Some(ui) = current() {
            workbench::add::server_picked(&ui, &key);
        }
    });
    window.on_add_alias_edited(|text| {
        if let Some(ui) = current() {
            workbench::add::alias_edited(&ui, &text);
        }
    });
    window.on_add_advanced_toggled(|| {
        if let Some(ui) = current() {
            workbench::add::advanced_toggled(&ui);
        }
    });
    window.on_add_touch_picked(|index| {
        if let Some(ui) = current() {
            workbench::add::touch_picked(&ui, index);
        }
    });
    window.on_add_capture_picked(|index| {
        if let Some(ui) = current() {
            workbench::add::capture_picked(&ui, index);
        }
    });
    // Slice D2: "add", sent at one press.
    window.on_add_pressed(|| {
        if let Some(ui) = current() {
            workbench::add::add_pressed(&ui);
        }
    });
    // Slice E2: what the panel offers after an add, sent at one press.
    window.on_add_recover_pressed(|| {
        if let Some(ui) = current() {
            workbench::add::recover_pressed(&ui);
        }
    });
    // Slice E4: "Hold to Undo This Add", sent once held.
    window.on_add_undo_held(|| {
        if let Some(ui) = current() {
            workbench::add::undo_held(&ui);
        }
    });
    // External runners L2: the panel's optional step, one external runner attached to the
    // application just added: its first button (the folder dialog), "another folder", "look again",
    // "skip it", "see what it would write", the box that says the amber lines were read, the confirm.
    window.on_add_runner_offered(|| {
        if let Some(ui) = current() {
            workbench::add::runner_offered(&ui);
        }
    });
    window.on_add_runner_pick(|| {
        if let Some(ui) = current() {
            workbench::add::runner_pick(&ui);
        }
    });
    window.on_add_runner_reinspect(|| {
        if let Some(ui) = current() {
            workbench::add::runner_reinspect(&ui);
        }
    });
    window.on_add_runner_skip(|| {
        if let Some(ui) = current() {
            workbench::add::runner_skip(&ui);
        }
    });
    window.on_add_runner_plan(|| {
        if let Some(ui) = current() {
            workbench::add::runner_plan(&ui);
        }
    });
    window.on_add_runner_ack_toggled(|read| {
        if let Some(ui) = current() {
            workbench::add::runner_ack_toggled(&ui, read);
        }
    });
    window.on_add_runner_confirm_held(|| {
        if let Some(ui) = current() {
            workbench::add::runner_confirm_held(&ui);
        }
    });
    // External runners E2: the Settings page's section of the external runners, "read again", and
    // a runner's every file shown or hidden (by its identifier).
    window.on_runners_reread(|| {
        if let Some(ui) = current() {
            workbench::runners::ask(&ui);
        }
    });
    window.on_runners_files_toggled(|runner| {
        if let Some(ui) = current() {
            workbench::runners::files_toggled(&ui, &runner);
        }
    });
    // External runners E3: a change of one runner: "add", a row's "update" and "remove", the
    // panel's "close", the declaration's and a folder's dialogs, a folder's path typed, an update's
    // "new folders", "see what it would write", the box that says the amber lines were read, and the
    // confirm, held.
    window.on_runners_add_pressed(|| {
        if let Some(ui) = current() {
            workbench::runners::add_pressed(&ui);
        }
    });
    window.on_runners_update_pressed(|runner| {
        if let Some(ui) = current() {
            workbench::runners::update_pressed(&ui, &runner);
        }
    });
    window.on_runners_remove_pressed(|runner| {
        if let Some(ui) = current() {
            workbench::runners::remove_pressed(&ui, &runner);
        }
    });
    window.on_runners_edit_closed(|| {
        if let Some(ui) = current() {
            workbench::runners::edit_closed(&ui);
        }
    });
    window.on_runners_declaration_pick(|| {
        if let Some(ui) = current() {
            workbench::runners::declaration_pick(&ui);
        }
    });
    window.on_runners_redeclare(|| {
        if let Some(ui) = current() {
            workbench::runners::redeclare(&ui);
        }
    });
    window.on_runners_folder_pick(|name| {
        if let Some(ui) = current() {
            workbench::runners::folder_pick(&ui, &name);
        }
    });
    window.on_runners_folder_edited(|name, text| {
        if let Some(ui) = current() {
            workbench::runners::folder_edited(&ui, &name, &text);
        }
    });
    window.on_runners_id_edited(|text| {
        if let Some(ui) = current() {
            workbench::runners::id_edited(&ui, &text);
        }
    });
    window.on_runners_plan_pressed(|| {
        if let Some(ui) = current() {
            workbench::runners::plan_pressed(&ui);
        }
    });
    window.on_runners_ack_toggled(|read| {
        if let Some(ui) = current() {
            workbench::runners::ack_toggled(&ui, read);
        }
    });
    window.on_runners_confirm_held(|| {
        if let Some(ui) = current() {
            workbench::runners::confirm_held(&ui);
        }
    });
    // External runners L1: the section of an application's Auto Rules: "attach a registered one",
    // a row's "another folder" and "take off" (its identifier); the panel's choice picked (its key),
    // the program's folder's dialog and its text as typed; a paused task's hold (its application's
    // alias, its task).
    window.on_runners_attach_pressed(|| {
        if let Some(ui) = current() {
            workbench::runners::attach_pressed(&ui);
        }
    });
    window.on_runners_home_pressed(|runner| {
        if let Some(ui) = current() {
            workbench::runners::home_pressed(&ui, &runner);
        }
    });
    window.on_runners_detach_pressed(|runner| {
        if let Some(ui) = current() {
            workbench::runners::detach_pressed(&ui, &runner);
        }
    });
    window.on_runners_choice_picked(|key| {
        if let Some(ui) = current() {
            workbench::runners::choice_picked(&ui, &key);
        }
    });
    window.on_runners_home_pick(|| {
        if let Some(ui) = current() {
            workbench::runners::home_pick(&ui);
        }
    });
    window.on_runners_home_edited(|text| {
        if let Some(ui) = current() {
            workbench::runners::home_edited(&ui, &text);
        }
    });
    window.on_runners_paused_lift(|alias, task| {
        if let Some(ui) = current() {
            workbench::lift::runner_task_pressed(&ui, &alias, &task);
        }
    });
    window.on_text_size_changed(|index| {
        if let Some(ui) = current() {
            ui.set_text_size(TextSize::from_index(index));
        }
    });
    window.on_language_changed(|index| {
        if let Some(ui) = current() {
            ui.set_language(language_from_index(index));
        }
    });
    window.on_theme_changed(|index| {
        if let Some(ui) = current() {
            ui.set_theme(Theme::from_index(index));
        }
    });
    window.on_color_scheme_changed(|index| {
        if let Some(ui) = current() {
            ui.set_color_scheme(ColorScheme::from_index(index));
        }
    });
    window.on_developer_toggled(|declared| {
        if let Some(ui) = current() {
            ui.set_developer(declared);
        }
    });
    window.on_agent_harness_toggled(|installed| {
        if let Some(ui) = current() {
            ui.set_agent_harness(installed);
        }
    });
    window.on_color_scheme_picked(|index| {
        if let Some(ui) = current() {
            ui.pick_color_scheme(index);
        }
    });
    // #524 509s: the choice card's background picture.
    window.on_backdrop_picture_pick(|| {
        if let Some(ui) = current() {
            ui.pick_backdrop();
        }
    });
    window.on_backdrop_picture_clear(|| {
        if let Some(ui) = current() {
            ui.clear_backdrop();
        }
    });
    window.window().on_close_requested(|| {
        let Some(ui) = current() else {
            return CloseRequestResponse::HideWindow;
        };
        if ui.unlocking() {
            ui.close_refused.set(true);
            ui.paint_notices();
            return CloseRequestResponse::KeepWindowShown;
        }
        workbench::standby::closing(&ui, true);
        match ui.skins.begin_close(&ui, WindowKey::Workbench) {
            Closing::AtOnce => {
                // Its native frame comes off before it hides.
                ui.skins.window_closing(WindowKey::Workbench);
                quit_event_loop();
                CloseRequestResponse::HideWindow
            }
            Closing::FadingFor(fade) => {
                Timer::single_shot(fade, || {
                    if let Some(ui) = current() {
                        finish_workbench_close(&ui);
                    }
                });
                CloseRequestResponse::KeepWindowShown
            }
            Closing::Underway => CloseRequestResponse::KeepWindowShown,
        }
    });
}

/// The workbench's fade has run out: the program ends, and `Ui::close_all` takes
/// the windows down, the ledger windows with it. The controls stayed live while
/// it faded, so an unlock may have begun: then it stays, as if asked during the
/// unlock.
fn finish_workbench_close(ui: &Ui) {
    if ui.unlocking() {
        ui.skins.close_called_off(ui, WindowKey::Workbench);
        workbench::standby::closing(ui, false);
        ui.close_refused.set(true);
        ui.paint_notices();
        return;
    }
    quit_event_loop();
}

fn quit_event_loop() {
    if let Err(error) = slint::quit_event_loop() {
        report::log("acui-window", &format!("quit_event_loop: {error}"));
    }
}

/// Fills one window's `Strings` global from one language's table: before the
/// window shows, and again at every language switch, in every window. A box
/// keeps its picked index when its option list is replaced. The ledger
/// window's data source line follows its read face, so its paint sets it.
fn fill_strings(global: Strings<'_>, labels: &Labels) {
    global.set_window_title(labels.window_title.into());
    global.set_ledger_window_title(labels.ledger_window_title.into());
    global.set_ledger_dir(labels.ledger_dir.into());
    global.set_storage_format(labels.storage_format.into());
    global.set_show_up_to(labels.show_up_to.into());
    global.set_text_size(labels.text_size.into());
    global.set_language(labels.language.into());
    global.set_theme(labels.theme.into());
    global.set_text_size_options(shared(&labels.text_sizes));
    global.set_language_options(shared(&labels.languages));
    global.set_theme_options(shared(&labels.theme_options));
    global.set_scheme(labels.scheme.into());
    global.set_scheme_options(shared(&labels.scheme_options));
    global.set_backdrop(labels.backdrop.into());
    global.set_backdrop_options(shared(&labels.backdrop_options));
    global.set_backdrop_pick(labels.backdrop_pick.into());
    global.set_backdrop_default(labels.backdrop_default.into());
    global.set_backdrop_black_none(labels.backdrop_black_none.into());
    global.set_scheme_aero_fixed(labels.scheme_aero_fixed.into());
    global.set_severity_min_options(shared(&labels.severity_min));
    global.set_severity_max_options(shared(&labels.severity_max));
    global.set_id_placeholder(labels.id_placeholder.into());
    global.set_filter_level(labels.filter_level.into());
    global.set_filter_module(labels.filter_module.into());
    global.set_filter_instance(labels.filter_instance.into());
    global.set_filter_task(labels.filter_task.into());
    global.set_filter_id(labels.filter_id.into());
    global.set_export_report(labels.export_report.into());
    global.set_export_frames(labels.export_frames.into());
    global.set_export_window_hour(labels.export_window_hour.into());
    global.set_export_window_day(labels.export_window_day.into());
    global.set_export_window_week(labels.export_window_week.into());
    global.set_export_open_folder(labels.export_open_folder.into());
    global.set_export_run(labels.export_run.into());
    global.set_card_show(labels.card_show.into());
    global.set_card_hide(labels.card_hide.into());
    global.set_continue_reading(labels.continue_reading.into());
    global.set_show_performance(labels.show_performance.into());
    global.set_jump_latest(labels.jump_latest.into());
    global.set_follow_latest(labels.follow_latest.into());
    global.set_reopen_ledger(labels.reopen_ledger.into());
    global.set_open_offline(labels.open_offline.into());
    global.set_card_title(labels.card_title.into());
    global.set_card_note(labels.card_note.into());
    global.set_detail_title(labels.detail_title.into());
    global.set_artifacts_title(labels.artifacts_title.into());
    global.set_overlays_title(labels.overlays_title.into());
    global.set_raw_data_title(labels.raw_data_title.into());
    global.set_col_seq(labels.columns[0].into());
    global.set_col_time(labels.columns[1].into());
    global.set_col_level(labels.columns[2].into());
    global.set_col_module(labels.columns[3].into());
    global.set_col_event(labels.columns[4].into());
    global.set_col_link(labels.columns[5].into());
    global.set_col_port(labels.columns[6].into());
    global.set_launcher_title(labels.launcher_title.into());
    global.set_unlock_owner(labels.unlock_owner.into());
    global.set_unlock_statement(labels.unlock_statement.into());
    global.set_unlock_confirm(labels.unlock_confirm.into());
    global.set_resume_scheduling(labels.resume_scheduling.into());
    global.set_resume_statement(labels.resume_statement.into());
    global.set_resume_confirm(labels.resume_confirm.into());
    global.set_resume_record(labels.resume_record.into());
    global.set_resume_record_statement(labels.resume_record_statement.into());
    global.set_resume_record_confirm(labels.resume_record_confirm.into());
    global.set_start(labels.start.into());
    global.set_pause_all(labels.pause_all.into());
    global.set_resume_all(labels.resume_all.into());
    global.set_pause_all_hold(labels.pause_all_hold.into());
    global.set_resume_all_hold(labels.resume_all_hold.into());
    global.set_perf_show(labels.perf_show.into());
    global.set_perf_hide(labels.perf_hide.into());
    global.set_pause_account(labels.pause_account.into());
    global.set_resume_account(labels.resume_account.into());
    global.set_pause_device(labels.pause_device.into());
    global.set_resume_device(labels.resume_device.into());
    global.set_pause_app(labels.pause_app.into());
    global.set_resume_app(labels.resume_app.into());
    global.set_performance_preset(labels.performance_preset.into());
    global.set_back_to_file(labels.back_to_file.into());
    global.set_preset_confirm(labels.preset_confirm.into());
    global.set_concurrent_runs(labels.setting_concurrent_runs.into());
    global.set_host_desk(labels.host_desk.into());
    global.set_host_foreground(labels.host_foreground.into());
    global.set_host_background(labels.host_background.into());
    global.set_apply(labels.apply.into());
    global.set_request_shutdown(labels.request_shutdown.into());
    global.set_request_shutdown_hold(labels.request_shutdown_hold.into());
    global.set_open_ledger(labels.open_ledger.into());
    global.set_add_instance(labels.add_instance.into());
    // `add_instance_note` follows the gate of how to use the Lab directly: the workbench's paint
    // sets it (`Ui::paint_add_instance_note`).
    global.set_add_title(labels.add_title.into());
    global.set_add_reread(labels.add_reread.into());
    global.set_add_close(labels.add_close.into());
    global.set_add_emulators(labels.add_emulators.into());
    global.set_add_game(labels.add_game.into());
    global.set_add_server(labels.add_server.into());
    global.set_add_alias(labels.add_alias.into());
    global.set_add_advanced_show(labels.add_advanced_show.into());
    global.set_add_advanced_hide(labels.add_advanced_hide.into());
    global.set_add_backends_note(labels.add_backends_note.into());
    global.set_add_confirm(labels.add_confirm.into());
    global.set_add_left_title(labels.add_left_title.into());
    global.set_add_reread_operation(labels.add_reread_operation.into());
    global.set_add_undo(labels.add_undo.into());
    global.set_runners_title(labels.runners_title.into());
    global.set_runners_reread(labels.runners_reread.into());
    global.set_runners_hint(labels.runners_hint.into());
    global.set_runners_files_show(labels.runners_files_show.into());
    global.set_runners_files_hide(labels.runners_files_hide.into());
    global.set_runners_add(labels.runners_add.into());
    global.set_runners_update(labels.runners_update.into());
    global.set_runners_remove(labels.runners_remove.into());
    global.set_runners_edit_close(labels.runners_edit_close.into());
    global.set_runners_pick_declaration(labels.runners_pick_declaration.into());
    global.set_runners_pick_folder(labels.runners_pick_folder.into());
    global.set_runners_id(labels.runners_id.into());
    global.set_runners_redeclare(labels.runners_redeclare.into());
    global.set_runners_plan(labels.runners_plan.into());
    global.set_runners_ack(labels.runners_ack.into());
    global.set_runners_here_hint(labels.runners_here_hint.into());
    global.set_runners_attach(labels.runners_attach.into());
    global.set_runners_move_home(labels.runners_move_home.into());
    global.set_runners_detach(labels.runners_detach.into());
    global.set_runners_home(labels.runners_home.into());
    global.set_runners_lift(labels.tasks_lift.into());
    global.set_config_file(labels.config_file.into());
    global.set_start_log(labels.start_log.into());
    global.set_open_settings(labels.open_settings.into());
    global.set_back_to_workbench(labels.back_to_workbench.into());
    global.set_settings_daily(labels.settings_daily.into());
    global.set_settings_advanced(labels.settings_advanced.into());
    global.set_settings_runtime(labels.settings_runtime.into());
    global.set_settings_appearance(labels.settings_appearance.into());
    global.set_developer_declaration(labels.developer_declaration.into());
    global.set_developer_note(labels.developer_note.into());
    global.set_agent_harness_declaration(labels.agent_harness_declaration.into());
    global.set_agent_harness_note(labels.agent_harness_note.into());
    global.set_picture_title(labels.picture_title.into());
    global.set_picture_overlays(labels.picture_overlays.into());
    global.set_tasks_tab(labels.tasks_tab.into());
    global.set_tasks_held_note(labels.tasks_held_note.into());
    global.set_tasks_names_unreadable(labels.tasks_names_unreadable.into());
    global.set_tasks_cut_short(labels.tasks_cut_short.into());
    global.set_tasks_fold(labels.tasks_fold.into());
    global.set_tasks_fold_note(labels.tasks_fold_note.into());
    global.set_tasks_irreversible(labels.tasks_irreversible.into());
    global.set_tasks_risky(labels.tasks_risky.into());
    global.set_goals_tab(labels.goals_tab.into());
    global.set_goals_later(labels.goals_later.into());
    global.set_goals_set(labels.goals_set.into());
    global.set_goals_confirm(labels.goals_confirm.into());
    global.set_goals_cancel(labels.goals_cancel.into());
    global.set_goals_order_up(labels.goals_order_up.into());
    global.set_goals_order_down(labels.goals_order_down.into());
    global.set_goals_order_remove(labels.goals_order_remove.into());
    global.set_goals_order_save(labels.goals_order_save.into());
    global.set_goals_order_discard(labels.goals_order_discard.into());
    global.set_goals_order_search(labels.goals_order_search.into());
    global.set_goals_order_chosen_label(labels.goals_order_chosen_label.into());
    global.set_goals_order_options_label(labels.goals_order_options_label.into());
    global.set_goals_order_gone_mark(labels.goals_order_gone_mark.into());
    global.set_goals_none_chosen(labels.goals_none_chosen.into());
    global.set_goals_records_add(labels.goals_records_add.into());
    global.set_goals_records_change(labels.goals_records_change.into());
    global.set_goals_records_remove(labels.goals_records_remove.into());
    global.set_goals_picker_search(labels.goals_picker_search.into());
    global.set_goals_picker_all(labels.goals_picker_all.into());
    global.set_goals_picker_keys_label(labels.goals_picker_keys_label.into());
    global.set_goals_picker_save(labels.goals_picker_save.into());
    global.set_goals_picker_back(labels.goals_picker_back.into());
    global.set_refresh_frame(labels.refresh_frame.into());
    global.set_refresh_cost(labels.refresh_cost.into());
    global.set_resource_title(labels.resource_title.into());
    global.set_resource_in_use(labels.resource_in_use.into());
    global.set_resource_more(labels.resource_more.into());
    global.set_resource_open(labels.resource_open.into());
    global.set_rescue_check(labels.rescue_check.into());
    global.set_rescue_emulator(labels.rescue_emulator.into());
    global.set_rescue_emulator_start(labels.rescue_emulator_start.into());
    global.set_rescue_emulator_stop(labels.rescue_emulator_stop.into());
    global.set_rescue_emulator_restart(labels.rescue_emulator_restart.into());
    global.set_rescue_game(labels.rescue_game.into());
    global.set_rescue_game_launch(labels.rescue_game_launch.into());
    global.set_rescue_game_restart(labels.rescue_game_restart.into());
    global.set_rescue_stop_run(labels.rescue_stop_run.into());
    global.set_rescue_close_task(labels.rescue_close_task.into());
    global.set_rescue_rules(labels.rescue_rules.into());
    global.set_rules_close(labels.rules_close.into());
    global.set_rules_add_open(labels.rules_add_open.into());
    global.set_weekday_0(labels.rules_weekdays[0].into());
    global.set_weekday_1(labels.rules_weekdays[1].into());
    global.set_weekday_2(labels.rules_weekdays[2].into());
    global.set_weekday_3(labels.rules_weekdays[3].into());
    global.set_weekday_4(labels.rules_weekdays[4].into());
    global.set_weekday_5(labels.rules_weekdays[5].into());
    global.set_weekday_6(labels.rules_weekdays[6].into());
    global.set_rules_from(labels.rules_from.into());
    global.set_rules_to(labels.rules_to.into());
    global.set_rules_start_placeholder(labels.rules_start_placeholder.into());
    global.set_rules_end_placeholder(labels.rules_end_placeholder.into());
    global.set_rules_whole_day(labels.rules_whole_day.into());
    global.set_rules_add(labels.rules_add.into());
    global.set_rules_form_note(labels.rules_form_note.into());
    global.set_rules_delete(labels.rules_delete.into());
    global.set_rules_clear(labels.rules_clear.into());
    global.set_rules_clear_confirm(labels.rules_clear_confirm.into());
    global.set_rules_idle(labels.setting_idle_action.into());
    global.set_rules_idle_nothing(labels.rules_idle_nothing.into());
    global.set_rules_idle_close(labels.rules_idle_close.into());
    global.set_rules_idle_rest(labels.rules_idle_rest.into());
    global.set_rules_gap(labels.setting_rest_gap.into());
    global.set_minutes(labels.minutes_unit.into());
    global.set_rules_start(labels.setting_start_emulator.into());
    global.set_rules_on(labels.rules_on.into());
    global.set_rules_off(labels.rules_off.into());
    global.set_rules_start_note(labels.rules_start_note.into());
    global.set_evidence_days(labels.setting_evidence_days.into());
    global.set_days(labels.days_unit.into());
    global.set_save(labels.save.into());
    global.set_acknowledge(labels.acknowledge.into());
    global.set_touch_backend(labels.backend_touch.into());
    global.set_capture_backend(labels.backend_capture.into());
    global.set_use_file_value(labels.backend_use_file_value.into());
    // Its seconds are the contract's and the client's, filled in here.
    global.set_backend_effect(workbench::settings::backend_effect_words(labels).into());
    global.set_backend_pair_note(labels.backend_pair_note.into());
    global.set_backend_ask(labels.backend_ask.into());
    global.set_apply_both(labels.backend_apply_both.into());
    global.set_cancel(labels.cancel.into());
    global.set_table_title(labels.table_title.into());
    global.set_table_note(labels.table_note.into());
    global.set_table_instance(labels.table_instance.into());
    global.set_table_quiet(labels.setting_quiet.into());
    global.set_table_start(labels.setting_start_emulator.into());
    global.set_table_idle(labels.setting_idle_action.into());
    global.set_table_backends(labels.table_backends.into());
    global.set_table_touch_short(labels.table_touch_short.into());
    global.set_table_capture_short(labels.table_capture_short.into());
    global.set_table_link(labels.table_link.into());
    global.set_table_quiet_note(labels.table_quiet_note.into());
    global.set_table_start_note(labels.table_start_note.into());
    global.set_table_idle_note(labels.table_idle_note.into());
    global.set_table_link_note(labels.table_link_note.into());
    let back =
        |backend: &str| fill(labels.table_backend_note, &[backend, labels.backend_use_file_value]);
    global.set_table_back_touch(back(labels.backend_touch).into());
    global.set_table_back_capture(back(labels.backend_capture).into());
    global.set_caption_minimize(labels.caption_minimize.into());
    global.set_caption_maximize(labels.caption_maximize.into());
    global.set_caption_restore(labels.caption_restore.into());
    global.set_caption_close(labels.caption_close.into());
}
