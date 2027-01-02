// SPDX-License-Identifier: GPL-3.0-only
//! The wizard's waits a person may change (the owner's rule of 01-02: every number that changes
//! how a program feels in use is a parameter, settable at least through a settings file), in
//! `acsetup.toml` beside `acsetup.exe`: read once as the program starts, the window's run or the
//! command line's, and never written. Without the file every value is the one the wizard always
//! had.
//!
//! The file is read as the console reads the tuning keys of its `acui.toml` (`acui_model::tuning`,
//! `acui-app` `settings.rs`): one `key = value` a line, flat keys with the unit in the name
//! (`_seconds`, `_minutes`, `_ms`), no `[group]` headers, a `#` comment on a line of its own, one
//! pair of quotes round a value stripped, a byte-order mark before the first line ignored; a whole
//! number in the key's range is taken, through the console's own reader ([`whole`], the one file
//! both take); of a key given twice the last line counts, and a last line not taken leaves the
//! default. `wizard_shutdown_minutes` follows `wizard_shutdown_wait_seconds` ([`Tuning::settle`]).
//!
//! What the file holds that the wizard cannot take (a line that is no `key = value`, a key it has
//! none of, a value out of range, a close that leaves its wait no minute) is an [`Issue`]: the key
//! keeps its default, or what it follows, and nothing is moved into range. Each issue is said in
//! both languages: on the window's first page, on the command line's stderr and in the install log
//! ([`log_lines`]).
//!
//! [`set`] keeps what the file said for the whole run; the back end takes every value from
//! [`get`], [`DEFAULT`] until then and in every test.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use crate::text::Said;

/// The console's whole-number reader (`acui_model::tuning::whole`), its very file: the wizard
/// depends on none of the console's four layers.
#[path = "../../acui-model/src/tuning/reader.rs"]
mod reader;
pub use reader::whole;

/// The settings file beside `acsetup.exe`.
pub const FILE_NAME: &str = "acsetup.toml";

/// One key of a whole number: its name as the file spells it, the value it has unless the file
/// says otherwise, and the least and the most it takes, in the unit its name ends with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub key: &'static str,
    pub default: u64,
    pub least: u64,
    pub most: u64,
}

/// `At`, the place of each key, and `KEYS`, the keys in that order.
macro_rules! wizard_keys {
    ($($at:ident = $key:literal, $default:literal, $least:literal ..= $most:literal;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(usize)]
        enum At {
            $($at,)+
        }

        /// Every key, in the order a `Tuning` holds their values.
        pub const KEYS: &[Key] = &[
            $(Key { key: $key, default: $default, least: $least, most: $most },)+
        ];
    };
}

wizard_keys! {
    // The Runtime's own programs (`runtime`). The checks only read and are ended at their time;
    // the others change the root and are never ended.
    ShutdownWait = "wizard_shutdown_wait_seconds", 60, 10..=600;
    CheckConfig = "wizard_check_config_minutes", 15, 5..=120;
    PackCheck = "wizard_pack_check_minutes", 5, 1..=60;
    Adopt = "wizard_adopt_minutes", 15, 5..=120;
    Up = "wizard_up_minutes", 25, 20..=120;
    Pause = "wizard_pause_minutes", 10, 2..=60;
    ConfigReplace = "wizard_config_replace_minutes", 20, 15..=120;
    Shutdown = "wizard_shutdown_minutes", 3, 2..=30;
    Status = "wizard_status_minutes", 3, 1..=30;
    Watchdog = "wizard_watchdog_minutes", 5, 1..=60;
    // The Lab's `help`, the phones, the external programs, the standby list and MuMu.
    LabHelp = "wizard_lab_help_seconds", 60, 15..=600;
    PhonesList = "wizard_phones_list_seconds", 180, 60..=900;
    PhonesBind = "wizard_phones_bind_seconds", 180, 60..=900;
    RunnerPlace = "wizard_runner_place_minutes", 10, 2..=120;
    RunnerInspect = "wizard_runner_inspect_seconds", 120, 30..=1800;
    RunnerPlan = "wizard_runner_plan_minutes", 5, 1..=60;
    RunnerAdd = "wizard_runner_add_minutes", 5, 1..=60;
    StandbyCheck = "wizard_standby_check_seconds", 180, 60..=900;
    MumuQuery = "wizard_mumu_query_seconds", 10, 3..=120;
    // The window.
    FolderCheckPause = "wizard_folder_check_pause_ms", 300, 100..=2000;
}

/// How many keys there are.
const COUNT: usize = KEYS.len();

