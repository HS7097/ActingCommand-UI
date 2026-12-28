// SPDX-License-Identifier: GPL-3.0-only
//! The external runners an install registers (External runners E3): MAA, MaaFramework or any other
//! program an external step of a package runs, each from its declaration and the folders it names,
//! the program placed on this machine by the person (nothing is downloaded), registered into the
//! configuration's candidate by the install set's own Lab, `<root>\tools\actinglab.exe`, between
//! the candidate's step and its check, as the phones' binds are (`devices`). The lines named here
//! are those of Runtime 17677bc6: `contracts/install-cli.md:2640-2749`, "Changing one external
//! runner", `--config <file>` at 2737-2749; `contracts/lab-operations.json:4411-4434`, the row
//! `external-runner add`; `contracts/external-runner-declaration.md`.
//!
//! - **What the Lab can do** ([`ask`]): `actinglab --json help external-runner add` answers the
//!   row of the operation table its build embeds (`command.params`, each parameter by its `name`),
//!   as `devices::ask` asks; a Lab whose row takes [`ADD_PARAMS`] registers into a candidate. The
//!   window passes its page by for a Lab that lacks any, and an install refuses a plan's runners
//!   then, naming what it lacks.
//! - **Two runs for each** ([`plan`], [`add`]): `external-runner add --declaration <file> --dir
//!   <name>=<absolute path>… [--id <id>] --config <candidate> --plan` writes nothing and answers the
//!   entry's digest `entry_sha256`; the same with `--expect <digest>` in place of `--plan` writes the
//!   candidate, the version before kept beside it as `<candidate>.prev-<ms>` (`backup`). With
//!   `--config` no Runtime is asked, no operation journalled and no lock taken
//!   (`install-cli.md:2737-2749`): the root has no configuration of its own yet, and its state root
//!   no owner. The words are the console's (`acui_host::external_runner`).
//! - **What is read** ([`read_plan`], [`judge_add`]): the plan's runner, digest, label, files and
//!   what a link led out of its folder (`outside`); the change's `backup`; a refusal in a person's
//!   words by its `install_refusal`, its values after them. The console reads the same answers more
//!   fully (`acui-source` `runner_change::read_change`), on its list's types; the wizard keeps this
//!   small reader of its own, of what an install needs.
//! - **What leads out of a folder** is not registered here: the console asks a person to say they
//!   read it before the change (`outside`, `external-runner-declaration.md:61-66`), and an install
//!   has no one to ask, so the step stops, naming it, before anything is written.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::child::{outcome_of, outcome_text, NoOutput, OnHeld, OnTimeout};
use crate::devices;
use crate::plan::PlanRunner;
use crate::runtime::{self, Answer};
use crate::text::Said;

pub use acui_host::external_runner::{candidate_words, read_declaration, Change, Declaration, Step, ADD_ROW, ONLY_FOLDER};

/// What `external-runner add` must take to register into a candidate after a plan.
pub const ADD_PARAMS: [&str; 5] = ["declaration", "dir", "plan", "expect", "config"];
/// A plan reads the declaration's folders and hashes every file, and writes nothing: ended at this.
pub const PLAN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// The change hashes them again and writes the candidate: never ended.
pub const ADD_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Both answers' success.
pub const DONE: &str = "install_command_done";

/// Each of [`ADD_PARAMS`] not among `given` (the names `help external-runner add` answered), each
/// named with its row; a row that answered no parameters (`None`) lacks them all.
pub fn missing_params(given: Option<&[String]>) -> Vec<String> {
    ADD_PARAMS
        .iter()
        .filter(|name| !given.is_some_and(|given| given.iter().any(|have| have.as_str() == **name)))
        .map(|name| format!("{ADD_ROW} {name}"))
        .collect()
}

/// What [`ask`] found: what the Lab lacks (empty: it registers as the install needs), and its
/// answer, for the log.
#[derive(Debug, Clone)]
pub struct Asked {
    pub missing: Vec<String>,
    pub answer: Answer,
}

/// The root's Lab asked for its row `external-runner add` (see the module's description). An answer
/// that is no success, or names no parameters of that row (a Lab without it answers another entry
/// or a refusal), counts as a row that takes none.
pub fn ask(root: &Path) -> Result<Asked, Said> {
    let words: Vec<OsString> = std::iter::once("help").chain(ADD_ROW.split(' ')).map(OsString::from).collect();
    let answer = runtime::lab(root, &words, devices::HELP_TIMEOUT, OnTimeout::End)?;
    let names = if answer.ok() { answer.line.as_ref().and_then(|line| devices::param_names(line, ADD_ROW)) } else { None };
    Ok(Asked { missing: missing_params(names.as_deref()), answer })
}

