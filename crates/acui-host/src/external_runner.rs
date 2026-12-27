// SPDX-License-Identifier: GPL-3.0-only
//! What the console's Settings page and the setup wizard share about changing one external runner
//! (External runners E3): which folders a runner's declaration names, and the words of the Lab's
//! rows `external-runner add`, `update` and `remove`. Both read the rows' answers themselves: the
//! console's reader (`acui-source` `runner_change`) is built on its list's types, the wizard's
//! (`acui-wizard` `runners`) reads only what an install needs. The rows are since Runtime 0.12.191;
//! the lines named here are those of Runtime 17677bc6: `contracts/install-cli.md:2640-2749`,
//! "Changing one external runner";
//! `contracts/external-runner-declaration.md`; `contracts/lab-operations.json:4411-4475`.
//!
//! - **The declaration** ([`read_declaration`]): only which folders it names is read, so that a
//!   person picks one for each (`--dir <name>=<path>`): a place is `<folder>:<relative path>`, in
//!   `program`, `files`, `exclude` and `describe.file`, and an argument names a folder in
//!   `{dir:<name>}`, `{dir:<name>:…}` and `{file:<name>:…}`; with one folder alone the name may be
//!   left out (`external-runner-declaration.md:50-58, 98-110`). Whether the declaration is right is
//!   the Lab's to say, with its code and the member at fault.
//! - **Two steps** ([`Step`]): `--plan` writes nothing, runs no program and asks the Runtime no
//!   change, and answers what the entry would be with its digest `entry_sha256`; the change itself
//!   carries that digest back as `--expect` (an add, and an update that changes the entry; a removal
//!   takes none), so that what is registered is what was looked at (`install-cli.md:2656-2681`).
//! - **A candidate** ([`candidate_words`]): with `--config <file>` a row changes that file in place
//!   of the root's own configuration, asks no Runtime and journals nothing, the version before kept
//!   beside it as `<file>.prev-<ms>`: an installer registers a program before the first start
//!   (`install-cli.md:2737-2749`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::text::Said;

/// The three rows (`lab-operations.json:4412, 4435, 4455`).
pub const ADD_ROW: &str = "external-runner add";
pub const UPDATE_ROW: &str = "external-runner update";
pub const REMOVE_ROW: &str = "external-runner remove";

/// The name given the one folder of a declaration whose places name none: with one folder alone the
/// name may be left out, and the Lab takes that folder whatever it is named
/// (`external-runner-declaration.md:52-53`).
pub const ONLY_FOLDER: &str = "folder";
/// The most bytes of a declaration read: a declaration is a small JSON file.
const DECLARATION_BYTES: u64 = 1024 * 1024;

/// Which folders a declaration names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Its identifier and its one-line name, as it writes them, when it does.
    pub id: Option<String>,
    pub label: Option<String>,
    /// The folders its places and its arguments name, in the order they first appear;
    /// [`ONLY_FOLDER`] alone when it writes its places without a folder's name.
    pub folders: Vec<String>,
}

/// Whether `name` has an identifier's form: 1 to 32 bytes of `a-z`, `0-9` and `_`, as a folder's
/// name and a runner's identifier take (`external-runner-declaration.md:38, 52`).
pub fn identifier(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The folders the text of a declaration names: see the module's description. A text that is no
/// JSON object is refused, why; members of another shape are passed over, for the Lab to refuse.
pub fn declaration_of(text: &str) -> Result<Declaration, String> {
    let document: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
    let members = document.as_object().ok_or_else(|| "not a JSON object".to_owned())?;
    let mut folders: Vec<String> = Vec::new();
    let mut unnamed = false;
    let mut name = |found: Option<&str>| match found {
        Some(found) if identifier(found) => {
            if !folders.iter().any(|known| known == found) {
                folders.push(found.to_owned());
            }
        }
        Some(_) => {}
        None => unnamed = true,
    };
    let mut places: Vec<&str> = Vec::new();
    places.extend(members.get("program").and_then(Value::as_str));
    for list in ["files", "exclude"] {
        places.extend(members.get(list).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str));
    }
    places.extend(members.get("describe").and_then(|describe| describe.get("file")).and_then(Value::as_str));
    for place in places {
        name(place.split_once(':').map(|(folder, _)| folder));
    }
    for argument in members.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        let mut rest = argument;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else {
                break;
            };
            let body = &after[..close];
            if let Some(named) = body.strip_prefix("dir:") {
                name(Some(named.split_once(':').map_or(named, |(folder, _)| folder)));
            } else if let Some(named) = body.strip_prefix("file:") {
                name(named.split_once(':').map(|(folder, _)| folder));
            }
            rest = &after[close + 1..];
        }
    }
    if folders.is_empty() && unnamed {
        folders.push(ONLY_FOLDER.to_owned());
    }
    let text_of = |member: &str| members.get(member).and_then(Value::as_str).map(str::to_owned);
    Ok(Declaration { id: text_of("id"), label: text_of("label"), folders })
}