/// The unit a key's name ends with, in Chinese and in English; `None` for a name that ends with
/// none of them.
pub fn unit(key: &str) -> Option<(&'static str, &'static str)> {
    if key.ends_with("_seconds") {
        Some(("秒", "seconds"))
    } else if key.ends_with("_minutes") {
        Some(("分钟", "minutes"))
    } else if key.ends_with("_ms") {
        Some(("毫秒", "milliseconds"))
    } else {
        None
    }
}

/// Why a line of a key was not taken. The key keeps its default, or what it follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Not a whole number from `least` to `most`, in the key's unit.
    Range { least: u64, most: u64 },
    /// `wizard_shutdown_minutes` under `least`: the close's whole time would leave its wait of
    /// `wait` seconds (`wizard_shutdown_wait_seconds`) no minute to connect and answer in.
    Close { wait: u64, least: u64 },
}

/// What the file said of the keys, or their defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tuning {
    values: [u64; COUNT],
    /// Which of them a line of the file set, for the key that follows another when none does.
    written: [bool; COUNT],
}

/// Every value as the wizard always had it.
pub const DEFAULT: Tuning = Tuning { values: defaults(), written: [false; COUNT] };

const fn defaults() -> [u64; COUNT] {
    let mut values = [0; COUNT];
    let mut index = 0;
    while index < COUNT {
        values[index] = KEYS[index].default;
        index += 1;
    }
    values
}

impl Default for Tuning {
    fn default() -> Self {
        DEFAULT
    }
}

impl Tuning {
    const fn value(&self, at: At) -> u64 {
        self.values[at as usize]
    }

    const fn seconds(&self, at: At) -> Duration {
        Duration::from_secs(self.value(at))
    }

    const fn minutes(&self, at: At) -> Duration {
        Duration::from_secs(self.value(at) * 60)
    }

    /// The value of the key named `key`, in its unit; `None` for a name that is none of them.
    pub fn value_of(&self, key: &str) -> Option<u64> {
        KEYS.iter().position(|entry| entry.key == key).map(|index| self.values[index])
    }

    /// Every key whose value is not its default, with that value, in the keys' order.
    pub fn changed(&self) -> Vec<(&'static str, u64)> {
        KEYS.iter()
            .zip(self.values)
            .filter(|(entry, value)| *value != entry.default)
            .map(|(entry, value)| (entry.key, value))
            .collect()
    }

    /// Takes one line of the file, `key = value`, its quotes stripped: `None` when the key is none
    /// of these, else the key as this module spells it and whether the value was taken. A value
    /// not taken leaves the key's default, even after an earlier line that was.
    pub fn take(&mut self, key: &str, value: &str) -> Option<(&'static str, Result<(), Refusal>)> {
        let index = KEYS.iter().position(|entry| entry.key == key)?;
        let entry = KEYS[index];
        let taken = match whole(value, entry.least, entry.most) {
            Some(number) => {
                self.values[index] = number;
                self.written[index] = true;
                Ok(())
            }
            None => {
                self.values[index] = entry.default;
                self.written[index] = false;
                Err(Refusal::Range { least: entry.least, most: entry.most })
            }
        };
        Some((entry.key, taken))
    }

    /// The fewest whole minutes the close may take in all: its wait and a minute more, to connect
    /// and to answer in.
    const fn shutdown_least_minutes(&self) -> u64 {
        (self.value(At::ShutdownWait) + 60).div_ceil(60)
    }

    /// Once every line is read: `wizard_shutdown_minutes` leaves a minute beyond
    /// `wizard_shutdown_wait_seconds`, rounded up to whole minutes; unless a line set it, it is
    /// its default or that, whichever is more, and a line that set it shorter is refused, the key
    /// following as though the file had not named it. What was refused, by key.
    pub fn settle(&mut self) -> Vec<(&'static str, Refusal)> {
        let mut refused = Vec::new();
        let at = At::Shutdown as usize;
        let least = self.shutdown_least_minutes();
        if self.written[at] && self.values[at] < least {
            refused.push((KEYS[at].key, Refusal::Close { wait: self.value(At::ShutdownWait), least }));
            self.written[at] = false;
        }
        if !self.written[at] {
            self.values[at] = KEYS[at].default.max(least);
        }
        refused
    }

    // The Runtime's own programs.

    /// `shutdown --wait`'s seconds: how long the Lab waits for the Runtime to close.
    pub const fn shutdown_wait_seconds(&self) -> u64 {
        self.value(At::ShutdownWait)
    }

