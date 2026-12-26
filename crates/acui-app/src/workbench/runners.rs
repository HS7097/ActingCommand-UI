// SPDX-License-Identifier: GPL-3.0-only
//! The Settings page's section of this machine's external runners (External runners E2): the
//! programs the configuration's `external_runners` registers for an external step of a task
//! package, and the state of their files, as the root's own Lab reads them
//! (`acui_source::external_runners::read_runners`: `external-runner` and `external-runner check`,
//! each as `Lab-救急`, which only read). It is read on a thread of its own (`THREAD`) as the Settings
//! page is gone to and as its "Read Again" is pressed, one read at a time and never on a clock; the
//! window's thread never waits for it, and the page shows the newest read that came. Nothing here
//! writes: adding, removing or updating a runner comes later (E3), and so do its display name and
//! version, whose place each row keeps (`RunnerView::subtitle`, empty for now).
//!
//! Each runner's row: its identifier; whether the file read is the one the running Runtime uses;
//! its program and whether the configuration writes its digest; how its program reaches the device
//! (lent to it, or the Runtime takes frames and inputs for it); the longest one run may take; how
//! many files it has and how many of them write a digest; its newest run, when it began, its state
//! and failure code, its run id, or why none is named (none in the window read, none among the runs
//! looked at, the Runtime stopped, the runs not read); and its health by the check, fine or the first file that does not pass (the one the Runtime names)
//! file that does not pass with its place and path, every file's line shown on demand. Whatever is
//! not read is said with its codes, never as an empty list; a Lab without the two rows, of a Runtime
//! before them, is said without an error. Every step, command line and whole answer is in the
//! technical log.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use acui_source::external_runners::{
    max_time, read_runners, Checked, DeviceAccess, FileChecked, FileState, InEffect, Lang, LastRun,
    Listed, MaxTime, NotAnswered, RunState, RunnerListed, RunnersRead, Said,
};
use acui_source::install_guard::InstallState;
use slint::SharedString;

use super::paint::sync;
use super::read::panic_message;
use crate::launcher::spawn_worker;
use crate::report;
use crate::strings::{fill, Labels, Language};
use crate::ui::Ui;
use crate::{RunnerView, RunnersData};

/// The thread a read runs on, and what the technical log's lines of the section are under.
pub const THREAD: &str = "acui-runners";

/// The section: the read out and the newest that came, and the runners whose every file shows. In
/// the workbench's `Model`.
#[derive(Default)]
pub struct RunnersPanel {
    /// How many reads were asked this run: each is told by its number.
    asked: u64,
    /// The read out, by its number: at most one.
    out: Option<u64>,
    /// The newest read that came, or why none could be.
    came: Option<Came>,
    /// The runners whose every file's line shows, by identifier.
    open: BTreeSet<String>,
}

/// Why there is no installation folder to read with.
enum NoRoot {
    /// The console's settings cannot be read (the red bar above says why).
    Settings,
    /// The console's paths lead to no installation folder: the check that failed, in its words.
    Tools(String),
}

/// What the newest read came to.
enum Came {
    NoRoot(NoRoot),
    Read(RunnersRead),
    /// The thread to read on did not start, or the read panicked.
    Failed(String),
}

/// Where the Lab is run: the installation folder the console's paths lead to, as the workbench's
/// tools find it, and the state root of its Runtime.
fn place(ui: &Ui) -> Result<(PathBuf, PathBuf), NoRoot> {
    let launcher = ui.launcher.as_ref().map_err(|_| NoRoot::Settings)?;
    let paths = launcher.tool_paths().map_err(|issue| NoRoot::Tools(issue.to_string()))?;
    Ok((paths.root, launcher.state_root.clone()))
}