/// The declaration at `path`, read whole (at most [`DECLARATION_BYTES`]), a byte-order mark taken
/// off: which folders it names; why not, when it does not read.
pub fn read_declaration(path: &Path) -> Result<Declaration, Said> {
    let unread = |why: String| Said::new("读不出这份声明", "this declaration cannot be read").with(format!("{}: {why}", path.display()));
    let size = std::fs::metadata(path).map_err(|error| unread(error.to_string()))?.len();
    if size > DECLARATION_BYTES {
        return Err(unread(format!("{size} bytes, more than {DECLARATION_BYTES}")));
    }
    let bytes = std::fs::read(path).map_err(|error| unread(error.to_string()))?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|error| unread(format!("not UTF-8: {error}")))?;
    declaration_of(text).map_err(unread)
}

/// One change of a runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `external-runner add --declaration <file> --dir <name>=<path>… [--id <id>]`: `id` the
    /// identifier to register it by in place of the declaration's own (`install-cli.md:2647-2648`;
    /// `lab-operations.json:4417`), whose form the Lab judges.
    Add { declaration: PathBuf, folders: Vec<(String, PathBuf)>, id: Option<String> },
    /// `external-runner update <runner>`: its files hashed again, or with its declaration and folders
    /// again.
    Update { runner: String, declaration: Option<(PathBuf, Vec<(String, PathBuf)>)> },
    /// `external-runner remove <runner>`.
    Remove { runner: String },
}

/// Which of the two steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// `--plan`.
    Plan,
    /// The change, `--expect` the plan's `entry_sha256` (none for a removal).
    Confirm { expect: Option<String> },
}

/// Refuses a word that cannot be one of the Lab's line: empty, or begun with `-`.
fn word_ok(name: &str, value: &str) -> Result<(), Said> {
    if value.is_empty() || value.starts_with('-') {
        return Err(Said::new(
            format!("{name} 的值「{value}」不能作为 Lab 命令里的一个词（空的，或以 - 开头）"),
            format!("the value \"{value}\" of {name} cannot be a word of the Lab's command line (empty, or beginning with -)"),
        ));
    }
    Ok(())
}

/// `--declaration <file>` and a `--dir <name>=<path>` for each folder, each path as given.
fn declared(words: &mut Vec<OsString>, declaration: &Path, folders: &[(String, PathBuf)]) -> Result<(), Said> {
    word_ok("--declaration", &declaration.to_string_lossy())?;
    words.push("--declaration".into());
    words.push(declaration.as_os_str().to_owned());
    for (name, path) in folders {
        if path.as_os_str().is_empty() {
            return Err(Said::new(format!("文件夹「{name}」还没选"), format!("no folder is chosen for \"{name}\"")));
        }
        word_ok("--dir", name)?;
        let mut given = OsString::from(format!("{name}="));
        given.push(path.as_os_str());
        words.push("--dir".into());
        words.push(given);
    }
    Ok(())
}

/// The Lab's words after `--json` for `change` at `step` (`lab-operations.json:4411-4475`): the row,
/// its runner, the declaration and its folders, an add's `--id` when it has one, then `--plan`, or
/// `--expect <digest>` for an add or an update. A value that cannot be a word, a folder not chosen,
/// and a change without the digest its plan answered are refused: nothing runs.
pub fn change_words(change: &Change, step: &Step) -> Result<Vec<OsString>, Said> {
    words_of(change, step, None)
}