    pub const fn check_config(&self) -> Duration {
        self.minutes(At::CheckConfig)
    }

    pub const fn pack_check(&self) -> Duration {
        self.minutes(At::PackCheck)
    }

    pub const fn adopt(&self) -> Duration {
        self.minutes(At::Adopt)
    }

    pub const fn up(&self) -> Duration {
        self.minutes(At::Up)
    }

    pub const fn pause(&self) -> Duration {
        self.minutes(At::Pause)
    }

    pub const fn config_replace(&self) -> Duration {
        self.minutes(At::ConfigReplace)
    }

    /// The close in all: its wait and the room to connect and answer.
    pub const fn shutdown(&self) -> Duration {
        self.minutes(At::Shutdown)
    }

    pub const fn status(&self) -> Duration {
        self.minutes(At::Status)
    }

    pub const fn watchdog(&self) -> Duration {
        self.minutes(At::Watchdog)
    }

    // The Lab's `help`, the phones, the external programs, the standby list and MuMu.

    pub const fn lab_help(&self) -> Duration {
        self.seconds(At::LabHelp)
    }

    pub const fn phones_list(&self) -> Duration {
        self.seconds(At::PhonesList)
    }

    pub const fn phones_bind(&self) -> Duration {
        self.seconds(At::PhonesBind)
    }

    pub const fn runner_place(&self) -> Duration {
        self.minutes(At::RunnerPlace)
    }

    pub const fn runner_inspect(&self) -> Duration {
        self.seconds(At::RunnerInspect)
    }

    pub const fn runner_plan(&self) -> Duration {
        self.minutes(At::RunnerPlan)
    }

    pub const fn runner_add(&self) -> Duration {
        self.minutes(At::RunnerAdd)
    }

    pub const fn standby_check(&self) -> Duration {
        self.seconds(At::StandbyCheck)
    }

    /// Each of the two `MuMuManager.exe` queries (`acui_host::mumu::discover`).
    pub const fn mumu_query(&self) -> Duration {
        self.seconds(At::MumuQuery)
    }

    // The window.

    /// How long typing in the folder box must pause before the folder is checked.
    pub const fn folder_check_pause(&self) -> Duration {
        Duration::from_millis(self.value(At::FolderCheckPause))
    }
}

/// What the file holds that the wizard could not take, or why it was not read. Every value it
/// concerns keeps its default (or what it follows), and it is said ([`Issue::said`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// The folder of `acsetup.exe` is not known, so no file was looked for.
    NoFolder { error: String },
    /// The file is there but could not be read (permissions, not UTF-8, a folder of that name).
    Unreadable { path: PathBuf, error: String },
    /// A line that is not blank, not a comment and has no `=`; counted from 1.
    Malformed { path: PathBuf, line: usize },
    /// A key the wizard has none of; counted from 1.
    Unknown { path: PathBuf, line: usize, key: String },
    /// A value not taken, and why; `used`, what the key is now; counted from 1.
    Refused { path: PathBuf, line: usize, key: &'static str, value: String, refusal: Refusal, used: u64 },
}

impl Issue {
    /// The line the issue is on; 0 for one of the whole file.
    pub fn line(&self) -> usize {
        match self {
            Self::NoFolder { .. } | Self::Unreadable { .. } => 0,
            Self::Malformed { line, .. } | Self::Unknown { line, .. } | Self::Refused { line, .. } => *line,
        }
    }