/// The Settings page gone to, or its section's "Read Again": a read, unless one is out.
pub fn ask(ui: &Ui) {
    let seq = {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        if panel.out.is_some() {
            return;
        }
        panel.asked += 1;
        panel.out = Some(panel.asked);
        panel.asked
    };
    let (root, state_root) = match place(ui) {
        Ok(place) => place,
        Err(why) => {
            let line = match &why {
                NoRoot::Settings => "the console's settings cannot be read".to_owned(),
                NoRoot::Tools(issue) => issue.clone(),
            };
            report::log(THREAD, &format!("read {seq} not run: no installation folder: {line}"));
            settle(ui, seq, Came::NoRoot(why));
            return;
        }
    };
    report::log_quiet(THREAD, &format!("read {seq} asked of {}", root.display()));
    let spawned = spawn_worker(THREAD, move || {
        let started = Instant::now();
        let read = catch_unwind(AssertUnwindSafe(|| {
            read_runners(&root, &state_root, &mut |said: Said| report::log_quiet(THREAD, &said.to_string()))
        }))
        .map_err(|panic| panic_message(&*panic));
        let took = started.elapsed();
        report::post(THREAD, move || landed(seq, read, took));
    });
    if let Err(error) = spawned {
        let why = error.to_string();
        report::log(THREAD, &format!("read {seq}: no thread to read on: {why}"));
        settle(ui, seq, Came::Failed(why));
        return;
    }
    paint(ui);
}

/// A runner's "List Every File" or "Hide the Files", by its identifier.
pub fn files_toggled(ui: &Ui, runner: &str) {
    {
        let mut model = ui.model.borrow_mut();
        let open = &mut model.runners_panel_mut().open;
        if !open.remove(runner) {
            open.insert(runner.to_owned());
        }
    }
    paint(ui);
}

/// Whether a read came to something to look at in the log: anything but both rows answered.
fn worth_a_note(read: &Result<RunnersRead, String>) -> bool {
    !matches!(read, Ok(RunnersRead::Ran { list, check }) if list.answer.is_ok() && check.answer.is_ok())
}

/// A read is over, on the event loop: what it came to in the log, then on the page.
fn landed(seq: u64, read: Result<RunnersRead, String>, took: Duration) {
    let ms = took.as_millis();
    let line = match &read {
        Ok(RunnersRead::Ran { list, check }) => format!(
            "read {seq} came ({ms} ms): {} {}; {} {}",
            list.command,
            match &list.answer {
                Ok(listed) => format!("{} runner(s)", listed.runners.len()),
                Err(why) => format!("{why:?}"),
            },
            check.command,
            match &check.answer {
                Ok(checked) => format!("ok {}", checked.ok),
                Err(why) => format!("{why:?}"),
            },
        ),
        Ok(other) => format!("read {seq} came ({ms} ms): {other:?}"),
        Err(why) => format!("read {seq} panicked ({ms} ms): {why}"),
    };
    if worth_a_note(&read) {
        report::log(THREAD, &line);
    } else {
        report::log_quiet(THREAD, &line);
    }
    let Some(ui) = crate::ui::current() else {
        return;
    };
    let came = match read {
        Ok(read) => Came::Read(read),
        Err(why) => Came::Failed(why),
    };
    settle(&ui, seq, came);
}

/// The read `seq` came to `came`: the page shows it, unless another read was asked since.
fn settle(ui: &Ui, seq: u64, came: Came) {
    {
        let mut model = ui.model.borrow_mut();
        let panel = model.runners_panel_mut();
        if panel.out != Some(seq) {
            report::log_quiet(THREAD, &format!("read {seq} came when it was not out: let go"));
            return;
        }
        panel.out = None;
        panel.came = Some(came);
    }
    paint(ui);
    ui.paint_log_notes();
}

/// The section as it stands, into the window, in the language shown.
pub fn paint(ui: &Ui) {
    let Some(window) = ui.workbench() else {
        return;
    };
    let (data, rows) = {
        let model = ui.model.borrow();
        shown(model.runners_panel(), ui.labels())
    };
    window.set_runners(data);
    sync(window.get_runner_rows(), rows, |rows| window.set_runner_rows(rows));
}

