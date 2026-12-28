// SPDX-License-Identifier: GPL-3.0-only
//! What the console's Settings page and the setup wizard share about external runners: which
//! folders a runner's declaration names, and the words of the Lab's rows that look at a program's
//! folder, place a host in the root, and change one runner. Both read the rows' answers themselves:
//! the console's reader (`acui-source` `runner_change`) is built on its list's types, the wizard's
//! (`acui-wizard` `runners`) reads only what an install needs. The lines named here are those of
//! Runtime b550c845 (0.12.199): `contracts/install-cli.md:2817-2854`, "Knowing a program by its
//! folder"; `2855-2896`, "The hosts placed in the root"; `2897-3089`, "Changing one external
//! runner" (`--config <file>` at 3074-3089); `contracts/lab-operations.json:4497-4545` (the rows
//! `external-runner inspect` and `add`) and `4591-4630` (`host place`, `host list`);
//! `contracts/external-runner-declaration.md`.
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
//!   takes none), so that what is registered is what was looked at (`install-cli.md:2982-3006`).
//! - **Attached to an application** (External runners L1, since 0.12.194; [`Attach`]): an add names
//!   the application (`--instance <alias>`) and the program's own folder (`--home <folder>`), the
//!   copy that application gets; one copy serves one application (`install-cli.md:2905-2955`).
//! - **From the program's folder alone** (External runners L2 and L3, since 0.12.196 and 0.12.198;
//!   [`attach_words`], [`inspect_words`]): with a host placed in the root, or a declaration beside the
//!   program, an add and an inspect need nothing but the application and the folder
//!   (`install-cli.md:2956-2967`); [`host_place_words`] places a host from its attachment, a zip and
//!   the `SHA256SUMS` that lists it (`install-cli.md:2855-2896`).
//! - **A candidate**: with `--config <file>` a row reads or changes that file in place of the root's
//!   own configuration, asks no Runtime and journals nothing, the version before kept beside it as
//!   `<file>.prev-<ms>`: an installer registers a program before the first start
//!   (`install-cli.md:3074-3089`). `host place` takes no `--config`: it places into the root the Lab
//!   runs from (`lab-operations.json:4591-4610`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::text::Said;

/// The rows that change one runner (`lab-operations.json:4520, 4546, 4566`).
pub const ADD_ROW: &str = "external-runner add";
pub const UPDATE_ROW: &str = "external-runner update";
pub const REMOVE_ROW: &str = "external-runner remove";
/// External runners L2: which program is in a folder (`lab-operations.json:4497`).
pub const INSPECT_ROW: &str = "external-runner inspect";
/// External runners L3: one version of a host placed in the root (`lab-operations.json:4591`).
pub const HOST_PLACE_ROW: &str = "external-runner host place";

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

/// External runners L1: the application an added runner is attached to, by its alias, and the
/// program's own folder, the copy that application gets (`--instance`, `--home`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attach {
    pub instance: String,
    pub home: PathBuf,
}

/// One change of a runner, as the console asks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `external-runner add [--instance <alias> --home <folder>] --declaration <file> --dir
    /// <name>=<path>… [--id <id>]`: `id` the identifier to register it by in place of the
    /// declaration's own (`lab-operations.json:4520-4545`), whose form the Lab judges; `attach` the
    /// application and the folder, which a Lab of `actingd-config` 71 on needs and one before it
    /// refuses.
    Add { declaration: PathBuf, folders: Vec<(String, PathBuf)>, id: Option<String>, attach: Option<Attach> },
    /// `external-runner update <runner> [--instance <alias>] [--home <folder>]`: with its declaration
    /// and folders again; L1: given to another application (`instance`), its program followed to
    /// another folder (`home`), what is not given staying.
    Update {
        runner: String,
        declaration: Option<(PathBuf, Vec<(String, PathBuf)>)>,
        instance: Option<String>,
        home: Option<PathBuf>,
    },
    /// `external-runner remove <runner>`: L1, the entry and the application it is attached to go
    /// together.
    Remove { runner: String },
    /// External runners L2 (since 0.12.196): `external-runner add --instance <alias> --home
    /// <folder>`, the program's own folder alone, as the console's add panel asks it. The
    /// declaration is the Lab's to find, as `external-runner inspect` of the same words found it
    /// (`install-cli.md:2956-2963`); the same words as [`attach_words`] without a candidate.
    AddFromHome { attach: Attach },
}

