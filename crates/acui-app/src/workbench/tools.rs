// SPDX-License-Identifier: GPL-3.0-only
//! The root's Lab (`actinglab --json`, as `Lab-救急`; #524 509y, in place of the Runtime's old
//! `actingctl`, which #434 retires), run as a child on `acui-tools`: no window of its own,
//! its output captured, killed after `TOOL_TIMEOUT`, and no more of its answer kept
//! than `MAX_STDOUT`. Two things are asked of it, each only when asked, one after the
//! other.
//!
//! `packs`, for the task names, and the picture proportions each game's standard pack
//! declares it supports (`display.aspect_ratios`, which the live view's hint compares a
//! frame with): the only reader a client has of the display part of a game root's
//! `pack-catalog.json` (`ui.json` before Runtime 0.12.68), the one `packs` answers under `ui`. It
//! reads the selected configuration from disk, so it neither connects to the Runtime
//! nor writes to the ledger, and it runs at the start of the run, when another
//! Runtime comes up, and when the instances a `Status` lists change without one (the Lab
//! adds an instance to a running Runtime since 0.12.132, which changes the composed task
//! ids). What it says is of the selected configuration, which a running
//! Runtime may not have loaded yet; good enough for a name or a hint. So a run of it names
//! no owner epoch, and one that was out across a restart counts until the run the restart
//! asked for lands.
//!
//! A task without a name shows its package id: that is ordinary while a game root has
//! no `pack-catalog.json` (`ui.json` before Runtime 0.12.68), and says nothing. An answer
//! that could not be had, or that came with warnings, gives no names at all: every task
//! shows its package id, one line on the workbench says so, and the details are in the log.
//!
//! The same answer gives an account's daily task list (UI-3f1) what it shows of each package
//! beside its name (`PackTable`): which package each composed task runs (an installation row's
//! `task_ids`, until SS-7 names a candidate's package itself), whether the Runtime derives the
//! package irreversible, and its entry of the display part of its game root's `pack-catalog.json`
//! (`ui.json` before Runtime 0.12.68), the one `packs` answers under `ui`: its summary, its group
//! and whether it names a risk word, with each game's groups. It stands and falls with the names:
//! with warnings none of it is used either.
//!
//! `alive`, with no `--wait`, for the settings page: the watchdog's report of the root
//! (`watchdog status`' before), whether the scheduled task is there that starts a Runtime gone
//! without a formal close again, and whether the Runtime is alive. It only reads: it writes
//! nothing, and asks a Runtime it finds for its health, which records nothing. It runs as the
//! settings page is gone to, and at no other time; the watchdog's `install` and `uninstall` are
//! never run. A report is taken at any exit, and only a child that gave none failed. The page
//! shows what the report says of the task; the rest of it goes in the log, so that the window
//! shows where the log is when the rest says something is wrong (a Runtime not alive among it).
//!
//! And `op status`, with no operation id, right after `alive` in the same round: of it the
//! settings page shows only whether the root does without the Lab's entries for agents (its MCP
//! programs), as the setup wizard installed it (`acui_source::workbench::lab_answers::
//! parse_lab_entries`). It only reads the root's installer state; it is not run while an
//! installer operation is under way, as nothing here is.