/// The page's line on the read, and how it shows: plain, amber, red.
struct Status {
    text: String,
    failed: bool,
    warning: bool,
}

impl Status {
    fn plain(text: String) -> Self {
        Self { text, failed: false, warning: false }
    }
    fn warning(text: String) -> Self {
        Self { text, failed: false, warning: true }
    }
    fn failed(text: String) -> Self {
        Self { text, failed: true, warning: false }
    }
}

/// What the window shows of the section.
fn shown(panel: &RunnersPanel, labels: &Labels) -> (RunnersData, Vec<RunnerView>) {
    let lang = match labels.tongue {
        Language::Zh => Lang::Zh,
        Language::En => Lang::En,
    };
    let mut data = RunnersData { reading: panel.out.is_some(), ..RunnersData::default() };
    let mut rows = Vec::new();
    let status = match &panel.came {
        None => None,
        Some(Came::NoRoot(NoRoot::Settings)) => Some(Status::failed(labels.runners_no_settings.to_owned())),
        Some(Came::NoRoot(NoRoot::Tools(issue))) => Some(Status::failed(fill(labels.runners_no_root, &[issue]))),
        Some(Came::Failed(why)) => Some(Status::failed(fill(labels.runners_failed, &[why]))),
        Some(Came::Read(read)) => read_status(read, labels, lang, &mut data, &mut rows, &panel.open),
    };
    let status = if panel.out.is_some() { Some(Status::plain(labels.runners_reading.to_owned())) } else { status };
    if let Some(status) = status {
        data.status = status.text.into();
        data.status_failed = status.failed;
        data.status_warning = status.warning;
    }
    (data, rows)
}