    /// The issue for a person, in both languages.
    pub fn said(&self) -> Said {
        match self {
            Self::NoFolder { error } => Said::new(
                format!("不知道 acsetup.exe 在哪个文件夹（{error}），没有读 {FILE_NAME}，所有等待都用默认值。"),
                format!("The folder of acsetup.exe is not known ({error}): no {FILE_NAME} was read, and every wait keeps its default."),
            ),
            Self::Unreadable { path, error } => Said::new(
                format!("设置文件 {} 读不出（{error}），所有等待都用默认值。", path.display()),
                format!("The settings file {} cannot be read ({error}): every wait keeps its default.", path.display()),
            ),
            Self::Malformed { path, line } => Said::new(
                format!("设置文件 {} 第 {line} 行不是「键 = 值」，这一行不起作用。", path.display()),
                format!("The settings file {}, line {line}, is not \"key = value\": the line does nothing.", path.display()),
            ),
            Self::Unknown { path, line, key } => Said::new(
                format!("设置文件 {} 第 {line} 行：向导没有 {key} 这个键，这一行不起作用。", path.display()),
                format!("The settings file {}, line {line}: the wizard has no key {key}, so the line does nothing.", path.display()),
            ),
            Self::Refused { path, line, key, value, refusal, used } => {
                let (unit_zh, unit_en) = unit(key).unwrap_or(("", ""));
                let is_default = KEYS.iter().any(|entry| entry.key == *key && entry.default == *used);
                let (used_zh, used_en) = if is_default {
                    (format!("默认值 {used} {unit_zh}"), format!("{used} {unit_en}, the default"))
                } else {
                    (format!(" {used} {unit_zh}"), format!("{used} {unit_en}"))
                };
                let (why_zh, why_en) = match refusal {
                    Refusal::Range { least, most } => (
                        format!("不是 {least} 到 {most} {unit_zh}之间的整数"),
                        format!("is not a whole number of {unit_en} from {least} to {most}"),
                    ),
                    Refusal::Close { wait, least } => (
                        format!(
                            "比 {} 的 {wait} 秒多不出一分钟（关闭总共等的时间要留一分钟连接和答复），至少要 {least} 分钟",
                            KEYS[At::ShutdownWait as usize].key
                        ),
                        format!(
                            "leaves the close no minute beyond the {wait} seconds of {} to connect and answer in: it takes at least {least} minutes",
                            KEYS[At::ShutdownWait as usize].key
                        ),
                    ),
                };
                Said::new(
                    format!("设置文件 {} 第 {line} 行的 {key} = {value} {why_zh}，不收；本次用{used_zh}。", path.display()),
                    format!("The settings file {}, line {line}: {key} = {value} {why_en}, so it is not taken; this run uses {used_en}.", path.display()),
                )
            }
        }
    }
}

/// Both halves on one line, as stderr and the log carry them.
impl std::fmt::Display for Issue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.said())
    }
}

/// One line as the file is read.
enum Line<'a> {
    /// Empty, white space only, or a `#` comment.
    Blank,
    /// The trimmed key, and the trimmed value with one pair of quotes stripped.
    Entry(&'a str, &'a str),
    /// Anything else: no `=`.
    Malformed,
}

/// A line as the console's `settings.rs` reads one (`parse_line`): a byte-order mark before it
/// and the white space round it are not part of it, no escapes are read.
fn split_line(line: &str) -> Line<'_> {
    let line = line.trim_start_matches('\u{feff}').trim();
    if line.is_empty() || line.starts_with('#') {
        return Line::Blank;
    }
    match line.split_once('=') {
        Some((key, value)) => Line::Entry(key.trim(), unquote(value.trim())),
        None => Line::Malformed,
    }
}

/// Strips one pair of matching quotes, `"…"` or `'…'`.
fn unquote(value: &str) -> &str {
    let bytes = value.as_bytes();
    match (bytes.first(), bytes.last()) {
        (Some(b'"'), Some(b'"')) | (Some(b'\''), Some(b'\'')) if bytes.len() >= 2 => &value[1..value.len() - 1],
        _ => value,
    }
}

/// What the text of the file at `path` says: the values, settled, and what could not be taken,
/// in line order, each naming `path`.
pub fn read_text(path: &Path, text: &str) -> (Tuning, Vec<Issue>) {
    let mut tuning = Tuning::default();
    let mut issues = Vec::new();
    // The line each key was last taken from, for a refusal of it once every line is read.
    let mut taken: Vec<(&'static str, usize, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let (key, value) = match split_line(line) {
            Line::Blank => continue,
            Line::Malformed => {
                issues.push(Issue::Malformed { path: path.to_path_buf(), line: number });
                continue;
            }
            Line::Entry(key, value) => (key, value),
        };
        match tuning.take(key, value) {
            Some((key, Ok(()))) => {
                taken.retain(|(earlier, _, _)| *earlier != key);
                taken.push((key, number, value.to_owned()));
            }
            Some((key, Err(refusal))) => issues.push(Issue::Refused {
                path: path.to_path_buf(),
                line: number,
                key,
                value: value.to_owned(),
                refusal,
                used: 0,
            }),
            None => issues.push(Issue::Unknown { path: path.to_path_buf(), line: number, key: key.to_owned() }),
        }
    }
    for (key, refusal) in tuning.settle() {
        if let Some((_, line, value)) = taken.iter().find(|(found, _, _)| *found == key) {
            issues.push(Issue::Refused { path: path.to_path_buf(), line: *line, key, value: value.clone(), refusal, used: 0 });
        }
    }
    for issue in &mut issues {
        if let Issue::Refused { key, used, .. } = issue {
            *used = tuning.value_of(*key).unwrap_or_default();
        }
    }
    issues.sort_by_key(Issue::line);
    (tuning, issues)
}