/// The change a plan's runner asks: an add from its declaration and its folders, by its identifier
/// when it gives one.
pub fn change_of(runner: &PlanRunner) -> Change {
    Change::Add {
        declaration: PathBuf::from(&runner.declaration),
        folders: runner.folders.iter().map(|folder| (folder.name.clone(), PathBuf::from(&folder.path))).collect(),
        id: runner.id.clone(),
        attach: None,
    }
}

/// A name for `runner` in a person's sentence: its identifier when it gives one, else its
/// declaration's file name, else the declaration as written.
pub fn runner_name(runner: &PlanRunner) -> String {
    runner.id.clone().unwrap_or_else(|| {
        crate::winpath::last_segment(&runner.declaration).unwrap_or(&runner.declaration).to_owned()
    })
}

/// `actinglab --json external-runner add … --config <candidate> --plan`: writes nothing, so it is
/// ended at its bound.
pub fn plan(root: &Path, change: &Change, candidate: &Path) -> Result<Answer, Said> {
    let words = candidate_words(change, &Step::Plan, candidate)?;
    runtime::lab(root, &words, PLAN_TIMEOUT, OnTimeout::End)
}

/// `actinglab --json external-runner add … --config <candidate> --expect <digest>`: it writes the
/// candidate, so a change past its time is left running, and says so
/// ([`NoOutput::left_running`]).
pub fn add(root: &Path, change: &Change, expect: &str, candidate: &Path) -> Result<Answer, NoOutput> {
    let words = candidate_words(change, &Step::Confirm { expect: Some(expect.to_owned()) }, candidate)?;
    runtime::lab_or_left(root, &words, ADD_TIMEOUT, OnTimeout::Leave, OnHeld::Fail)
}

/// What a plan says of the entry an add would register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The identifier it would be registered by.
    pub runner: String,
    /// The entry's digest, which the change carries back (`--expect`).
    pub entry_sha256: String,
    pub label: Option<String>,
    /// How many files it registers, the program not counted.
    pub files: u64,
    /// What a link led out of its folder, each `<item> <place> → <path>`.
    pub outside: Vec<String>,
}

fn exit_text(code: Option<i32>) -> String {
    format!("exit {}", code.map_or_else(|| "(none)".to_owned(), |code| code.to_string()))
}

fn lacks(member: &str, line: &Value) -> Said {
    Said::new(format!("Lab 的答复缺 {member}，或不是它该有的样子"), format!("the Lab's answer lacks {member}, or it is not of its shape"))
        .with(outcome_text(&line["outcome"]))
}

/// A refusal of the plan or of the change in a person's words, by its `install_refusal` (else its
/// top code), then its exit code and outcome with every value and link: the path, the member at
/// fault, the counts, the digests ([`outcome_text`]).
fn refused(code: Option<i32>, line: &Value) -> Said {
    let outcome = &line["outcome"];
    let reason = outcome.pointer("/values/install_refusal").and_then(Value::as_str).or_else(|| outcome["code"].as_str());
    let said = match reason {
        Some("runner_exists") => Said::new(
            "设置里已经登记了一个同名的外部程序",
            "the configuration registers an external runner of that identifier already",
        ),
        Some("runner_declaration_invalid") => Said::new(
            "声明文件读不出，或者不是外部程序声明的格式",
            "the declaration does not read, or is not of an external runner's declaration's format",
        ),
        Some("runner_file_unmatched") => Said::new(
            "声明写到的程序、文件或文件夹，在选的文件夹里找不到",
            "a program, file or folder the declaration names is not in the folders chosen",
        ),
        Some("runner_files_too_many") => Said::new("声明列出的文件超过 512 个", "the declaration lists more than 512 files"),
        Some("runner_entry_changed") => Said::new(
            "看过要登记什么之后、登记之前，外部程序的文件变了",
            "the external runner's files changed between the look at what would be registered and the registration",
        ),
        Some("config_unreadable") => Said::new("配置候选读不出", "the configuration candidate cannot be read"),
        Some("actingctl_usage_invalid") => Said::new(
            "Lab 不接受这行命令（比如声明用到的文件夹没给，或者给了它没用到的）",
            "the Lab does not take the command line (a folder the declaration uses not given, or one given that it does not use)",
        ),
        _ => Said::new("Lab 拒绝登记这个外部程序", "the Lab refused to register the external runner"),
    };
    said.with(format!("{}; {}", exit_text(code), outcome_text(outcome)))
}