use std::fmt;
use std::io::{self, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

pub use acui_source::workbench::lab_answers::{
    Displays, LabEntries, LastShutdown, NameTable, PackTable, PackUi, TaskState, WatchdogReport,
};
use acui_source::install_guard::{self, InstallState};
use acui_source::workbench::lab_answers::{parse_lab_entries, parse_packs, parse_watchdog};

use super::read::panic_message;
use crate::install::{ToolIssue, ToolPaths};
use crate::launcher::spawn_worker;
use crate::report;

/// The thread's name, also what its lines in the technical log are under.
pub const THREAD: &str = "acui-tools";

/// The Lab's initiator variable, and the initiator the UI's own Lab processes run as (Runtime
/// `contracts/lab-two-entries.md` §4.2; the same as `acui-host` `lab.rs`).
const INITIATOR_VARIABLE: &str = "ACTINGCOMMAND_INITIATOR";
const RESCUE_INITIATOR: &str = "Lab-救急";

/// Windows `CREATE_NO_WINDOW`: the output is captured, so a child gets no console.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const TOOL_TIMEOUT: Duration = Duration::from_secs(15);
const TOOL_POLL: Duration = Duration::from_millis(50);
/// How long a child's output may take to end once the child has.
const OUTPUT_ENDS: Duration = Duration::from_secs(2);
const MAX_STDOUT: u64 = 8 * 1024 * 1024;
/// stderr holds developer lines, for the log only.
const MAX_STDERR: u64 = 64 * 1024;
/// The most of a child's words one line of the log takes.
const LOG_EXCERPT: usize = 2000;
/// What one run of `packs` came to.
pub enum NamesRead {
    /// It answered. `warnings`: each as it wrote it, for the log; with any, the model
    /// uses none of the table, nor of the packages' (`packs`). The proportions are used all
    /// the same: one is there only from a `pack-catalog.json` (`ui.json` before Runtime 0.12.68)
    /// whose `display` keeps its rules, and a warning says nothing against it.
    Table { table: NameTable, packs: PackTable, displays: Displays, warnings: Vec<String> },
    /// This run cannot tell where the root's Lab is.
    NoTool(ToolIssue),
    Failed(ToolFailure),
}

impl NamesRead {
    /// The line the technical log gets about it.
    pub fn log_line(&self) -> String {
        match self {
            Self::Table { table, packs, displays, warnings } if warnings.is_empty() => format!(
                "name table: {} entries; {} packages, {} tasks; displays of {} games",
                table.len(),
                packs.len(),
                packs.task_count(),
                displays.len(),
            ),
            Self::Table { table, packs, displays, warnings } => format!(
                "name table: {} entries; {} packages, {} tasks; displays of {} games; {} warnings: {}",
                table.len(),
                packs.len(),
                packs.task_count(),
                displays.len(),
                warnings.len(),
                excerpt(warnings.join(" ").as_bytes()),
            ),
            Self::NoTool(issue) => format!("no name table: {issue}"),
            Self::Failed(failure) => format!("no name table: {failure}"),
        }
    }
}

/// What one run of the Lab's `alive` (the watchdog's report) came to.
pub enum WatchdogRead {
    /// It answered.
    Report(WatchdogReport),
    /// This run cannot tell where the root's Lab is.
    NoTool(ToolIssue),
    Failed(ToolFailure),
    /// Root mode: not run, since the Runtime the state root names is not the installation
    /// folder's, and the command asks a Runtime it finds for its health
    /// (`acui_source::tool_may_connect`).
    NotThisRoot,
}

impl WatchdogRead {
    /// The line the technical log gets about it.
    pub fn log_line(&self) -> String {
        match self {
            Self::Report(report) => {
                let exit = report.exit.map_or_else(|| "-".to_owned(), |exit| exit.to_string());
                let mut line = format!(
                    "watchdog status: {} ({}, exit {exit}), attention [{}], task {}",
                    report.decision,
                    report.category,
                    report.attention.join(", "),
                    report.task.word(),
                );
                if let Some(detail) = &report.detail {
                    line.push_str(": ");
                    line.push_str(detail);
                }
                // #524 510a: who asked the last formal close, when the report says.
                if let Some(by) = &report.last_shutdown {
                    line.push_str(&format!(
                        "; shutdown asked at {} by {}/{} through {} via {} ({}), closed at {}",
                        by.requested_at_unix_ms,
                        by.source,
                        by.actor,
                        // #524 510b: which door it came through, and what forwarded it.
                        by.channel.as_deref().unwrap_or("-"),
                        by.via.as_deref().unwrap_or("-"),
                        by.request_id,
                        by.completed_at_unix_ms.map_or_else(|| "-".to_owned(), |at| at.to_string()),
                    ));
                }
                line
            }
            Self::NoTool(issue) => format!("no watchdog status: {issue}"),
            Self::Failed(failure) => format!("no watchdog status: {failure}"),
            Self::NotThisRoot => "no watchdog status: not run, the Runtime at the state root is \
                                  not this installation folder's and the command would ask it for \
                                  its health"
                .to_owned(),
        }
    }

    /// Whether something is wrong, so that its line in the log has the window show where the
    /// log is: the settings page says so of the task, or the report says so of the rest,
    /// which the page does not show.
    pub fn is_problem(&self) -> bool {
        match self {
            Self::Report(report) => {
                matches!(report.task, TaskState::Differs | TaskState::Unread) || report.says_wrong()
            }
            Self::NoTool(_) | Self::Failed(_) | Self::NotThisRoot => true,
        }
    }
}

/// What one run of `op status` said of the Lab's entries for agents.
pub enum EntriesRead {
    /// It answered for a root the installer took.
    Read(LabEntries),
    /// This run cannot tell where the root's Lab is.
    NoTool(ToolIssue),
    Failed(ToolFailure),
}

impl EntriesRead {
    /// The line the technical log gets about it.
    pub fn log_line(&self) -> String {
        match self {
            Self::Read(LabEntries::Laid) => "op status: the Lab's entries for agents are laid".to_owned(),
            Self::Read(LabEntries::LeftOut) => {
                "op status: without [\"mcp\"], the Lab's entries for agents left out".to_owned()
            }
            Self::NoTool(issue) => format!("no op status: {issue}"),
            Self::Failed(failure) => format!("no op status: {failure}"),
        }
    }

    /// What the settings page shows: laid, left out, or not known (`None`).
    pub fn entries(&self) -> Option<LabEntries> {
        match self {
            Self::Read(entries) => Some(*entries),
            Self::NoTool(_) | Self::Failed(_) => None,
        }
    }
}

/// Why a child gave no answer to use.
pub enum ToolFailure {
    /// #524 510c: not run, an installer operation being under way at the root
    /// ([`install_guard`]) for as long as this run waited: `unfinished` when it was left
    /// unfinished rather than at work; what the markers said, for the log.
    InstallUnderWay { unfinished: bool, said: String },
    /// The command could not be put together.
    NotPrepared(String),
    NotStarted { program: PathBuf, error: String },
    /// A thread this needs did not start, or is gone.
    NoThread(String),
    /// This read panicked.
    Panicked(String),
    TimedOut { reaped: String },
    Wait { error: String, reaped: String },
    Output(String),
    TooMuchOutput,
    /// It exited with a failure: `{outcome}` on stdout, a developer line on stderr.
    Refused { exit: Option<i32>, stdout: String, stderr: String },
    /// It exited 0 with an answer not of the expected shape.
    Malformed(String),
}

impl fmt::Display for ToolFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InstallUnderWay { said, .. } => {
                write!(formatter, "not run, an install operation under way: {said}")
            }
            Self::NotPrepared(error) => write!(formatter, "command not prepared: {error}"),
            Self::NotStarted { program, error } => {
                write!(formatter, "{} did not start: {error}", program.display())
            }
            Self::NoThread(error) => write!(formatter, "no thread: {error}"),
            Self::Panicked(message) => write!(formatter, "read panicked: {message}"),
            Self::TimedOut { reaped } => {
                write!(formatter, "no answer in {} s; {reaped}", TOOL_TIMEOUT.as_secs())
            }
            Self::Wait { error, reaped } => write!(formatter, "wait failed: {error}; {reaped}"),
            Self::Output(error) => write!(formatter, "output not read: {error}"),
            Self::TooMuchOutput => write!(formatter, "output over {MAX_STDOUT} bytes"),
            Self::Refused { exit, stdout, stderr } => {
                write!(formatter, "exit {exit:?}: {stdout} | {stderr}")
            }
            Self::Malformed(what) => write!(formatter, "answer not understood: {what}"),
        }
    }
}