impl Change {
    /// L1: the runner `runner`, attached to none, given to the application `alias`, its program in
    /// the folder `folder` (spaces before and after taken off; empty: the one the entry has,
    /// `registered`). The folder is named whenever the entry has none or another, since an entry
    /// attached to none takes both at once (`install-cli.md:2941-2944`); `None` when neither names
    /// one.
    pub fn attach(runner: &str, alias: &str, registered: Option<&str>, folder: &str) -> Option<Self> {
        let folder = folder.trim();
        let home = match (registered, folder) {
            (None, "") => return None,
            (Some(_), "") => None,
            (Some(registered), folder) if registered == folder => None,
            (_, folder) => Some(PathBuf::from(folder)),
        };
        Some(Self::Update { runner: runner.to_owned(), declaration: None, instance: Some(alias.to_owned()), home })
    }

    /// L1: the program of `runner` followed to the folder `folder` (spaces before and after taken
    /// off), its application and files as registered; `None` for no folder.
    pub fn moved(runner: &str, folder: &str) -> Option<Self> {
        let folder = folder.trim();
        (!folder.is_empty()).then(|| Self::Update {
            runner: runner.to_owned(),
            declaration: None,
            instance: None,
            home: Some(PathBuf::from(folder)),
        })
    }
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
pub fn word_ok(name: &str, value: &str) -> Result<(), Said> {
    if value.is_empty() || value.starts_with('-') {
        return Err(Said::new(
            format!("{name} 的值「{value}」不能作为 Lab 命令里的一个词（空的，或以 - 开头）"),
            format!("the value \"{value}\" of {name} cannot be a word of the Lab's command line (empty, or beginning with -)"),
        ));
    }
    Ok(())
}

/// `<option> <path>`, the path as given.
fn path_option(words: &mut Vec<OsString>, option: &str, path: &Path) -> Result<(), Said> {
    word_ok(option, &path.to_string_lossy())?;
    words.push(option.into());
    words.push(path.as_os_str().to_owned());
    Ok(())
}

/// `--declaration <file>` and a `--dir <name>=<path>` for each folder, each path as given.
fn declared(words: &mut Vec<OsString>, declaration: &Path, folders: &[(String, PathBuf)]) -> Result<(), Said> {
    path_option(words, "--declaration", declaration)?;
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

/// L1: `--instance <alias>` and `--home <folder>`, each when given, the folder as given.
fn placed(words: &mut Vec<OsString>, instance: Option<&str>, home: Option<&Path>) -> Result<(), Said> {
    if let Some(instance) = instance {
        word_ok("--instance", instance)?;
        words.push("--instance".into());
        words.push(instance.into());
    }
    if let Some(home) = home {
        path_option(words, "--home", home)?;
    }
    Ok(())
}

/// `--plan`, or `--expect <digest>`; a change without the digest its plan answered is refused.
/// `digest` false: a removal, which takes none.
fn stepped(words: &mut Vec<OsString>, step: &Step, digest: bool) -> Result<(), Said> {
    match step {
        Step::Plan => words.push("--plan".into()),
        Step::Confirm { .. } if !digest => {}
        Step::Confirm { expect: Some(expect) } => {
            word_ok("--expect", expect)?;
            words.push("--expect".into());
            words.push(expect.into());
        }
        Step::Confirm { expect: None } => {
            return Err(Said::new(
                "没有看过要写什么，不能写：先「看一下要写什么」",
                "what it would write was not looked at, so nothing is written: see what it would write first",
            ))
        }
    }
    Ok(())
}

/// The Lab's words after `--json` for `change` at `step` (`lab-operations.json:4520-4590`): the row,
/// its runner, L1's `--instance` and `--home` when given, the declaration and its folders, an add's
/// `--id` when it has one, then `--plan`, or `--expect <digest>` for an add or an update. A value
/// that cannot be a word, a folder not chosen, and a change without the digest its plan answered are
/// refused: nothing runs.
pub fn change_words(change: &Change, step: &Step) -> Result<Vec<OsString>, Said> {
    let mut words: Vec<OsString> = Vec::new();
    let row = match change {
        Change::Add { .. } | Change::AddFromHome { .. } => ADD_ROW,
        Change::Update { .. } => UPDATE_ROW,
        Change::Remove { .. } => REMOVE_ROW,
    };
    words.extend(row.split(' ').map(OsString::from));
    match change {
        Change::Add { declaration, folders, id, attach } => {
            if let Some(Attach { instance, home }) = attach {
                placed(&mut words, Some(instance.as_str()), Some(home.as_path()))?;
            }
            declared(&mut words, declaration, folders)?;
            if let Some(id) = id {
                word_ok("--id", id)?;
                words.push("--id".into());
                words.push(id.into());
            }
        }
        Change::Update { runner, declaration, instance, home } => {
            word_ok("<runner>", runner)?;
            words.push(runner.into());
            placed(&mut words, instance.as_deref(), home.as_deref())?;
            if let Some((declaration, folders)) = declaration {
                declared(&mut words, declaration, folders)?;
            }
        }
        Change::Remove { runner } => {
            word_ok("<runner>", runner)?;
            words.push(runner.into());
        }
        Change::AddFromHome { attach: Attach { instance, home } } => {
            placed(&mut words, Some(instance.as_str()), Some(home.as_path()))?;
        }
    }
    stepped(&mut words, step, !matches!(change, Change::Remove { .. }))?;
    Ok(words)
}

/// External runners L2/L3: `external-runner add --instance <alias> --home <folder> [--config
/// <candidate>]`, then `--plan` or `--expect <digest>` (`lab-operations.json:4520-4545`): the program
/// known from its folder alone, by the host placed in the root or a declaration beside the program
/// (`install-cli.md:2956-2967`). A value that cannot be a word, and a change without its plan's
/// digest, run nothing.
pub fn attach_words(attach: &Attach, step: &Step, candidate: Option<&Path>) -> Result<Vec<OsString>, Said> {
    let mut words: Vec<OsString> = ADD_ROW.split(' ').map(OsString::from).collect();
    placed(&mut words, Some(attach.instance.as_str()), Some(attach.home.as_path()))?;
    if let Some(candidate) = candidate {
        path_option(&mut words, "--config", candidate)?;
    }
    stepped(&mut words, step, true)?;
    Ok(words)
}

/// External runners L2: `external-runner inspect <home> [--instance <alias>] [--declaration <file>]
/// [--config <candidate>]` (`lab-operations.json:4497-4519`): which program is in `home`, its
/// version, who has that copy already and what an add would write; it writes nothing and runs no
/// program. With `instance` the registration is the whole entry, its digest the one an add's
/// `--expect` takes; with `declaration` that one alone is asked (`install-cli.md:2817-2854`).
pub fn inspect_words(home: &Path, instance: Option<&str>, declaration: Option<&Path>, candidate: Option<&Path>) -> Result<Vec<OsString>, Said> {
    let mut words: Vec<OsString> = INSPECT_ROW.split(' ').map(OsString::from).collect();
    word_ok("<home>", &home.to_string_lossy())?;
    words.push(home.as_os_str().to_owned());
    placed(&mut words, instance, None)?;
    if let Some(declaration) = declaration {
        path_option(&mut words, "--declaration", declaration)?;
    }
    if let Some(candidate) = candidate {
        path_option(&mut words, "--config", candidate)?;
    }
    Ok(words)
}

/// External runners L3: `external-runner host place <zip> --sums <file> [--plan]`
/// (`lab-operations.json:4591-4610`): one version of a host placed at `<root>\runner-hosts\<kind>\
/// <version>` of the root the Lab runs from; no registration changes. It takes no `--config`.
pub fn host_place_words(zip: &Path, sums: &Path, plan: bool) -> Result<Vec<OsString>, Said> {
    let mut words: Vec<OsString> = HOST_PLACE_ROW.split(' ').map(OsString::from).collect();
    word_ok("<zip>", &zip.to_string_lossy())?;
    words.push(zip.as_os_str().to_owned());
    path_option(&mut words, "--sums", sums)?;
    if plan {
        words.push("--plan".into());
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGINE: &str = "engine_a";
    const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn spelled(words: Vec<OsString>) -> Vec<String> {
        words.into_iter().map(|word| word.to_string_lossy().into_owned()).collect()
    }

    fn words(change: &Change, step: &Step) -> Vec<String> {
        spelled(change_words(change, step).expect("the words"))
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
        let add = Change::Add { declaration: PathBuf::from("/programs/declaration.json"), folders: folders.clone(), id: None, attach: None };
        assert_eq!(
            words(&add, &Step::Plan),
            ["external-runner", "add", "--declaration", "/programs/declaration.json", "--dir", "host=/programs/host", "--dir", "engine=/programs/engine", "--plan"]
        );
        assert_eq!(words(&add, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[8..], ["--expect", DIGEST]);
        assert!(change_words(&add, &Step::Confirm { expect: None }).is_err(), "never without the plan's digest");
        // Another identifier: `--id` to the plan and to the change alike, after the folders.
        let named = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: folders.clone(),
            id: Some("engine_b".to_owned()),
            attach: None,
        };
        assert_eq!(words(&named, &Step::Plan)[8..], ["--id", "engine_b", "--plan"]);
        assert_eq!(words(&named, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[8..], ["--id", "engine_b", "--expect", DIGEST]);
        // Its form is the Lab's to judge; a value the Lab would read as an option or as none runs nothing.
        let odd = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: folders.clone(),
            id: Some("Engine B".to_owned()),
            attach: None,
        };
        assert_eq!(words(&odd, &Step::Plan)[8..10], ["--id", "Engine B"]);
        for bad in ["--plan", ""] {
            let bad = Change::Add {
                declaration: PathBuf::from("/programs/declaration.json"),
                folders: folders.clone(),
                id: Some(bad.to_owned()),
                attach: None,
            };
            assert!(change_words(&bad, &Step::Plan).is_err());
        }
        let kept = Change::Update { runner: ENGINE.to_owned(), declaration: None, instance: None, home: None };
        assert_eq!(words(&kept, &Step::Plan), ["external-runner", "update", ENGINE, "--plan"]);
        let again = Change::Update {
            runner: ENGINE.to_owned(),
            declaration: Some((PathBuf::from("/programs/declaration.json"), folders)),
            instance: None,
            home: None,
        };
        assert_eq!(words(&again, &Step::Plan)[3..5], ["--declaration", "/programs/declaration.json"]);
        let remove = Change::Remove { runner: ENGINE.to_owned() };
        assert_eq!(words(&remove, &Step::Plan), ["external-runner", "remove", ENGINE, "--plan"]);
        assert_eq!(words(&remove, &Step::Confirm { expect: None }), ["external-runner", "remove", ENGINE], "a removal takes no digest");
        // A folder not chosen, a runner read as an option: nothing runs.
        let unchosen =
            Change::Add { declaration: PathBuf::from("/d.json"), folders: vec![("host".to_owned(), PathBuf::new())], id: None, attach: None };
        assert!(change_words(&unchosen, &Step::Plan).is_err());
        assert!(change_words(&Change::Remove { runner: "--plan".to_owned() }, &Step::Plan).is_err());
    }

    #[test]
    fn an_add_of_l1_names_its_application_and_folder_and_an_update_what_it_moves() {
        // An add: the application and the copy's folder, before the declaration, to the plan and to
        // the change alike.
        let add = Change::Add {
            declaration: PathBuf::from("/programs/declaration.json"),
            folders: vec![("host".to_owned(), PathBuf::from("/programs/copy-b"))],
            id: None,
            attach: Some(Attach { instance: "neutral.b".to_owned(), home: PathBuf::from("/programs/copy-b") }),
        };
        assert_eq!(
            words(&add, &Step::Plan),
            [
                "external-runner", "add", "--instance", "neutral.b", "--home", "/programs/copy-b",
                "--declaration", "/programs/declaration.json", "--dir", "host=/programs/copy-b", "--plan"
            ]
        );
        assert_eq!(words(&add, &Step::Confirm { expect: Some(DIGEST.to_owned()) })[10..], ["--expect", DIGEST]);
        // A folder or an application that cannot be a word runs nothing.
        for (instance, home) in [("neutral.b", ""), ("--plan", "/programs/copy-b"), ("", "/programs/copy-b")] {
            let bad = Change::Add {
                declaration: PathBuf::from("/programs/declaration.json"),
                folders: Vec::new(),
                id: None,
                attach: Some(Attach { instance: instance.to_owned(), home: PathBuf::from(home) }),
            };
            assert!(change_words(&bad, &Step::Plan).is_err(), "{instance:?} {home:?}");
        }

        // Attached: the application alone while the folder is the one registered or none is typed.
        let given = Change::attach(ENGINE, "neutral.a", Some("/programs/copy-a"), " /programs/copy-a ").expect("a change");
        assert_eq!(words(&given, &Step::Plan), ["external-runner", "update", ENGINE, "--instance", "neutral.a", "--plan"]);
        let kept = Change::attach(ENGINE, "neutral.a", Some("/programs/copy-a"), "").expect("a change");
        assert_eq!(kept, given);
        // Another folder, or an entry that has none (registered before 0.12.194): both at once.
        let other = Change::attach(ENGINE, "neutral.a", Some("/programs/copy-a"), "/programs/copy-c").expect("a change");
        assert_eq!(
            words(&other, &Step::Confirm { expect: Some(DIGEST.to_owned()) }),
            ["external-runner", "update", ENGINE, "--instance", "neutral.a", "--home", "/programs/copy-c", "--expect", DIGEST]
        );
        let old = Change::attach(ENGINE, "neutral.a", None, "/programs/copy-a").expect("a change");
        assert_eq!(words(&old, &Step::Plan)[3..7], ["--instance", "neutral.a", "--home", "/programs/copy-a"]);
        // An entry with no folder and none typed: nothing to send.
        assert_eq!(Change::attach(ENGINE, "neutral.a", None, "  "), None);

        // Moved: the folder alone, the application and the files as registered.
        let moved = Change::moved(ENGINE, "/programs/copy-d").expect("a change");
        assert_eq!(words(&moved, &Step::Plan), ["external-runner", "update", ENGINE, "--home", "/programs/copy-d", "--plan"]);
        assert_eq!(Change::moved(ENGINE, " "), None);
    }

    #[test]
    fn an_add_from_the_folder_alone_names_the_application_the_folder_and_the_candidate() {
        let attach = Attach { instance: "neutral.a".to_owned(), home: PathBuf::from("/programs/copy-a") };
        let candidate = Path::new("/root/actingd.config.json.part");
        assert_eq!(
            spelled(attach_words(&attach, &Step::Plan, Some(candidate)).expect("the words")),
            [
                "external-runner", "add", "--instance", "neutral.a", "--home", "/programs/copy-a",
                "--config", "/root/actingd.config.json.part", "--plan",
            ]
        );
        assert_eq!(
            spelled(attach_words(&attach, &Step::Confirm { expect: Some(DIGEST.to_owned()) }, Some(candidate)).expect("the words"))[6..],
            ["--config", "/root/actingd.config.json.part", "--expect", DIGEST]
        );
        // Without a candidate: the root's own configuration, no `--config`.
        assert_eq!(
            spelled(attach_words(&attach, &Step::Plan, None).expect("the words")),
            ["external-runner", "add", "--instance", "neutral.a", "--home", "/programs/copy-a", "--plan"]
        );
        // Never without the plan's digest; a word the Lab would read as an option runs nothing.
        assert!(attach_words(&attach, &Step::Confirm { expect: None }, Some(candidate)).is_err());
        assert!(attach_words(&attach, &Step::Plan, Some(Path::new("-x"))).is_err());
        let odd = Attach { instance: "-a".to_owned(), home: PathBuf::from("/programs/copy-a") };
        assert!(attach_words(&odd, &Step::Plan, None).is_err());
    }

    #[test]
    fn an_inspect_names_the_folder_first_and_a_host_is_placed_from_its_zip_and_sums() {
        let home = Path::new("/programs/copy-a");
        assert_eq!(spelled(inspect_words(home, None, None, None).expect("the words")), ["external-runner", "inspect", "/programs/copy-a"]);
        assert_eq!(
            spelled(
                inspect_words(home, Some("neutral.a"), Some(Path::new("/scratch/external-runner.json")), Some(Path::new("/root/c.json")))
                    .expect("the words")
            ),
            [
                "external-runner", "inspect", "/programs/copy-a", "--instance", "neutral.a",
                "--declaration", "/scratch/external-runner.json", "--config", "/root/c.json",
            ]
        );
        assert!(inspect_words(Path::new("-x"), None, None, None).is_err());
        assert!(inspect_words(Path::new(""), None, None, None).is_err());
        assert!(inspect_words(home, Some(""), None, None).is_err());

        let zip = Path::new("/set/bundles/game_a/runner-hosts/engine_a-0.2.1.zip");
        let sums = Path::new("/set/bundles/game_a/runner-hosts/SHA256SUMS");
        assert_eq!(
            spelled(host_place_words(zip, sums, false).expect("the words")),
            [
                "external-runner", "host", "place", "/set/bundles/game_a/runner-hosts/engine_a-0.2.1.zip",
                "--sums", "/set/bundles/game_a/runner-hosts/SHA256SUMS",
            ]
        );
        assert_eq!(spelled(host_place_words(zip, sums, true).expect("the words")).last().map(String::as_str), Some("--plan"));
        assert!(host_place_words(Path::new("-z"), sums, false).is_err());
        assert!(host_place_words(zip, Path::new(""), false).is_err());
    }
}