/// `--plan`'s answer read: exit 0, `install_command_done`, `plan` true and `unchanged` false (an
/// add always changes the entry), with its `runner`, `entry_sha256` and `files`; else why not, a
/// refusal in a person's words ([`refused`]).
pub fn read_plan(code: Option<i32>, line: Option<&Value>) -> Result<Planned, Said> {
    let Some(line) = line else {
        return Err(Said::new("外部程序的预演没有答复结果行", "the external runner's plan has no result line").with(exit_text(code)));
    };
    if code != Some(0) || outcome_of(line).code.as_deref() != Some(DONE) {
        return Err(refused(code, line));
    }
    if line["plan"].as_bool() != Some(true) {
        return Err(lacks("plan", line));
    }
    if line["unchanged"].as_bool() != Some(false) {
        return Err(Said::new("预演说这次登记什么都不会改", "the plan says the registration would change nothing").with(outcome_text(&line["outcome"])));
    }
    let text = |member: &str| line[member].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    let runner = text("runner").ok_or_else(|| lacks("runner", line))?;
    let entry_sha256 = text("entry_sha256").ok_or_else(|| lacks("entry_sha256", line))?;
    let files = line["files"].as_u64().ok_or_else(|| lacks("files", line))?;
    let outside = match &line["outside"] {
        Value::Null => Vec::new(),
        Value::Array(rows) => rows
            .iter()
            .map(|row| match (row["item"].as_str(), row["place"].as_str(), row["path"].as_str()) {
                (Some(item), Some(place), Some(path)) => Ok(format!("{item} {place} → {path}")),
                _ => Err(lacks("outside", line)),
            })
            .collect::<Result<Vec<String>, Said>>()?,
        _ => return Err(lacks("outside", line)),
    };
    Ok(Planned { runner, entry_sha256, label: text("label"), files, outside })
}

/// What the change wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub runner: String,
    /// Where the candidate as it was before is kept (`<candidate>.prev-<ms>`).
    pub backup: String,
}

/// The change's answer judged: exit 0, `install_command_done`, no plan, the entry registered the one
/// the plan answered (`expected`, its `entry_sha256`), and where the candidate before is kept
/// (`backup`); else why not, a refusal in a person's words ([`refused`]).
pub fn judge_add(code: Option<i32>, line: Option<&Value>, expected: &str) -> Result<Added, Said> {
    let Some(line) = line else {
        return Err(Said::new("外部程序的登记没有答复结果行", "the external runner's registration has no result line").with(exit_text(code)));
    };
    if code != Some(0) || outcome_of(line).code.as_deref() != Some(DONE) {
        return Err(refused(code, line));
    }
    if line["plan"].as_bool() == Some(true) || line["unchanged"].as_bool() == Some(true) {
        return Err(Said::new("登记答复了成功，却什么都没写", "the registration answered success, yet wrote nothing").with(outcome_text(&line["outcome"])));
    }
    let runner = line["runner"].as_str().filter(|runner| !runner.is_empty()).ok_or_else(|| lacks("runner", line))?;
    let written = line["entry_sha256"].as_str().ok_or_else(|| lacks("entry_sha256", line))?;
    if written != expected {
        return Err(Said::new("登记下的不是预演看过的那一份", "what was registered is not what the plan looked at")
            .with(format!("{runner}: expected {expected}, registered {written}")));
    }
    let backup = line["backup"].as_str().filter(|backup| !backup.is_empty()).ok_or_else(|| lacks("backup", line))?;
    Ok(Added { runner: runner.to_owned(), backup: backup.to_owned() })
}