/// What the thread is asked to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// `packs`.
    Names,
    /// `alive`, under the number of its ask: an answer to an ask the event loop
    /// has since let go of is told apart by it.
    Watchdog(u64),
}

/// What one round runs: asks queued behind the first ask for the same runs.
#[derive(Default)]
struct Round {
    names: bool,
    /// The newest ask's number.
    watchdog: Option<u64>,
}

impl Round {
    fn add(&mut self, job: Job) {
        match job {
            Job::Names => self.names = true,
            Job::Watchdog(ask) => self.watchdog = self.watchdog.max(Some(ask)),
        }
    }
}

/// The thread: each round runs what was asked since the last, `packs` first. The sender
/// is what keeps it there. Nothing joins it: letting the sender go while a child runs
/// leaves that child to end on its own. `state_root` is this run's: in root mode
/// `alive`, which asks a Runtime it finds for its health, is not run while the
/// Runtime there is not the installation folder's.
pub fn spawn(paths: Result<ToolPaths, ToolIssue>, state_root: PathBuf) -> io::Result<Sender<Job>> {
    let (sender, commands) = mpsc::channel();
    spawn_worker(THREAD, move || run(&paths, &state_root, &commands))?;
    Ok(sender)
}

fn run(paths: &Result<ToolPaths, ToolIssue>, state_root: &Path, commands: &Receiver<Job>) {
    while let Ok(job) = commands.recv() {
        let mut round = Round::default();
        round.add(job);
        loop {
            match commands.try_recv() {
                Ok(job) => round.add(job),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        // #524 510c: no program under the root's tools while an install operation is under way.
        let held = match paths {
            Ok(paths) => wait_for_install(&paths.root, commands, &mut round),
            Err(_) => None,
        };
        if round.names {
            let started = Instant::now();
            let read = match &held {
                Some(state) => NamesRead::Failed(install_under_way(state)),
                None => match catch_unwind(AssertUnwindSafe(|| read_names(paths))) {
                    Ok(read) => read,
                    Err(panic) => {
                        NamesRead::Failed(ToolFailure::Panicked(panic_message(&*panic)))
                    }
                },
            };
            let took = started.elapsed();
            report::post(THREAD, move || super::names_read(read, took));
        }
        if let Some(ask) = round.watchdog {
            let started = Instant::now();
            let read = if !acui_source::tool_may_connect(state_root) {
                WatchdogRead::NotThisRoot
            } else if let Some(state) = &held {
                WatchdogRead::Failed(install_under_way(state))
            } else {
                match catch_unwind(AssertUnwindSafe(|| read_watchdog(paths))) {
                    Ok(read) => read,
                    Err(panic) => {
                        WatchdogRead::Failed(ToolFailure::Panicked(panic_message(&*panic)))
                    }
                }
            };
            let took = started.elapsed();
            report::post(THREAD, move || super::watchdog_read(ask, read, took));
            // And whether the root does without the Lab's entries for agents, read the same way.
            let started = Instant::now();
            let read = match &held {
                Some(state) => EntriesRead::Failed(install_under_way(state)),
                None => match catch_unwind(AssertUnwindSafe(|| read_entries(paths))) {
                    Ok(read) => read,
                    Err(panic) => EntriesRead::Failed(ToolFailure::Panicked(panic_message(&*panic))),
                },
            };
            let took = started.elapsed();
            report::post(THREAD, move || super::entries_read(read, took));
        }
    }
}

/// #524 510c: how long a round waits for the installer at work to be done, how many looks in a
/// row it gives an operation left unfinished or a lock that cannot be tried (which may stay so
/// for good), how often it looks again, and how far apart the two looks of one are
/// ([`install_guard::clear_to_run`]).
const INSTALL_WAIT: Duration = Duration::from_secs(180);
const INSTALL_STILL_LOOKS: u32 = 3;
const INSTALL_LOOK_AGAIN: Duration = Duration::from_secs(5);
const INSTALL_LOOKS_APART: Duration = Duration::from_millis(500);

/// #524 510c: waits while an installer operation is under way at `root`, looking again every
/// [`INSTALL_LOOK_AGAIN`] until two looks in a row find none, for at most [`INSTALL_WAIT`], or
/// [`INSTALL_STILL_LOOKS`] looks in a row of an operation left unfinished or of a lock that
/// cannot be tried; asks that come meanwhile join `round`. `None` when the round may run, else
/// the state it last found. The log says when it began to wait and when it stopped.
fn wait_for_install(
    root: &Path,
    commands: &Receiver<Job>,
    round: &mut Round,
) -> Option<InstallState> {
    let started = Instant::now();
    let mut waited = false;
    let mut still = 0;
    loop {
        let state = install_guard::clear_to_run(root, INSTALL_LOOKS_APART);
        if state == InstallState::Idle {
            if waited {
                let waited = started.elapsed().as_secs();
                let line = format!("no install operation now: the Lab runs (waited {waited} s)");
                report::log_quiet(THREAD, &line);
            }
            return None;
        }
        if !waited {
            report::log(
                THREAD,
                &format!(
                    "{}: {}; the Lab is not run while it lasts",
                    root.display(),
                    state.describe()
                ),
            );
            waited = true;
        }
        still = if state == InstallState::Working { 0 } else { still + 1 };
        if still >= INSTALL_STILL_LOOKS || started.elapsed() >= INSTALL_WAIT {
            return Some(state);
        }
        std::thread::sleep(INSTALL_LOOK_AGAIN);
        loop {
            match commands.try_recv() {
                Ok(job) => round.add(job),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Some(state),
            }
        }
    }
}

/// #524 510c: what a round not run for `state` answers: a lock that cannot be tried is a read
/// that failed, not the installer at work.
fn install_under_way(state: &InstallState) -> ToolFailure {
    match state {
        InstallState::Unreadable(_) => ToolFailure::NotPrepared(state.describe()),
        _ => ToolFailure::InstallUnderWay {
            unfinished: matches!(state, InstallState::Unfinished { .. }),
            said: state.describe(),
        },
    }
}

fn read_names(paths: &Result<ToolPaths, ToolIssue>) -> NamesRead {
    let paths = match paths {
        Ok(paths) => paths,
        Err(issue) => return NamesRead::NoTool(issue.clone()),
    };
    match packs_answer(paths).and_then(|stdout| {
        parse_packs(&stdout).map_err(ToolFailure::Malformed)
    }) {
        Ok(answer) => NamesRead::Table {
            table: answer.names,
            packs: answer.packs,
            displays: answer.displays,
            warnings: answer.warnings,
        },
        Err(failure) => NamesRead::Failed(failure),
    }
}

/// #524 509y: the root's Lab, `actinglab --json`, as `Lab-救急` (Runtime
/// `contracts/lab-two-entries.md` §4.2: a Lab process the UI starts outside its workbench, the
/// settings page among them), in the root it acts on with no `--root`; an installed run hands the
/// child its own selection.
fn lab_command(paths: &ToolPaths) -> Result<Command, ToolFailure> {
    let mut command = Command::new(&paths.actinglab);
    if let Some(snapshot) = &paths.installation {
        snapshot.apply_to(&mut command).map_err(ToolFailure::NotPrepared)?;
    }
    command.arg("--json").env(INITIATOR_VARIABLE, RESCUE_INITIATOR).current_dir(&paths.root);
    Ok(command)
}

/// `packs`' stdout: the packages the selected configuration binds, read from disk without the
/// Runtime, every role, in the same document the old `actingctl packs` printed (Runtime
/// `contracts/lab-operations.json`, `packs`, at 5a14adc3; its answer is read past the members it
/// adds, `outcome` and `source` among them).
fn packs_answer(paths: &ToolPaths) -> Result<Vec<u8>, ToolFailure> {
    let mut command = lab_command(paths)?;
    command.arg("packs");
    run_tool(command, &paths.actinglab)
}

fn read_watchdog(paths: &Result<ToolPaths, ToolIssue>) -> WatchdogRead {
    let paths = match paths {
        Ok(paths) => paths,
        Err(issue) => return WatchdogRead::NoTool(issue.clone()),
    };
    match watchdog_answer(paths) {
        Ok(report) => WatchdogRead::Report(report),
        Err(failure) => WatchdogRead::Failed(failure),
    }
}

/// `alive`, with no `--wait`: the watchdog's status of the root and whether its Runtime is alive,
/// the same `actingcommand.watchdog.report.v2` `watchdog status` printed, its `outcome` the
/// operation's (`watchdog_alive` while the Runtime is). A report is taken at any exit; a child
/// that exits with a failure and no report refused.
fn watchdog_answer(paths: &ToolPaths) -> Result<WatchdogReport, ToolFailure> {
    let mut command = lab_command(paths)?;
    command.arg("alive");
    let ran = run_child(command, &paths.actinglab)?;
    match parse_watchdog(&ran.stdout) {
        Ok(report) => Ok(WatchdogReport { exit: ran.status.code(), ..report }),
        Err(_) if !ran.status.success() => Err(ran.refused()),
        Err(what) => Err(ToolFailure::Malformed(what)),
    }
}

fn read_entries(paths: &Result<ToolPaths, ToolIssue>) -> EntriesRead {
    let paths = match paths {
        Ok(paths) => paths,
        Err(issue) => return EntriesRead::NoTool(issue.clone()),
    };
    match entries_answer(paths) {
        Ok(entries) => EntriesRead::Read(entries),
        Err(failure) => EntriesRead::Failed(failure),
    }
}

/// `op status` with no operation id: the root's installer state (Runtime
/// `crates/lab-rescue/src/install/status.rs`), of which only `adopted` and `without` are read
/// (`parse_lab_entries`). It exits 0 with its answer; a refusal (an unreadable state among them)
/// is a failure, and the page says it was not read.
fn entries_answer(paths: &ToolPaths) -> Result<LabEntries, ToolFailure> {
    let mut command = lab_command(paths)?;
    command.args(["op", "status"]);
    let stdout = run_tool(command, &paths.actinglab)?;
    parse_lab_entries(&stdout).map_err(ToolFailure::Malformed)
}

/// The child's stdout when it exits 0.
fn run_tool(command: Command, program: &Path) -> Result<Vec<u8>, ToolFailure> {
    let ran = run_child(command, program)?;
    if !ran.status.success() {
        return Err(ran.refused());
    }
    Ok(ran.stdout)
}

/// A child run to its end: how it exited, and what it wrote, as much as is kept.
struct Ran {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl Ran {
    /// It exited with a failure: `{outcome}` on stdout, a developer line on stderr.
    fn refused(&self) -> ToolFailure {
        ToolFailure::Refused {
            exit: self.status.code(),
            stdout: excerpt(&self.stdout),
            stderr: excerpt(&self.stderr),
        }
    }
}

/// The child, run to its end within `TOOL_TIMEOUT`, its stdout within `MAX_STDOUT`.
fn run_child(mut command: Command, program: &Path) -> Result<Ran, ToolFailure> {
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|error| ToolFailure::NotStarted {
        program: program.to_path_buf(),
        error: error.to_string(),
    })?;
    // Read while it runs, so a full pipe can never stall it.
    let drains = drain(child.stdout.take(), MAX_STDOUT)
        .and_then(|stdout| Ok((stdout, drain(child.stderr.take(), MAX_STDERR)?)));
    let (stdout, stderr) = match drains {
        Ok(drains) => drains,
        Err(error) => {
            let reaped = reap(&mut child);
            return Err(ToolFailure::NoThread(format!("{error}; {reaped}")));
        }
    };
    let deadline = Instant::now() + TOOL_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(TOOL_POLL),
            Ok(None) => return Err(ToolFailure::TimedOut { reaped: reap(&mut child) }),
            Err(error) => {
                let error = error.to_string();
                return Err(ToolFailure::Wait { error, reaped: reap(&mut child) });
            }
        }
    };
    let stdout = output_of(&stdout)?;
    let stderr = output_of(&stderr)?;
    if stdout.more {
        return Err(ToolFailure::TooMuchOutput);
    }
    Ok(Ran { status, stdout: stdout.kept, stderr: stderr.kept })
}

