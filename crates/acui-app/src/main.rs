// SPDX-License-Identifier: GPL-3.0-only
//! ActingCommand 监控台 / ActingCommand Console. Its main window is the
//! workbench (`ui`): the Runtime in plain words with the launcher's Start and
//! Request Shutdown (`launcher`), the latter on its settings page with the
//! language, the text size and the theme (`skin`); `--page` opens it on that
//! page, and `--account` with that account's picture. And the way into the
//! advanced troubleshooting and ledger window
//! (`ledger`) — a read-only window over this run's state root, opened through
//! the formal ledger read face, offline over the files or online through the
//! typed client of the running Runtime, with the launcher's technical lines and
//! its unlock entry. That window opens only when asked: from the workbench, or
//! at the start with `--tab` or `--source`; at most one per source.
//!
//! While it is up two threads read the Runtime for the workbench (`workbench`).
//!
//! A start that fails is shown in a window of its own (`report`); a state root
//! this run cannot find is said in red on the workbench, which stays, in plain
//! words: the usage, with the keys that name one, goes to the technical log. Every
//! word is put together when it is painted, in the language shown then (`ui`,
//! `phrase`), so a language, a text size or a theme picked in any window takes
//! effect at once in every window. A ledger window comes up first; its own reader
//! thread then opens the read face and does every read of it, and the window
//! is painted from what the reads leave in its state, never from the read face
//! itself. Started directly, the program opens no console window of its own;
//! what it has to print goes to the console it was started from, if any.

#![cfg_attr(windows, windows_subsystem = "windows")]
// The native window work is acui-glass's; `report` and `identity` are the exceptions here.
#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod identity;
mod device_window;
mod install;
mod launcher;
mod backdrop;
mod ledger;
mod phrase;
#[allow(unsafe_code)]
mod report;
mod settings;
mod skin;
mod strings;
mod ui;
mod workbench;

use std::path::PathBuf;
use std::process::ExitCode;

use acui_model::tab_from_name;
use acui_rows::LedgerView;
use acui_source::SourceMode;
use anyhow::{bail, Result};
use launcher::Launcher;
use report::Fatal;
use strings::{fill, Language};
use ui::Ui;
use workbench::model::Page;

slint::include_modules!();

#[derive(Default)]
struct Args {
    /// `--root`: the single-location root this run belongs to; a console that sits in
    /// one may only repeat it (`install::place`).
    root: Option<PathBuf>,
    state_root: Option<PathBuf>,
    tab: Option<LedgerView>,
    /// `--lang` overrides the settings file for this run only.
    language: Option<Language>,
    /// `--source`, when given; a ledger window of no source asked for reads
    /// the default one, `auto`.
    source: Option<SourceMode>,
    /// `--page`: the workbench's page the window opens on; the accounts when not given.
    page: Option<Page>,
    /// `--account`: the alias of the account whose picture the workbench shows when it
    /// opens; the first account's when not given, or when no account has it.
    account: Option<String>,
    help: bool,
}

fn parse_args() -> Result<Args> {
    let mut args = Args::default();
    let mut argv = std::env::args().skip(1);
    while let Some(flag) = argv.next() {
        match flag.as_str() {
            "--root" => match argv.next() {
                Some(path) => args.root = Some(PathBuf::from(path)),
                None => bail!("--root 缺少路径 / --root needs a path"),
            },
            "--state-root" => match argv.next() {
                Some(path) => args.state_root = Some(PathBuf::from(path)),
                None => bail!("--state-root 缺少路径 / --state-root needs a path"),
            },
            "--tab" => {
                let name = match argv.next() {
                    Some(name) => name,
                    None => bail!("--tab 缺少取值 / --tab needs a value"),
                };
                args.tab = match tab_from_name(&name) {
                    Some(view) => Some(view),
                    None => bail!("未知的 --tab 取值 / unknown --tab value: {name}"),
                };
            }
            "--lang" => {
                let name = match argv.next() {
                    Some(name) => name,
                    None => bail!("--lang 缺少取值 / --lang needs a value"),
                };
                args.language = match Language::from_wire(&name) {
                    Some(language) => Some(language),
                    None => bail!("未知的 --lang 取值 / unknown --lang value: {name}"),
                };
            }
            "--source" => {
                let name = match argv.next() {
                    Some(name) => name,
                    None => bail!("--source 缺少取值 / --source needs a value"),
                };
                args.source = match SourceMode::from_wire(&name) {
                    Some(mode) => Some(mode),
                    None => bail!("未知的 --source 取值 / unknown --source value: {name}"),
                };
            }
            "--page" => {
                let name = match argv.next() {
                    Some(name) => name,
                    None => bail!("--page 缺少取值 / --page needs a value"),
                };
                args.page = match Page::from_wire(&name) {
                    Some(page) => Some(page),
                    None => bail!("未知的 --page 取值 / unknown --page value: {name}"),
                };
            }
            "--account" => match argv.next() {
                Some(alias) => args.account = Some(alias),
                None => bail!("--account 缺少应用名 / --account needs an application name"),
            },
            "--help" | "-h" => args.help = true,
            other => bail!("未知参数 / unknown argument: {other}"),
        }
    }
    Ok(args)
}