/// Whether the configuration `document` registers `runner` (`external_runners` is an object keyed by
/// identifier, Runtime `contracts/runtime-config.md`, "External runners").
pub fn registered(document: &Value, runner: &str) -> bool {
    document["external_runners"].get(runner).is_some_and(Value::is_object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanFolder;
    use serde_json::json;

    // The answers are of the shapes Runtime 17677bc6 writes for a candidate
    // (`crates/lab-rescue/src/install/runner_edit.rs`, `against_candidate`), with a neutral runner
    // and paths of no one's machine.

    const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    /// A `help <row>` answer for the row `row` with the parameters `names` (as `devices`' tests).
    fn help(row: &str, names: &[&str]) -> Value {
        let params: Vec<Value> = names.iter().map(|name| json!({"name": name, "form": "option"})).collect();
        json!({"command": {"name": row, "params": params}, "outcome": {"code": "x", "category": "success"}})
    }

    fn done(more: Value) -> Value {
        let mut values = json!({"operation": "install_external_runner_add", "external_runner": "engine_a", "path": "X:\\Root\\actingd.config.json.part"});
        for (name, value) in more.as_object().expect("an object") {
            values[name.as_str()] = value.clone();
        }
        json!({"schema_version": "actingcommand.outcome.v1", "code": DONE, "category": "success", "values": values})
    }

    fn planned() -> Value {
        json!({
            "action": "add", "runner": "engine_a", "entry_sha256": DIGEST,
            "program": "X:\\Programs\\host\\runner.exe", "program_sha256_written": true,
            "args": [], "files": 4, "files_sha256_written": 4, "bytes": 1234, "file_list": "listed",
            "device_access": "lent", "max_ms": 900_000, "label": "Engine A", "declared_id": "engine_a",
            "matched": {"files": [{"item": "engine:lib/**/*.bin", "count": 3}], "exclude": []},
            "also_takes_effect": null, "plan": true, "unchanged": false,
            "config": {"path": "X:\\Root\\actingd.config.json.part", "sha256": OTHER, "in_effect": "not_applicable"},
            "outcome": done(json!({"installation_changed": false}))
        })
    }

    fn added() -> Value {
        let mut line = planned();
        let members = line.as_object_mut().expect("an answer");
        members.remove("plan");
        members.remove("unchanged");
        members.insert("backup".to_owned(), json!("X:\\Root\\actingd.config.json.part.prev-1"));
        members.insert("outcome".to_owned(), done(json!({"installation_changed": true})));
        line
    }

    #[test]
    fn a_lab_registers_into_a_candidate_only_with_every_parameter() {
        // The row of Runtime 17677bc6 (`contracts/lab-operations.json:4412-4434`).
        let row = help(ADD_ROW, &["declaration", "dir", "id", "plan", "expect", "config"]);
        assert!(missing_params(devices::param_names(&row, ADD_ROW).as_deref()).is_empty());
        // One missing is named with its row; a row that answered nothing lacks them all, and so does
        // an answer for another entry (a Lab without the row answers the group for those words).
        let older = help(ADD_ROW, &["declaration", "dir", "id", "plan", "expect"]);
        assert_eq!(missing_params(devices::param_names(&older, ADD_ROW).as_deref()), ["external-runner add config"]);
        assert_eq!(missing_params(None).len(), ADD_PARAMS.len());
        assert_eq!(devices::param_names(&help("external-runner", &["config"]), ADD_ROW), None);
    }

    #[test]
    fn a_runner_of_the_plan_is_an_add_by_its_declaration_and_folders() {
        let runner = PlanRunner {
            declaration: r"X:\Programs\runner.json".to_owned(),
            folders: vec![PlanFolder { name: "host".to_owned(), path: r"X:\Programs\host".to_owned() }],
            id: None,
        };
        assert_eq!(
            change_of(&runner),
            Change::Add {
                declaration: PathBuf::from(r"X:\Programs\runner.json"),
                folders: vec![("host".to_owned(), PathBuf::from(r"X:\Programs\host"))],
                id: None,
                attach: None,
            }
        );
        assert_eq!(runner_name(&runner), "runner.json");
        let named = PlanRunner { id: Some("engine_b".to_owned()), ..runner };
        assert_eq!(runner_name(&named), "engine_b");
        // The words against the candidate, as the step runs them.
        let words: Vec<String> = candidate_words(&change_of(&named), &Step::Plan, Path::new(r"X:\Root\actingd.config.json.part"))
            .expect("the words")
            .into_iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            words,
            [
                "external-runner", "add", "--declaration", r"X:\Programs\runner.json", "--dir", r"host=X:\Programs\host",
                "--id", "engine_b", "--config", r"X:\Root\actingd.config.json.part", "--plan",
            ]
        );
    }

    #[test]
    fn a_plan_names_the_runner_its_digest_and_what_leads_out_of_a_folder() {
        let read = read_plan(Some(0), Some(&planned())).expect("a plan");
        assert_eq!(
            read,
            Planned { runner: "engine_a".to_owned(), entry_sha256: DIGEST.to_owned(), label: Some("Engine A".to_owned()), files: 4, outside: Vec::new() }
        );
        let mut linked = planned();
        linked["outside"] = json!([{"item": "/files/2", "place": "engine:linked/extra.bin", "path": "X:\\Elsewhere\\extra.bin"}]);
        assert_eq!(read_plan(Some(0), Some(&linked)).expect("a plan").outside, [r"/files/2 engine:linked/extra.bin → X:\Elsewhere\extra.bin"]);
        // A plan that would change nothing, one without its digest, a change's answer: none is a plan.
        let mut unchanged = planned();
        unchanged["unchanged"] = json!(true);
        assert!(read_plan(Some(0), Some(&unchanged)).is_err());
        let mut lacking = planned();
        lacking.as_object_mut().expect("an answer").remove("entry_sha256");
        assert!(read_plan(Some(0), Some(&lacking)).unwrap_err().en.contains("entry_sha256"));
        assert!(read_plan(Some(0), Some(&added())).is_err());
        assert!(read_plan(Some(0), None).is_err());
        // Success with an exit that does not go with it.
        assert!(read_plan(Some(1), Some(&planned())).is_err());
    }

    #[test]
    fn a_refusal_is_said_by_its_code_with_the_values_that_say_where() {
        let refused = |refusal: &str, values: Value| {
            let mut all = json!({"operation": "install_external_runner_add", "install_refusal": refusal});
            for (name, value) in values.as_object().expect("an object") {
                all[name.as_str()] = value.clone();
            }
            json!({"outcome": {"code": "install_command_refused", "category": "error", "values": all}})
        };
        let unmatched = read_plan(Some(1), Some(&refused("runner_file_unmatched", json!({"path": "X:\\Programs\\host\\gone.exe", "json_pointer": "/program"})))).unwrap_err();
        assert!(unmatched.en.starts_with("a program, file or folder the declaration names is not in the folders chosen"), "{unmatched}");
        assert!(unmatched.en.contains("gone.exe") && unmatched.en.contains("/program") && unmatched.en.contains("exit 1"), "{unmatched}");
        let exists = judge_add(Some(1), Some(&refused("runner_exists", json!({"external_runner": "engine_a"}))), DIGEST).unwrap_err();
        assert!(exists.zh.starts_with("设置里已经登记了一个同名的外部程序") && exists.en.contains("runner_exists"), "{exists}");
        let changed = judge_add(Some(1), Some(&refused("runner_entry_changed", json!({"expected_sha256": DIGEST, "actual_sha256": OTHER}))), DIGEST).unwrap_err();
        assert!(changed.en.contains("changed between") && changed.en.contains(OTHER), "{changed}");
        // A line the Lab could not use, and a code a later Lab adds: said as they are.
        let usage = json!({"outcome": {"code": "actingctl_usage_invalid", "category": "error", "values": {"argument": "--dir data", "argument_problem": "required"}}});
        assert!(read_plan(Some(1), Some(&usage)).unwrap_err().en.contains("--dir data"));
        let later = read_plan(Some(1), Some(&refused("a_later_refusal", json!({})))).unwrap_err();
        assert!(later.en.starts_with("the Lab refused to register") && later.en.contains("a_later_refusal"), "{later}");
    }

    #[test]
    fn a_registration_counts_only_as_the_entry_the_plan_looked_at_with_its_backup() {
        assert_eq!(
            judge_add(Some(0), Some(&added()), DIGEST),
            Ok(Added { runner: "engine_a".to_owned(), backup: r"X:\Root\actingd.config.json.part.prev-1".to_owned() })
        );
        // Another entry than the plan's, no backup, a plan's answer, no line, an exit that does not go with it.
        assert!(judge_add(Some(0), Some(&added()), OTHER).unwrap_err().en.contains("not what the plan looked at"));
        let mut unkept = added();
        unkept.as_object_mut().expect("an answer").remove("backup");
        assert!(judge_add(Some(0), Some(&unkept), DIGEST).unwrap_err().en.contains("backup"));
        assert!(judge_add(Some(0), Some(&planned()), DIGEST).is_err());
        assert!(judge_add(Some(0), None, DIGEST).is_err());
        assert!(judge_add(Some(2), Some(&added()), DIGEST).is_err());
    }

    #[test]
    fn a_candidate_registers_a_runner_by_its_identifier() {
        let document = json!({"external_runners": {"engine_a": {"program": "X:\\Programs\\host\\runner.exe"}}});
        assert!(registered(&document, "engine_a"));
        assert!(!registered(&document, "engine_b"));
        assert!(!registered(&json!({}), "engine_a"));
        assert!(!registered(&json!({"external_runners": {"engine_a": true}}), "engine_a"));
    }
}