/// What this run took from the file, and where it looked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The file looked for; `None` when the folder of `acsetup.exe` is not known.
    pub path: Option<PathBuf>,
    /// Its text was read.
    pub read: bool,
    pub tuning: Tuning,
    pub issues: Vec<Issue>,
}

impl Loaded {
    /// The file at `path` as `text` (what reading it gave): missing is every default and no issue.
    pub fn of(path: PathBuf, text: io::Result<String>) -> Self {
        match text {
            Ok(text) => {
                let (tuning, issues) = read_text(&path, &text);
                Self { path: Some(path), read: true, tuning, issues }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Self { path: Some(path), read: false, tuning: DEFAULT, issues: Vec::new() }
            }
            Err(error) => {
                let issues = vec![Issue::Unreadable { path: path.clone(), error: error.to_string() }];
                Self { path: Some(path), read: false, tuning: DEFAULT, issues }
            }
        }
    }

    /// No file looked for: the folder of `acsetup.exe` is not known (`error`).
    pub fn no_folder(error: String) -> Self {
        Self { path: None, read: false, tuning: DEFAULT, issues: vec![Issue::NoFolder { error }] }
    }

    /// What the install log carries of the file, first of its lines: which file was read and the
    /// waits it changed, or that there is none; then every issue.
    pub fn log_lines(&self) -> Vec<Said> {
        let mut lines = Vec::new();
        match (&self.path, self.read) {
            (Some(path), true) => {
                lines.push(Said::new(format!("读了设置文件 {}", path.display()), format!("settings file read: {}", path.display())));
                let changed: Vec<String> =
                    self.tuning.changed().iter().map(|(key, value)| format!("{key} = {value}")).collect();
                lines.push(if changed.is_empty() {
                    Said::new("设置文件没改任何等待", "the settings file changes no wait")
                } else {
                    Said::new("设置文件改了这些等待", "the settings file changes these waits").with(changed.join(", "))
                });
            }
            (Some(path), false) if self.issues.is_empty() => lines.push(Said::new(
                format!("没有设置文件 {}，所有等待都用默认值", path.display()),
                format!("no settings file {}: every wait keeps its default", path.display()),
            )),
            _ => {}
        }
        lines.extend(self.issues.iter().map(Issue::said));
        lines
    }
}

/// What the command line's usage says of the file: where it is, how it is written, and each key
/// with its default and its range, from the table the wizard reads by.
pub fn help_text() -> String {
    let mut text = format!(
        "设置 / settings: acsetup.exe 旁边的 {FILE_NAME}（可选，向导只读不写；没有就全用默认值）\n\
         \x20     / {FILE_NAME} beside acsetup.exe (optional, only read; without it every value is its default)\n\
         \x20     一行一个 键 = 值，单位见键名 / one key = value a line, the unit in the key's name\n"
    );
    for entry in KEYS {
        text.push_str(&format!("  {:<30} {:>4}  ({}–{})\n", entry.key, entry.default, entry.least, entry.most));
    }
    text.push_str(&format!(
        "  {} ≥ {} + 60 s（取整到分钟 / in whole minutes）",
        KEYS[At::Shutdown as usize].key,
        KEYS[At::ShutdownWait as usize].key
    ));
    text
}

/// `acsetup.toml` beside this program, read.
pub fn beside_program() -> Loaded {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => return Loaded::no_folder(error.to_string()),
    };
    let Some(dir) = exe.parent() else {
        return Loaded::no_folder(format!("{} has no folder", exe.display()));
    };
    let path = dir.join(FILE_NAME);
    let text = std::fs::read_to_string(&path);
    Loaded::of(path, text)
}

static LOADED: OnceLock<Loaded> = OnceLock::new();
static DEFAULTS: Tuning = DEFAULT;

/// Keeps what the file said for the whole run; false when it was kept already, which then stays.
pub fn set(loaded: Loaded) -> bool {
    LOADED.set(loaded).is_ok()
}

/// The values of this run, or the defaults before [`set`].
pub fn get() -> &'static Tuning {
    LOADED.get().map_or(&DEFAULTS, |loaded| &loaded.tuning)
}

/// What this run's file held that could not be taken; none before [`set`].
pub fn issues() -> &'static [Issue] {
    match LOADED.get() {
        Some(loaded) => loaded.issues.as_slice(),
        None => &[],
    }
}