/// Every way out of a start goes through `report`: the usage, a command line
/// it cannot read, and whatever stops `run`, each with its exit code. Where the
/// paths come from is placed first, by `--root` and where this program is, since
/// the settings file goes by the same place; a command
/// line that cannot be read places by where this program is alone.
fn main() -> ExitCode {
    report::begin();
    let parsed = parse_args();
    let place = install::place(parsed.as_ref().ok().and_then(|args| args.root.as_deref()));
    let loaded = settings::load(place.settings_root.as_deref());
    // A failure is said in the language this run would have shown: `--lang`
    // when the command line got that far, else the file's.
    let language = parsed
        .as_ref()
        .ok()
        .and_then(|args| args.language)
        .unwrap_or(loaded.settings.language);
    let labels = language.labels();
    let factor = loaded.settings.text_size.factor();
    for issue in &loaded.issues {
        report::log("settings", &issue.text(labels));
    }
    // The numbers a person feels, as the file says them, for the whole run and every crate, before
    // any window, thread or read takes one.
    if !acui_model::tuning::set(loaded.settings.tuning.clone()) {
        report::log("settings", "the numbers of the settings file were kept already");
    }
    let args = match parsed {
        Ok(args) => args,
        Err(error) => {
            let text = format!("{error}\n\n{}", labels.usage);
            return report::fatal(&Fatal::arguments(text), labels, factor);
        }
    };
    if args.help {
        return report::help(labels, factor);
    }
    match run(args, place, loaded, language) {
        Ok(()) => ExitCode::SUCCESS,
        Err(fatal) => report::fatal(&fatal, labels, factor),
    }
}

/// The workbench comes up whatever this run's paths are, on the page `--page`
/// names and with the picture of the account `--account` names, once a `Status` lists
/// it: a state root it cannot find is said on it in red, and only Start,
/// Request Shutdown and the ledger window are off. Then the reading threads,
/// whose first `Status` read is the first word on the Runtime. A ledger window opens at the
/// start only for `--tab` or `--source`: the fixed entry passes `--state-root`
/// on every start, and that alone opens none. Once the event loop is over the
/// reading threads are told to end, the windows are hidden and let go, and then
/// the shared state. Where the paths and the settings file came from goes to the
/// technical log once, as an entry that does not by itself put the log on the windows.
/// In an installation folder (root mode) every connection to a Runtime, a read's as a
/// person's, is first checked to reach that folder's Runtime (`identity`), from before
/// anything is read or can be pressed: one that is not is not connected to at all.
fn run(
    args: Args,
    place: install::Place,
    loaded: settings::Loaded,
    language: Language,
) -> Result<(), Fatal> {
    let labels = language.labels();
    let settings::Loaded { settings: stored, file, issues, chosen } = loaded;
    let resolved = place.source.and_then(|source| install::resolve(&args, source, &stored));
    match &resolved {
        Ok(paths) => report::log_quiet("place", &paths.log_line(file.path())),
        Err(issue) => {
            report::log("startup", &issue.log_text(labels));
            let shown = file.path().map_or_else(|| "none".to_owned(), |path| path.display().to_string());
            report::log_quiet("place", &format!("settings={shown}"));
        }
    }
    if let Some(text) = chosen.log_text() {
        report::log_quiet("place", &text);
    }
    let launcher = resolved.map(Launcher::new);
    // The Runtime's build manifest lies beside its programs, not under the state root: the folder
    // of the `actingd.exe` this run resolved, for every read of the Runtime's declared revisions.
    let programs = launcher
        .as_ref()
        .ok()
        .and_then(|launcher| launcher.actingd_exe.as_ref())
        .and_then(|exe| exe.parent())
        .map(|folder| folder.to_path_buf());
    match programs {
        Some(folder) => {
            if !acui_source::name_runtime_programs(folder) {
                report::log("place", "the folder of the Runtime's programs was named already");
            }
        }
        None => report::log_quiet("place", "no actingd_exe: the Runtime's build manifest is not read"),
    }
    if let Some(root) = launcher.as_ref().ok().and_then(|launcher| launcher.checked_root.clone()) {
        if !acui_source::guard_connections(move |facts| identity::admit(&root, facts)) {
            report::log("place", "the check of the Runtime's connections was set already");
        }
    }
    let ui = Ui::new(language, &stored, file, issues, launcher);
    if let Some(page) = args.page {
        workbench::show_page(&ui, page);
    }
    if let Some(alias) = args.account {
        ui.model.borrow_mut().name_account(alias);
    }
    let window_failed =
        |error: slint::PlatformError| Fatal::failed(fill(labels.window_failed, &[&error.to_string()]));
    let workbench = WorkbenchWindow::new().map_err(window_failed)?;
    ui.show_workbench(workbench).map_err(window_failed)?;
    workbench::start(&ui, stored.preview_frame_gap);
    // #524 509s: the background picture the settings file names, read off this thread.
    ui.load_backdrop();
    if args.tab.is_some() || args.source.is_some() {
        ui.open_ledger(args.source.unwrap_or_default(), args.tab);
    }
    let ran = slint::run_event_loop().map_err(window_failed);
    ui.close_all();
    drop(ui);
    ran
}