/// One pipe's output: what was kept, and whether there was more.
struct Drained {
    kept: Vec<u8>,
    more: bool,
}

/// A thread for one pipe. It reads to the end, so the child never sees a closed pipe;
/// what it keeps is bounded.
fn drain<R: Read + Send + 'static>(
    pipe: Option<R>,
    keep: u64,
) -> io::Result<Receiver<io::Result<Drained>>> {
    let (sender, receiver) = mpsc::channel();
    spawn_worker("acui-tools-pipe", move || {
        if sender.send(read_pipe(pipe, keep)).is_err() {
            report::log(THREAD, "a child's output ended after it was given up on");
        }
    })?;
    Ok(receiver)
}

fn read_pipe<R: Read>(pipe: Option<R>, keep: u64) -> io::Result<Drained> {
    let mut kept = Vec::new();
    let Some(mut pipe) = pipe else {
        return Ok(Drained { kept, more: false });
    };
    pipe.by_ref().take(keep).read_to_end(&mut kept)?;
    let more = io::copy(&mut pipe, &mut io::sink())? > 0;
    Ok(Drained { kept, more })
}

/// A pipe's output once the child is over. Anything else still holding the pipe open
/// is a failure to say, not a wait without end.
fn output_of(pipe: &Receiver<io::Result<Drained>>) -> Result<Drained, ToolFailure> {
    match pipe.recv_timeout(OUTPUT_ENDS) {
        Ok(Ok(drained)) => Ok(drained),
        Ok(Err(error)) => Err(ToolFailure::Output(error.to_string())),
        Err(error) => Err(ToolFailure::Output(error.to_string())),
    }
}

/// Kills and reaps the child; what became of that, for the log.
fn reap(child: &mut Child) -> String {
    match child.kill() {
        Err(error) => format!("kill failed: {error}"),
        Ok(()) => match child.wait() {
            Ok(_) => "killed".to_owned(),
            Err(error) => format!("killed, not reaped: {error}"),
        },
    }
}

/// A child's words for the log: as text, and only so much of them.
fn excerpt(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().chars().take(LOG_EXCERPT).collect()
}
