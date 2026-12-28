// SPDX-License-Identifier: GPL-3.0-only
//! The root's own Lab, `<root>\tools\actinglab.exe --json <words…>`, run as `Lab-救急` (Runtime
//! `contracts/lab-two-entries.md`, §4.2: "a Lab process the UI starts outside its workbench: the
//! launcher, acsetup, the settings page"), and any one program's answer: one JSON line on stdout,
//! read past members it does not know, exit 0 for success, info or warning, 1 for an error and
//! 2 for a fatal outcome (`crates/lab-ops/src/cli_line.rs`). The wizard's steps and the console's
//! instance add both run through here.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::child::{self, json_line, outcome_of, outcome_text, OnHeld, OnTimeout, Spec};
use crate::key_salt::KeySalt;
use crate::text::Said;

pub const ACTINGLAB_EXE: &str = "actinglab.exe";
pub const INITIATOR_VARIABLE: &str = "ACTINGCOMMAND_INITIATOR";
pub const RESCUE_INITIATOR: &str = "Lab-救急";

/// One program's answer.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The command line as the log shows it ([`Spec::text`]: a secret argument written
    /// `<redacted>`; the run's key salt is no argument at all, [`lab_salted`]).
    pub command: String,
    pub code: Option<i32>,
    pub line: Option<Value>,
    pub outcome: child::Outcome,
    /// Both streams as [`child::run`] hands them over: a secret argument or variable the
    /// program repeated is written `<redacted>` there too, so neither [`Answer::reason`] nor
    /// [`Answer::log_stdout`] carries one.
    pub stdout: String,
    pub stderr: String,
    /// The program had exited, but another process still held its output pipes, so both streams
    /// are what was read by then ([`child::Output::held`]; only for a call made with
    /// [`OnHeld::Take`], whose caller checks the result line is whole).
    pub held: bool,
}

impl Answer {
    /// Exit 0: success, info or warning.
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// What it answered, for a person: its exit code, its outcome with every link, its stderr.
    pub fn reason(&self) -> String {
        let mut parts = vec![format!(
            "exit {}",
            self.code.map_or_else(|| "(none)".to_owned(), |code| code.to_string())
        )];
        match &self.line {
            Some(line) => {
                parts.push(outcome_text(&line["outcome"]));
                if let Some(message) = line["message"].as_str() {
                    parts.push(message.to_owned());
                }
            }
            None if !self.stdout.trim().is_empty() => parts.push(child::clipped(&self.stdout, 1500)),
            None => {}
        }
        if !self.stderr.trim().is_empty() {
            parts.push(child::clipped(&self.stderr, 1500));
        }
        child::clipped(&parts.join(" | "), 4000)
    }

    /// The answer's whole stdout as it came (up to 64 Ki characters), for the install log only,
    /// so that whoever reads the log afterwards has every post-start row and `failed_checks` of
    /// a refusal and not only its count; `None` when it wrote nothing. The window shows
    /// [`Answer::reason`].
    pub fn log_stdout(&self) -> Option<String> {
        (!self.stdout.trim().is_empty()).then(|| child::clipped(&self.stdout, 65536))
    }

    /// The line's member `name`.
    pub fn member(&self, name: &str) -> Option<&Value> {
        self.line.as_ref()?.get(name)
    }
}

/// `spec` run to its answer within `timeout`, a program left running past it dealt with as
/// `on_timeout` says.
pub fn answer(spec: &Spec, timeout: Duration, on_timeout: OnTimeout) -> Result<Answer, Said> {
    answer_or_left(spec, timeout, on_timeout, OnHeld::Fail).map_err(|failed| failed.reason)
}

/// [`answer`], telling a program left running past its time from every other failure, its
/// output pipes still held after it exited dealt with as `on_held` says ([`child::run_or_left`]).
pub fn answer_or_left(
    spec: &Spec,
    timeout: Duration,
    on_timeout: OnTimeout,
    on_held: OnHeld,
) -> Result<Answer, child::NoOutput> {
    let output = child::run_or_left(spec, timeout, on_timeout, on_held)?;
    let stdout = output.stdout_text();
    let line = json_line(&stdout);
    let outcome = line.as_ref().map(outcome_of).unwrap_or_default();
    Ok(Answer {
        command: spec.text(),
        code: output.code,
        line,
        outcome,
        stdout,
        stderr: output.stderr_text(),
        held: output.held,
    })
}

/// `<root>\tools\actinglab.exe`.
pub fn actinglab(root: &Path) -> PathBuf {
    root.join("tools").join(ACTINGLAB_EXE)
}

/// `<root>\tools\actinglab.exe --json <words…>`, as `Lab-救急`, in the root.
fn lab_spec(root: &Path, words: &[OsString]) -> Spec {
    let mut spec = Spec::new(&actinglab(root))
        .arg("--json")
        .env(INITIATOR_VARIABLE, RESCUE_INITIATOR)
        .cwd(root);
    for word in words {
        spec = spec.arg(word.clone());
    }
    spec
}

/// `<root>\tools\actinglab.exe --json <words…>`, as `Lab-救急`, in the root.
pub fn lab(root: &Path, words: &[OsString], timeout: Duration, on_timeout: OnTimeout) -> Result<Answer, Said> {
    answer(&lab_spec(root, words), timeout, on_timeout)
}

/// [`lab`], telling a Lab left running past its time from every other failure
/// ([`child::NoOutput::left_running`]), its output pipes still held after it exited dealt with as
/// `on_held` says ([`Answer::held`]).
pub fn lab_or_left(
    root: &Path,
    words: &[OsString],
    timeout: Duration,
    on_timeout: OnTimeout,
    on_held: OnHeld,
) -> Result<Answer, child::NoOutput> {
    answer_or_left(&lab_spec(root, words), timeout, on_timeout, on_held)
}

/// [`lab`] with the run's key salt as the Lab's variable `variable` and nowhere else
/// ([`KeySalt::pass_in_env`]): `words` name the variable (`--key-salt-env <variable>`), so the
/// command line [`Answer::command`] carries into the log holds no salt. A Lab left running past
/// its time is told from every other failure ([`child::NoOutput::left_running`]); its output
/// pipes still held after it exited are dealt with as `on_held` says ([`Answer::held`]).
pub fn lab_salted(
    root: &Path,
    words: &[OsString],
    salt: &KeySalt,
    variable: &str,
    timeout: Duration,
    on_timeout: OnTimeout,
    on_held: OnHeld,
) -> Result<Answer, child::NoOutput> {
    answer_or_left(&salt.pass_in_env(lab_spec(root, words), variable), timeout, on_timeout, on_held)
}

/// Each of `list` as a command-line word.
pub fn words(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}