/// [`Loaded::log_lines`] of this run; none before [`set`].
pub fn log_lines() -> Vec<Said> {
    LOADED.get().map(Loaded::log_lines).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = r"X:\Wizard\acsetup.toml";

    fn read(text: &str) -> (Tuning, Vec<Issue>) {
        read_text(Path::new(PATH), text)
    }

    fn refused(line: usize, key: &'static str, value: &str, refusal: Refusal, used: u64) -> Issue {
        Issue::Refused { path: PathBuf::from(PATH), line, key, value: value.to_owned(), refusal, used }
    }

    #[test]
    fn every_key_is_named_once_with_its_unit_and_its_default_in_its_range() {
        for (index, entry) in KEYS.iter().enumerate() {
            assert!((entry.least..=entry.most).contains(&entry.default), "{}", entry.key);
            assert!(entry.least > 0, "{}", entry.key);
            assert!(KEYS[index + 1..].iter().all(|other| other.key != entry.key), "{}", entry.key);
            assert!(entry.key.starts_with("wizard_"), "{}", entry.key);
            assert!(unit(entry.key).is_some(), "{}", entry.key);
        }
        assert_eq!(COUNT, 20);
    }

    #[test]
    fn the_defaults_are_the_waits_the_wizard_always_had() {
        let (tuning, issues) = read("");
        assert!(issues.is_empty());
        assert_eq!(tuning, DEFAULT);
        assert!(tuning.changed().is_empty());
        let t = &DEFAULT;
        let minutes = |count: u64| Duration::from_secs(count * 60);
        assert_eq!(t.shutdown_wait_seconds(), 60);
        assert_eq!((t.check_config(), t.pack_check(), t.adopt()), (minutes(15), minutes(5), minutes(15)));
        assert_eq!((t.up(), t.pause(), t.config_replace()), (minutes(25), minutes(10), minutes(20)));
        assert_eq!((t.shutdown(), t.status(), t.watchdog()), (minutes(3), minutes(3), minutes(5)));
        assert_eq!((t.lab_help(), t.phones_list(), t.phones_bind()), (Duration::from_secs(60), minutes(3), minutes(3)));
        assert_eq!((t.runner_place(), t.runner_inspect()), (minutes(10), minutes(2)));
        assert_eq!((t.runner_plan(), t.runner_add()), (minutes(5), minutes(5)));
        assert_eq!(t.standby_check(), Duration::from_secs(180));
        // The Runtime's own bound of a MuMuManager query, which the console's host crate keeps.
        assert_eq!(t.mumu_query(), acui_host::mumu::QUERY_TIMEOUT);
        assert_eq!(t.folder_check_pause(), Duration::from_millis(300));
    }

    #[test]
    fn a_key_in_range_is_taken_and_one_out_of_range_or_of_the_wrong_kind_keeps_its_default() {
        let (tuning, issues) = read("wizard_up_minutes = 40\nwizard_mumu_query_seconds = '30'\nwizard_folder_check_pause_ms = \"500\"\n");
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!((tuning.up(), tuning.mumu_query()), (Duration::from_secs(40 * 60), Duration::from_secs(30)));
        assert_eq!(tuning.folder_check_pause(), Duration::from_millis(500));
        assert_eq!(tuning.changed(), vec![("wizard_up_minutes", 40), ("wizard_mumu_query_seconds", 30), ("wizard_folder_check_pause_ms", 500)]);
        for wrong in ["19", "121", "forty", "40.5", "-40", "40 min", ""] {
            let (tuning, issues) = read(&format!("wizard_up_minutes = {wrong}"));
            assert_eq!(tuning.up(), Duration::from_secs(25 * 60), "{wrong:?}");
            assert_eq!(issues, vec![refused(1, "wizard_up_minutes", wrong, Refusal::Range { least: 20, most: 120 }, 25)], "{wrong:?}");
        }
        // A key given twice takes its last line; a last line refused leaves the default.
        let (tuning, _) = read("wizard_status_minutes = 9\nwizard_status_minutes = 12");
        assert_eq!(tuning.status(), Duration::from_secs(12 * 60));
        let (tuning, issues) = read("wizard_status_minutes = 9\nwizard_status_minutes = 99");
        assert_eq!(tuning.status(), Duration::from_secs(3 * 60));
        assert_eq!(issues, vec![refused(2, "wizard_status_minutes", "99", Refusal::Range { least: 1, most: 30 }, 3)]);
    }

    #[test]
    fn the_close_leaves_a_minute_beyond_its_wait_and_follows_it_unless_named() {
        // Not named: the default, or the wait and a minute in whole minutes, whichever is more.
        for (wait, minutes) in [("10", 3), ("60", 3), ("120", 3), ("150", 4), ("600", 11)] {
            let (tuning, issues) = read(&format!("wizard_shutdown_wait_seconds = {wait}"));
            assert!(issues.is_empty(), "{wait}");
            assert_eq!(tuning.shutdown(), Duration::from_secs(minutes * 60), "{wait}");
        }
        // Named: taken when it leaves that minute, the least taken with the default wait.
        let (tuning, issues) = read("wizard_shutdown_wait_seconds = 600\nwizard_shutdown_minutes = 12");
        assert!(issues.is_empty());
        assert_eq!(tuning.shutdown(), Duration::from_secs(12 * 60));
        let (tuning, issues) = read("wizard_shutdown_minutes = 2");
        assert!(issues.is_empty());
        assert_eq!(tuning.shutdown(), Duration::from_secs(2 * 60));
        // Refused when it does not, on the line it was taken from; the key follows the wait.
        let (tuning, issues) = read("wizard_shutdown_minutes = 5\nwizard_shutdown_wait_seconds = 600");
        assert_eq!(tuning.shutdown(), Duration::from_secs(11 * 60));
        assert_eq!(issues, vec![refused(1, "wizard_shutdown_minutes", "5", Refusal::Close { wait: 600, least: 11 }, 11)]);
        assert_eq!(tuning.changed(), vec![("wizard_shutdown_wait_seconds", 600), ("wizard_shutdown_minutes", 11)]);
        // Out of range is out of range, the key following all the same.
        let (tuning, issues) = read("wizard_shutdown_wait_seconds = 300\nwizard_shutdown_minutes = 1");
        assert_eq!(tuning.shutdown(), Duration::from_secs(6 * 60));
        assert_eq!(issues, vec![refused(2, "wizard_shutdown_minutes", "1", Refusal::Range { least: 2, most: 30 }, 6)]);
    }

    #[test]
    fn lines_read_as_the_consoles_and_what_is_not_taken_is_said_in_line_order() {
        let text = "\u{feff}# acsetup\n\n  wizard_watchdog_minutes = 7  \n[wizard]\nwizard_up = 30\nwizard_pause_minutes = 90\n# wizard_adopt_minutes = x\n";
        let (tuning, issues) = read(text);
        assert_eq!(tuning.watchdog(), Duration::from_secs(7 * 60));
        assert_eq!(tuning.pause(), Duration::from_secs(10 * 60));
        assert_eq!(tuning.adopt(), Duration::from_secs(15 * 60));
        assert_eq!(
            issues,
            vec![
                Issue::Malformed { path: PathBuf::from(PATH), line: 4 },
                Issue::Unknown { path: PathBuf::from(PATH), line: 5, key: "wizard_up".into() },
                refused(6, "wizard_pause_minutes", "90", Refusal::Range { least: 2, most: 60 }, 10),
            ]
        );
        // A comment after a value is part of the value, as in the console's file.
        let (_, issues) = read("wizard_up_minutes = 30 # half an hour");
        assert_eq!(issues, vec![refused(1, "wizard_up_minutes", "30 # half an hour", Refusal::Range { least: 20, most: 120 }, 25)]);
    }

    #[test]
    fn what_is_not_taken_names_the_file_the_line_the_key_the_range_and_what_is_used() {
        let said = refused(6, "wizard_pause_minutes", "90", Refusal::Range { least: 2, most: 60 }, 10).said();
        assert_eq!(said.zh, r"设置文件 X:\Wizard\acsetup.toml 第 6 行的 wizard_pause_minutes = 90 不是 2 到 60 分钟之间的整数，不收；本次用默认值 10 分钟。");
        assert_eq!(
            said.en,
            r"The settings file X:\Wizard\acsetup.toml, line 6: wizard_pause_minutes = 90 is not a whole number of minutes from 2 to 60, so it is not taken; this run uses 10 minutes, the default."
        );
        let said = refused(1, "wizard_folder_check_pause_ms", "50", Refusal::Range { least: 100, most: 2000 }, 300).said();
        assert!(said.zh.contains("不是 100 到 2000 毫秒之间的整数") && said.zh.ends_with("本次用默认值 300 毫秒。"), "{said}");
        let said = refused(1, "wizard_shutdown_minutes", "5", Refusal::Close { wait: 600, least: 11 }, 11).said();
        assert!(said.zh.contains("比 wizard_shutdown_wait_seconds 的 600 秒多不出一分钟") && said.zh.contains("至少要 11 分钟"), "{said}");
        assert!(said.zh.ends_with("本次用 11 分钟。"), "{said}");
        assert!(said.en.contains("beyond the 600 seconds of wizard_shutdown_wait_seconds") && said.en.ends_with("this run uses 11 minutes."), "{said}");
        let said = Issue::Unknown { path: PathBuf::from(PATH), line: 5, key: "wizard_up".into() }.said();
        assert!(said.zh.contains("第 5 行：向导没有 wizard_up 这个键") && said.en.contains("line 5: the wizard has no key wizard_up"), "{said}");
        let said = Issue::Malformed { path: PathBuf::from(PATH), line: 4 }.said();
        assert!(said.zh.contains("第 4 行不是「键 = 值」") && said.en.contains("line 4, is not \"key = value\""), "{said}");
        assert_eq!(unit("wizard_up_minutes"), Some(("分钟", "minutes")));
        assert_eq!(unit("wizard_lab_help_seconds"), Some(("秒", "seconds")));
        assert_eq!(unit("wizard_folder_check_pause_ms"), Some(("毫秒", "milliseconds")));
        assert_eq!(unit("wizard_up"), None);
    }

    #[test]
    fn the_usage_lists_every_key_with_its_default_and_range_from_the_table() {
        let text = help_text();
        assert!(text.starts_with("设置 / settings: acsetup.exe 旁边的 acsetup.toml"), "{text}");
        assert!(text.contains("\n      / acsetup.toml beside acsetup.exe"), "{text}");
        for entry in KEYS {
            let line = text.lines().find(|line| line.trim_start().starts_with(&format!("{} ", entry.key))).expect(entry.key);
            assert!(line.ends_with(&format!(" {}  ({}–{})", entry.default, entry.least, entry.most)), "{line}");
        }
        // The key's name padded to 30, then the default right-aligned in 4.
        assert!(text.contains(&format!("\n  wizard_up_minutes{}25  (20–120)\n", " ".repeat(16))), "{text}");
        assert!(text.ends_with("wizard_shutdown_minutes ≥ wizard_shutdown_wait_seconds + 60 s（取整到分钟 / in whole minutes）"), "{text}");
    }

    #[test]
    fn the_log_says_which_file_was_read_and_what_it_changed_or_that_there_is_none() {
        let path = PathBuf::from(PATH);
        let loaded = Loaded::of(path.clone(), Ok("wizard_up_minutes = 40\nwizard_pause_minutes = 0\n".to_owned()));
        let lines = loaded.log_lines();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].en, r"settings file read: X:\Wizard\acsetup.toml");
        assert_eq!(lines[1].en, "the settings file changes these waits: wizard_up_minutes = 40");
        assert!(lines[2].en.contains("line 2: wizard_pause_minutes = 0"), "{}", lines[2]);
        let untouched = Loaded::of(path.clone(), Ok("# nothing yet\n".to_owned()));
        assert_eq!(untouched.log_lines().iter().map(|said| said.en.as_str()).collect::<Vec<_>>(), [
            r"settings file read: X:\Wizard\acsetup.toml",
            "the settings file changes no wait",
        ]);
        // Missing: every default and no issue.
        let missing = Loaded::of(path.clone(), Err(io::Error::from(io::ErrorKind::NotFound)));
        assert_eq!((missing.read, &missing.tuning, missing.issues.len()), (false, &DEFAULT, 0));
        assert_eq!(missing.log_lines(), vec![Said::new(
            r"没有设置文件 X:\Wizard\acsetup.toml，所有等待都用默认值",
            r"no settings file X:\Wizard\acsetup.toml: every wait keeps its default",
        )]);
        // There but not read: every default, and said.
        let unread = Loaded::of(path, Err(io::Error::new(io::ErrorKind::InvalidData, "not UTF-8")));
        assert_eq!(unread.tuning, DEFAULT);
        assert_eq!(unread.log_lines().len(), 1);
        assert!(unread.log_lines()[0].zh.contains(r"设置文件 X:\Wizard\acsetup.toml 读不出（not UTF-8），所有等待都用默认值"));
        let nowhere = Loaded::no_folder("no module path".to_owned());
        assert_eq!((nowhere.path.as_ref(), &nowhere.tuning), (None, &DEFAULT));
        assert!(nowhere.log_lines()[0].en.starts_with("The folder of acsetup.exe is not known (no module path)"));
    }
}