/// The line a read says, and, when the list answered, the file read, the Runtime's warnings and
/// the runners' rows.
fn read_status(
    read: &RunnersRead,
    labels: &Labels,
    lang: Lang,
    data: &mut RunnersData,
    rows: &mut Vec<RunnerView>,
    open: &BTreeSet<String>,
) -> Option<Status> {
    let (list, check) = match read {
        RunnersRead::NotThisRoot => return Some(Status::warning(labels.runners_not_this_root.to_owned())),
        RunnersRead::NotRun(InstallState::Unreadable(why)) => {
            return Some(Status::failed(fill(labels.runners_install_unreadable, &[why])))
        }
        RunnersRead::NotRun(InstallState::Unfinished { .. }) => {
            return Some(Status::warning(labels.runners_install_unfinished.to_owned()))
        }
        RunnersRead::NotRun(InstallState::Working | InstallState::Idle) => {
            return Some(Status::warning(labels.runners_install_working.to_owned()))
        }
        RunnersRead::NoLab(None) => return Some(Status::failed(labels.runners_no_lab.to_owned())),
        RunnersRead::NoLab(Some(why)) => {
            return Some(Status::failed(fill(labels.runners_lab_unknown, &[why.in_lang(lang)])))
        }
        RunnersRead::HelpUnknown(why) => {
            return Some(Status::failed(fill(labels.runners_help_unknown, &[why.in_lang(lang)])))
        }
        // A Runtime before the rows: said, no error.
        RunnersRead::Lacking(lacking) => return Some(Status::plain(fill(labels.runners_lacking, &[&lacking.join(", ")]))),
        RunnersRead::Ran { list, check } => (list, check),
    };
    let listed = match &list.answer {
        Ok(listed) => listed,
        Err(NotAnswered::Refused { code, outcome, .. }) => {
            return Some(Status::failed(fill(labels.runners_list_refused, &[code, outcome])))
        }
        Err(NotAnswered::Unknown(why)) => return Some(Status::failed(fill(labels.runners_list_unknown, &[why]))),
    };
    data.config = fill(
        labels.runners_config,
        &[&listed.config.path, &in_effect_said(&listed.config.in_effect, labels)],
    )
    .into();
    let mut notes: Vec<String> = Vec::new();
    let checked_warnings = check.answer.as_ref().map(|checked| checked.warnings.as_slice()).unwrap_or_default();
    for warning in listed.warnings.iter().chain(checked_warnings) {
        let note = fill(labels.runners_warning, &[warning]);
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    data.notes = notes.join("\n").into();
    rows.extend(
        listed
            .runners
            .iter()
            .map(|runner| row_view(runner, listed, &check.answer, open.contains(&runner.runner), labels)),
    );
    listed.runners.is_empty().then(|| Status::plain(labels.runners_none.to_owned()))
}

fn in_effect_said(in_effect: &InEffect, labels: &Labels) -> String {
    match in_effect {
        InEffect::Yes => labels.runners_in_effect_yes.to_owned(),
        InEffect::No => labels.runners_in_effect_no.to_owned(),
        InEffect::RuntimeStopped => labels.runners_in_effect_stopped.to_owned(),
        InEffect::Unknown => labels.runners_in_effect_unknown.to_owned(),
        InEffect::NotApplicable => labels.runners_in_effect_not_applicable.to_owned(),
        InEffect::Other(word) => fill(labels.runners_in_effect_other, &[word]),
    }
}

fn run_state_said(state: &RunState, labels: &Labels) -> String {
    match state {
        RunState::NotFound => labels.runners_run_not_found.to_owned(),
        RunState::Admitted => labels.runners_run_admitted.to_owned(),
        RunState::Running => labels.runners_run_running.to_owned(),
        RunState::Succeeded => labels.runners_run_succeeded.to_owned(),
        RunState::Failed => labels.runners_run_failed.to_owned(),
        RunState::Cancelled => labels.runners_run_cancelled.to_owned(),
        RunState::InterruptedUnterminated => labels.runners_run_interrupted.to_owned(),
        RunState::Other(word) => fill(labels.runners_run_other, &[word]),
    }
}

/// A file's place: the program, or the n-th of the runner's files.
fn place_said(file: &FileChecked, labels: &Labels) -> String {
    match file.file {
        0 => labels.runners_place_program.to_owned(),
        n => fill(labels.runners_place_file, &[&n.to_string()]),
    }
}

/// A file's state; one found whose digest is not written is said so.
fn state_said(file: &FileChecked, labels: &Labels) -> String {
    match &file.state {
        FileState::Ok if !file.sha256_written => labels.runners_state_unhashed.to_owned(),
        FileState::Ok => labels.runners_state_ok.to_owned(),
        FileState::Missing => labels.runners_state_missing.to_owned(),
        FileState::Sha256Mismatch => labels.runners_state_mismatch.to_owned(),
        FileState::Unreadable => labels.runners_state_unreadable.to_owned(),
        FileState::Other(word) => fill(labels.runners_state_other, &[word]),
    }
}

/// One file's line: its place, its path, its state, and the cause of one that cannot be read.
fn file_line(file: &FileChecked, labels: &Labels) -> String {
    let mut line = fill(labels.runners_file_line, &[&place_said(file, labels), &file.path, &state_said(file, labels)]);
    if let Some(cause) = &file.cause {
        line.push_str(&fill(labels.runners_file_cause, &[cause]));
    }
    line
}

/// The runner's newest run, or why none is named.
fn last_run_line(runner: &RunnerListed, listed: &Listed, labels: &Labels) -> String {
    match (&runner.last_run, &listed.runs) {
        (Some(run), _) => run_line(run, labels),
        (None, Some(runs)) if runs.complete => {
            fill(labels.runners_last_none, &[&acui_rows::format_minute(runs.since_unix_ms)])
        }
        (None, Some(runs)) => fill(
            labels.runners_last_not_found,
            &[&acui_rows::format_minute(runs.since_unix_ms), &runs.examined.to_string()],
        ),
        (None, None) if runner.in_effect == InEffect::RuntimeStopped => labels.runners_last_stopped.to_owned(),
        (None, None) => labels.runners_last_unread.to_owned(),
    }
}

fn run_line(run: &LastRun, labels: &Labels) -> String {
    let began = acui_rows::format_minute(run.first_fact_unix_ms);
    let state = run_state_said(&run.state, labels);
    match &run.failure_code {
        Some(code) => fill(labels.runners_last_run_failed, &[&began, &state, code, &run.request_id]),
        None => fill(labels.runners_last_run, &[&began, &state, &run.request_id]),
    }
}

/// The runner's health by the check, how it shows (red when it cannot run or was not checked), and
/// every file's line when the check named it.
fn health(runner: &RunnerListed, check: &Result<Checked, NotAnswered>, labels: &Labels) -> (String, bool, Vec<String>) {
    let checked = match check {
        Ok(checked) => checked,
        Err(NotAnswered::Refused { code, outcome, .. }) => {
            return (fill(labels.runners_health_refused, &[code, outcome]), true, Vec::new())
        }
        Err(NotAnswered::Unknown(why)) => return (fill(labels.runners_health_unknown, &[why]), true, Vec::new()),
    };
    let Some(row) = checked.runners.iter().find(|row| row.runner == runner.runner) else {
        return (labels.runners_health_absent.to_owned(), true, Vec::new());
    };
    let files = row.files.iter().map(|file| file_line(file, labels)).collect();
    match row.worst() {
        Some(worst) => {
            let said = fill(
                labels.runners_health_bad,
                &[
                    &row.files.len().to_string(),
                    &row.failing().to_string(),
                    &place_said(worst, labels),
                    &worst.path,
                    &state_said(worst, labels),
                ],
            );
            (said, true, files)
        }
        // Every file passes, yet the check says it does not: as the Lab answered, not known.
        None if !row.ok => (fill(labels.runners_health_unknown, &["ok false, every file ok"]), true, files),
        None => (labels.runners_health_ok.to_owned(), false, files),
    }
}

/// One runner's row.
fn row_view(
    runner: &RunnerListed,
    listed: &Listed,
    check: &Result<Checked, NotAnswered>,
    open: bool,
    labels: &Labels,
) -> RunnerView {
    let program = if runner.program_sha256_written { labels.runners_program } else { labels.runners_program_unhashed };
    let access = match &runner.device_access {
        DeviceAccess::Lent => labels.runners_lent.to_owned(),
        DeviceAccess::Proxy => labels.runners_proxy.to_owned(),
        DeviceAccess::Other(word) => fill(labels.runners_access_other, &[word]),
    };
    let longest = match max_time(runner.max_ms) {
        MaxTime::Minutes(n) => fill(labels.runners_max_minutes, &[&n.to_string()]),
        MaxTime::Seconds(n) => fill(labels.runners_max_seconds, &[&n.to_string()]),
        MaxTime::Millis(n) => fill(labels.runners_max_ms, &[&n.to_string()]),
    };
    let lines = [
        fill(labels.runners_line_in_effect, &[&in_effect_said(&runner.in_effect, labels)]),
        fill(program, &[&runner.program]),
        access,
        longest,
        fill(labels.runners_files, &[&runner.files.to_string(), &runner.files_sha256_written.to_string()]),
        last_run_line(runner, listed, labels),
    ];
    let (health, health_failed, files) = health(runner, check, labels);
    RunnerView {
        runner: runner.runner.as_str().into(),
        title: runner.runner.as_str().into(),
        // E3: the display name and version.
        subtitle: SharedString::new(),
        lines: lines.join("\n").into(),
        health: health.into(),
        health_failed,
        files_offered: !files.is_empty(),
        files_open: open,
        files: if open { files.join("\n").into() } else { SharedString::new() },
    }
}