/// [`change_words`] against the candidate configuration `candidate` in place of the root's own:
/// `--config <candidate>` after the change's own words, before `--plan` or `--expect`
/// (`install-cli.md:2737-2749`; `lab-operations.json:4419`).
pub fn candidate_words(change: &Change, step: &Step, candidate: &Path) -> Result<Vec<OsString>, Said> {
    words_of(change, step, Some(candidate))
}

fn words_of(change: &Change, step: &Step, candidate: Option<&Path>) -> Result<Vec<OsString>, Said> {
    let mut words: Vec<OsString> = Vec::new();
    let row = match change {
        Change::Add { .. } => ADD_ROW,
        Change::Update { .. } => UPDATE_ROW,
        Change::Remove { .. } => REMOVE_ROW,
    };
    words.extend(row.split(' ').map(OsString::from));
    match change {
        Change::Add { declaration, folders, id } => {
            declared(&mut words, declaration, folders)?;
            if let Some(id) = id {
                word_ok("--id", id)?;
                words.push("--id".into());
                words.push(id.into());
            }
        }
        Change::Update { runner, declaration } => {
            word_ok("<runner>", runner)?;
            words.push(runner.into());
            if let Some((declaration, folders)) = declaration {
                declared(&mut words, declaration, folders)?;
            }
        }
        Change::Remove { runner } => {
            word_ok("<runner>", runner)?;
            words.push(runner.into());
        }
    }
    if let Some(candidate) = candidate {
        word_ok("--config", &candidate.to_string_lossy())?;
        words.push("--config".into());
        words.push(candidate.as_os_str().to_owned());
    }
    match (step, change) {
        (Step::Plan, _) => words.push("--plan".into()),
        (Step::Confirm { .. }, Change::Remove { .. }) => {}
        (Step::Confirm { expect: Some(expect) }, _) => {
            word_ok("--expect", expect)?;
            words.push("--expect".into());
            words.push(expect.into());
        }
        (Step::Confirm { expect: None }, _) => {
            return Err(Said::new(
                "没有看过要写什么，不能写：先「看一下要写什么」",
                "what it would write was not looked at, so nothing is written: see what it would write first",
            ))
        }
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGINE: &str = "engine_a";
    const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn words(change: &Change, step: &Step) -> Vec<String> {
        change_words(change, step).expect("the words").into_iter().map(|word| word.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn a_declaration_names_its_folders_in_the_order_they_first_appear() {
        // external-runner-declaration.md:15-29, the example, and a fourth folder only an argument names (gate d4).
        let text = r#"{
          "schema_version": "actingcommand.external-runner-declaration.v1",
          "id": "engine_a", "label": "Engine A",
          "program": "host:runner.exe",
          "files": ["adapter:start.txt", "adapter:parts/*.txt", "engine:lib/**/*.bin", "engine:about.json"],
          "exclude": ["engine:lib/samples/**/*"],
          "args": ["--start", "{file:adapter:start.txt}", "--engine", "{dir:engine}", "{dir:data:sub}"],
          "max_ms": 900000, "device_access": "lent",
          "describe": {"file": "engine:about.json", "name": "/name", "version": "/version"}
        }"#;
        assert_eq!(
            declaration_of(text),
            Ok(Declaration {
                id: Some(ENGINE.to_owned()),
                label: Some("Engine A".to_owned()),
                folders: vec!["host".to_owned(), "adapter".to_owned(), "engine".to_owned(), "data".to_owned()],
            })
        );
        // One folder alone, its name left out: one folder asked for, by the console's own name.
        let one = r#"{"id": "engine_a", "program": "runner.exe", "files": ["lib/*.bin"], "args": ["{file:lib/one.bin}"]}"#;
        assert_eq!(declaration_of(one).expect("read").folders, [ONLY_FOLDER]);
        // A name of another form is the Lab's to refuse; no place at all asks for no folder.
        let odd = r#"{"program": "Host Folder:runner.exe", "args": ["{weird}", "{dir:"]}"#;
        assert_eq!(declaration_of(odd).expect("read").folders, Vec::<String>::new());
        assert!(declaration_of("[1, 2]").is_err());
        assert!(declaration_of("no json").is_err());
        assert!(identifier("engine_a") && !identifier("Engine") && !identifier("") && !identifier(&"a".repeat(33)));
    }

    #[test]
    fn the_words_are_the_rows_with_the_plan_or_the_digest_and_nothing_else() {
        let folders = vec![("host".to_owned(), PathBuf::from("/programs/host")), ("engine".to_owned(), PathBuf::from("/programs/engine"))];
        let add = Change::Add { declaration: PathBuf::from("/programs/declaration.json"), folders: folders.clone(), id: None };
        assert_eq!(
            words(&add, &Step::Plan),
            ["external-runner", "add", "--declaration", "/programs/declaration.json", "--dir", "host=/programs/host", "--dir", "engine=/programs/engine", "--plan"]
        );
        assert_eq!(words(&add, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[8..], ["--expect", DIGEST]);
        assert!(change_words(&add, &Step::Confirm { expect: None }).is_err(), "never without the plan's digest");
        // Another identifier: `--id` to the plan and to the change alike, after the folders.
        let named = Change::Add { declaration: PathBuf::from("/programs/declaration.json"), folders: folders.clone(), id: Some("engine_b".to_owned()) };
        assert_eq!(words(&named, &Step::Plan)[8..], ["--id", "engine_b", "--plan"]);
        assert_eq!(words(&named, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[8..], ["--id", "engine_b", "--expect", DIGEST]);
        // Its form is the Lab's to judge; a value the Lab would read as an option or as none runs nothing.
        let odd = Change::Add { declaration: PathBuf::from("/programs/declaration.json"), folders: folders.clone(), id: Some("Engine B".to_owned()) };
        assert_eq!(words(&odd, &Step::Plan)[8..10], ["--id", "Engine B"]);
        for bad in ["--plan", ""] {
            let bad = Change::Add { declaration: PathBuf::from("/programs/declaration.json"), folders: folders.clone(), id: Some(bad.to_owned()) };
            assert!(change_words(&bad, &Step::Plan).is_err());
        }
        let kept = Change::Update { runner: ENGINE.to_owned(), declaration: None };
        assert_eq!(words(&kept, &Step::Plan), ["external-runner", "update", ENGINE, "--plan"]);
        let again = Change::Update { runner: ENGINE.to_owned(), declaration: Some((PathBuf::from("/programs/declaration.json"), folders)) };
        assert_eq!(words(&again, &Step::Plan)[3..5], ["--declaration", "/programs/declaration.json"]);
        let remove = Change::Remove { runner: ENGINE.to_owned() };
        assert_eq!(words(&remove, &Step::Plan), ["external-runner", "remove", ENGINE, "--plan"]);
        assert_eq!(words(&remove, &Step::Confirm { expect: None }), ["external-runner", "remove", ENGINE], "a removal takes no digest");
        // A folder not chosen, a runner read as an option: nothing runs.
        let unchosen = Change::Add { declaration: PathBuf::from("/d.json"), folders: vec![("host".to_owned(), PathBuf::new())], id: None };
        assert!(change_words(&unchosen, &Step::Plan).is_err());
        assert!(change_words(&Change::Remove { runner: "--plan".to_owned() }, &Step::Plan).is_err());
    }

    #[test]
    fn a_candidate_is_named_after_the_change_and_before_the_plan_or_the_digest() {
        let add = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: vec![("host".to_owned(), PathBuf::from("/programs/host"))],
            id: None,
        };
        let candidate = Path::new("/root/actingd.config.json.part");
        let text = |step: &Step| -> Vec<String> {
            candidate_words(&add, step, candidate).expect("the words").into_iter().map(|word| word.to_string_lossy().into_owned()).collect()
        };
        assert_eq!(
            text(&Step::Plan),
            [
                "external-runner", "add", "--declaration", "/programs/declaration.json", "--dir", "host=/programs/host",
                "--config", "/root/actingd.config.json.part", "--plan",
            ]
        );
        assert_eq!(text(&Step::Confirm { expect: Some(DIGEST.to_owned()) })[6..], ["--config", "/root/actingd.config.json.part", "--expect", DIGEST]);
        // Without the option, the words are the root's own row's, as before.
        assert!(!words(&add, &Step::Plan).iter().any(|word| word == "--config"));
        // A candidate the Lab would read as an option runs nothing, nor a change without its digest.
        assert!(candidate_words(&add, &Step::Plan, Path::new("-x")).is_err());
        assert!(candidate_words(&add, &Step::Confirm { expect: None }, candidate).is_err());
    }
}
