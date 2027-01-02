// SPDX-License-Identifier: GPL-3.0-only
//! The install, step by step (the UI channel's design, §3): checks that write nothing first —
//! the root, the install set, the plan, the emulators — then the steps that write, in order,
//! each heard as started, finished (with what it did), skipped (with why) or failed (with why).
//! A failed step stops the install; what was written stays as it is, and nothing is deleted.
//! The failure carries what the install left that a person stops or removes first ([`Left`],
//! [`cleanup`]).
//!
//! One thing is written before the install, and only for it: the Tools, laid into `<root>\tools`
//! for the phone page, whose device bridge (the root's own adb and Lab, the very ones the Runtime
//! will use) runs before "Install" ([`pre_lay_tools`]). An install whose request says so takes
//! them as its own ([`Request::pre_laid`]): its checks accept a root that holds that folder alone,
//! each file of it checked against the set before anything else is written; step 2 checks them
//! again and writes them no more; the log carries what was said when they were laid, at the time
//! it was said; and a failure counts them as written and names where they stay
//! ([`Left::pre_laid_tools`]). Without it, nothing changes: the root must be new or empty.
//!
//! The Lab's entries for agents and for people who use the Lab directly (`lab_entry`) are laid
//! when the options page ticks the developer declaration or the agent harness
//! ([`crate::plan::lab_entries`]); then nothing here differs from before. With neither ticked:
//! the last of the checks, before anything of the install is written, asks the set's own Lab
//! (`help adopt`) whether its `adopt` takes `--mcp`, laying the Tools for it first as the phone
//! page does when they are not laid yet (and taking them as laid before the install from then
//! on); a Lab that does not stops the install there, the entries never laid unasked. Step 2 then
//! leaves the Tools' two MCP programs out, step 10 runs `adopt --mcp false`, and what a failure
//! tells a person to do ([`cleanup`]) names no command line of the Lab. The Tools laid before
//! the install never hold the two programs, whatever is chosen later: step 2 lays them into the
//! same folder when the entries are chosen.
//!
//! A phone's instance is bound to its phone in step 7, between the configuration's candidate
//! (step 6) and its check (step 8), which fails a phone left without a binding
//! (`device_binding_missing`: a refusal of a Runtime before 0.12.205, a note of one from it, which
//! [`runtime::CheckConfig::unbound`] reads): the root's own Lab binds each by the device key the phone page
//! listed it with, under the same run's key salt ([`Request::key_salt`]), against the candidate
//! (`devices`). The bind writes in the state root `<root>\state`, which step 1 created empty: its
//! `private` folder and in it `device-bindings.json`, the one file that holds the phones'
//! serials, nothing else. No later step asks the state root to be empty (Runtime
//! `contracts/device-binding.md`, "Against a candidate configuration": check-config, adopt and
//! the first start each take a state root that holds only that file); a failure names what the
//! binds left there, every entry of `private` read back after each whatever it answered, and a
//! bind left running that may still write there ([`Left::bindings`]).
//!
//! The external programs the plan gives its applications (MAA: programs the person placed,
//! nothing downloaded; [`crate::runners`]) are attached in step 9, right after the check has put
//! the configuration in place and before the root is handed over, by the root's own Lab: asked
//! first whether its rows take what the step needs, it places the host the install set carries for
//! each game concerned (`external-runner host place`, into `<root>\runner-hosts`), which it can do
//! only in a root whose configuration names its state root, the reason the step comes after the
//! check; then, against a candidate, for each application its folder looked at (`inspect`), a plan
//! and the change carrying the plan's digest; then the candidate checked again. The candidate is
//! the file that holds the applications: the full configuration when the first start runs without
//! them, else a copy of the configuration in place, `actingd.config.json.part`, which then takes
//! its place (the root's own configuration is no candidate). Each change keeps the candidate as it
//! was beside it, `<candidate>.prev-<ms>`, in the root. A copy two applications name is refused by
//! the checks, before anything is written (`plan::runner_problems`, and here once more as the disk
//! resolves the folders).
//!
//! An application's standby package (`plan`, `config`) is written with the rest of its entry in
//! step 6.
//!
//! The order departs from the design in two places:
//!
//! - With instances and the first-start pause, the Runtime first starts with the same
//!   configuration without its instances, and the pause is set: a global pause stops no run
//!   already under way, so a Runtime started with its instances could dispatch before the pause
//!   holds. Step 15 then connects the instances in three parts, each answer checked: the formal
//!   close (`actingctl request-shutdown --wait 60`, `runtime_shutdown_completed`), the full
//!   configuration put in place by the Runtime's `config replace` while no Runtime runs
//!   (`runtime_running` false), and the installer's start again (`actinglab up`, exit 0, no
//!   post-start check of the failing class `fail`). The pause survives the close and is back
//!   before any instance is prepared. `config replace` on the running Runtime of a new root is
//!   refused on its `no_seeding` row although it swapped and restarted (`runtime`'s description,
//!   "Why the instances come by a close, a `config replace` and an `up`").
//! - The watchdog is installed last, after the start, the pause, the instances and the last
//!   read. It never starts a root that never started, nor one closed formally, nor one the
//!   installer is working on; it does start one whose last start ended in an error (Runtime
//!   `contracts/runtime-watchdog.md`, "Decision", rows 3, 5, 6 and 7a). Installed last, it cannot
//!   start again a Runtime whose start the install just reported failed, and an install that
//!   fails earlier leaves no task.
//!
//! The first-start pause is a promise of the options page, so no path lets a first start bring
//! the instances without it: a plan with instances that asks for the pause and leaves the
//! wizard's start out is refused (`plan_problems`), since only a running Runtime takes the
//! pause. Once a step fails, a Runtime of the root that may be running without a pause the
//! install confirmed ([`Pause`]) is closed formally before the failure is told; the failure says
//! whether it was closed, or how to close it by hand.
//!
//! Every command's answer is logged twice: its reading for people, as the window shows it, and
//! its whole stdout (up to 64 Ki characters) on a line of its own, so that a refusal's rows are
//! in the log and not only their count.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::archive::Archive;
use crate::config::{
    self, ConfigInput, ConfigInstance, HandsetInstance, CONFIG_FILE, CONFIG_PART, FULL_CONFIG, PACKAGES_DIR, STATE_DIR,
};
use crate::console;
use crate::devices;
use crate::digest::sha256_file;
use crate::key_salt::KeySalt;
use crate::lab_entry;
use crate::log::{unix_ms, InstallLog};
use crate::manifest::{ManifestFile, Program, MANIFEST_FILE};
use crate::mumu;
use crate::occupancy;
use crate::plan::{lab_entries, plan_problems, Plan};
use crate::platform;
use crate::root::{check_root, check_root_beside_tools, text_issues, RootIssue};
use crate::runners;
use crate::runtime::{self, FIRST_START_REASON};
use crate::set::{
    verify_set, PlacedFile, VerifiedBundle, VerifiedProgram, VerifiedSet, DIRECTML_LIBRARY, LICENSES_DIR, VISION_LICENSES_DIR,
};
use crate::text::{Lang, Said};
use crate::tuning;
use crate::winpath::{last_segment, strip_verbatim};

/// The steps that write, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Prepare,
    Programs,
    Vision,
    Packs,
    PackCheck,
    Config,
    /// The phones' instances bound to their phones (see the module's description).
    Phones,
    CheckConfig,
    /// The hosts placed and the external programs attached to their applications (see the
    /// module's description).
    Runners,
    Adopt,
    ConsoleSettings,
    Shortcuts,
    Start,
    Pause,
    Bind,
    Status,
    Watchdog,
}

impl Step {
    pub const ALL: [Step; 17] = [
        Step::Prepare,
        Step::Programs,
        Step::Vision,
        Step::Packs,
        Step::PackCheck,
        Step::Config,
        Step::Phones,
        Step::CheckConfig,
        Step::Runners,
        Step::Adopt,
        Step::ConsoleSettings,
        Step::Shortcuts,
        Step::Start,
        Step::Pause,
        Step::Bind,
        Step::Status,
        Step::Watchdog,
    ];

    /// 1 to 17.
    pub fn number(self) -> usize {
        Step::ALL.iter().position(|step| *step == self).map_or(0, |at| at + 1)
    }

    pub fn title(self) -> Said {
        match self {
            Step::Prepare => Said::new("建安装文件夹和日志", "Create the install folder and the log"),
            Step::Programs => Said::new("铺 Runtime、Tools 和监控台", "Lay out the Runtime, the Tools and the console"),
            Step::Vision => Said::new("放视觉文件", "Place the vision files"),
            Step::Packs => Said::new("铺标准包和随带的许可文件", "Lay out the standard packages and their licence files"),
            Step::PackCheck => Said::new("检查标准包", "Check the standard packages"),
            Step::Config => Said::new("生成配置", "Write the configuration"),
            Step::Phones => Said::new("绑定手机", "Bind the phones"),
            Step::Runners => Said::new(
                "放好外部程序的宿主，给应用接上外部程序（MAA）",
                "Place the external programs' hosts and attach the programs to their applications (MAA)",
            ),
            Step::CheckConfig => Said::new("用 Runtime 校验配置", "Check the configuration with the Runtime"),
            Step::Adopt => Said::new("交给 Runtime 的安装器接管", "Hand the root to the Runtime's installer"),
            Step::ConsoleSettings => Said::new("写监控台设置", "Write the console's settings"),
            Step::Shortcuts => Said::new("建快捷方式", "Create the shortcuts"),
            Step::Start => Said::new("启动 Runtime", "Start the Runtime"),
            Step::Pause => Said::new("首次启动先暂停所有应用", "Pause every application for the first start"),
            Step::Bind => Said::new(
                "接上应用：先停下 Runtime，换上带应用的配置，再启动",
                "Connect the applications: stop the Runtime, put the configuration with the applications in place, start it again",
            ),
            Step::Status => Said::new("确认 Runtime 在线", "Confirm the Runtime is online"),
            Step::Watchdog => Said::new("装看门狗（开机自动运行）", "Install the watchdog (start at logon)"),
        }
    }
}

/// What the install says as it goes.
#[derive(Debug, Clone)]
pub enum Event {
    Started(Step),
    Finished(Step, Said),
    Skipped(Step, Said),
    Failed(Step, Said),
    /// A line of what was done or found (also in the log).
    Line(Said),
    /// What the checks before the install just did, or which part of a step of several parts
    /// runs now (step 15's close, swap and start), in a person's words: no path, repository or
    /// commit (the `Line` beside it carries those, for the log and the command line). The
    /// window shows these as they come; nothing writes them down.
    Plain(Said),
    /// Bytes done of the current step's (or the set check's) total.
    Bytes { done: u64, total: u64 },
}

/// The first-start pause as the install last knew it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pause {
    /// Not asked for, or not set yet.
    #[default]
    None,
    /// Set, and no check since found it missing: a runtime fact the root's next start restores.
    Held,
    /// Set, then not confirmed: the start that brought the instances failed (its `pauses` check
    /// among what may have failed), or the last step found no first-start pause or a task under
    /// way. The Runtime may be playing the games.
    Unconfirmed,
}

/// What the install did that outlives its folder or keeps running: what a person stops or
/// removes before the folder can be deleted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Left {
    /// A Runtime of the root may be running: the wizard ran its start (a start that did not
    /// answer in time, or failed, may have left it running) and has not seen it closed since.
    pub running: bool,
    /// The wizard closed the Runtime it had started (`runtime_shutdown_completed`: step 15's
    /// formal close, or the close after a failure) and has not started it again.
    pub closed: bool,
    /// The close was the one after a failure ([`Run::stop_after_failure`]).
    pub stopped_on_failure: bool,
    /// The first-start pause.
    pub pause: Pause,
    /// The wizard ran `watchdog install`: the root's watchdog task may be registered.
    pub watchdog: bool,
    /// The shortcuts the wizard created.
    pub shortcuts: Vec<PathBuf>,
    /// Where the Tools the wizard laid before the install stay (`<root>\tools`,
    /// [`pre_lay_tools`]), when the install took them.
    pub pre_laid_tools: Option<PathBuf>,
    /// The phones' instances step 7 bound, by alias.
    pub phones: Vec<String>,
    /// `<root>\state\private` once step 7's binds made it, as read back after each bind whatever
    /// it answered.
    pub bindings_dir: Option<PathBuf>,
    /// Every entry in it as read back then (`read_dir`, no name looked for): the binding file,
    /// the `device-bindings.json.tmp` a write whose rename failed leaves (`devices`), whatever
    /// else; each may hold the phones' serials.
    pub bindings: Vec<PathBuf>,
    /// Why that folder could not be read back, when it could not: it may hold anything.
    pub bindings_unread: Option<String>,
    /// A bind past its time was left running ([`crate::child::OnTimeout::Leave`]): it may still
    /// write there.
    pub bind_left_running: bool,
    /// A host's placement or an external program's registration past its time was left running
    /// (step 9): it may still write in the root.
    pub runner_left_running: bool,
}

/// What a person does about what a failed install left, in order, each with the command or the
/// button that does it: stop the Runtime it started (the console's "Request Shutdown", or the
/// root's Lab's `shutdown --wait 60s`, the seconds the wizard's own close waits,
/// `wizard_shutdown_wait_seconds`), or, when the wizard closed it itself, that there is none
/// to stop; remove the watchdog task it registered (the root's Lab's `watchdog uninstall`), delete
/// the shortcuts it created; where the Tools it laid before the install stay, with what keeps their
/// folder from being deleted (the adb server the phone page's adb may have left running); what
/// the phones' binds left in the state root's `private` folder, each file as read back, which goes
/// with the folder and may hold the phones' serials, and a bind left running that may still write
/// there; an external runner's registration left running, which may still write in the root; then
/// delete the folder. Only what the install did is named.
///
/// Without the Lab's entries (`lab_entries` false: neither the developer declaration nor the
/// agent harness ticked) no command line of the Lab is named: the Runtime is stopped with the
/// console's button alone, and the watchdog's task is deleted in Windows' Task Scheduler, by the
/// name and description the Lab gives it (Runtime `contracts/runtime-watchdog.md` at 287d6987,
/// "Task", lines 486-489 and 500), which the console has no button for.
pub fn cleanup(root: &Path, left: &Left, lab_entries: bool) -> Vec<Said> {
    let root = strip_verbatim(&root.to_string_lossy()).trim_end_matches(['\\', '/']).to_owned();
    // #524 509y: the root's Lab, which acts on its own root with no `--root`.
    let actinglab = format!("\"{root}\\tools\\actinglab.exe\"");
    let mut steps = Vec::new();
    if left.running {
        // The wait the wizard's own close takes (`wizard_shutdown_wait_seconds`).
        let wait = runtime::shutdown_wait_word(tuning::get().shutdown_wait_seconds());
        let (zh, en) = if lab_entries {
            (
                format!("打开 {root}\\ui\\acui.exe 长按「请求关闭」，或者运行 {actinglab} shutdown --wait {wait}"),
                format!("open {root}\\ui\\acui.exe and hold \"Request Shutdown\", or run {actinglab} shutdown --wait {wait}"),
            )
        } else {
            (
                format!("打开 {root}\\ui\\acui.exe 长按「请求关闭」"),
                format!("open {root}\\ui\\acui.exe and hold \"Request Shutdown\""),
            )
        };
        steps.push(match left.pause {
            Pause::Held => Said::new(
                format!("ActingCommand 已经启动过，挂着首次暂停，可能还开着。先停下它：{zh}。"),
                format!("ActingCommand has been started, under the first-start pause, and may still be running. Stop it first: {en}."),
            ),
            Pause::Unconfirmed => Said::new(
                format!("ActingCommand 可能还开着，首次暂停没有确认，它可能已经在操作游戏。先停下它：{zh}。"),
                format!("ActingCommand may still be running, and its first-start pause is not confirmed: it may be playing the games already. Stop it first: {en}."),
            ),
            Pause::None => Said::new(
                format!("ActingCommand 可能还开着，而且没有暂停。先停下它：{zh}。"),
                format!("ActingCommand may still be running, and it is not paused. Stop it first: {en}."),
            ),
        });
    } else if left.closed {
        let (zh, en) = if left.stopped_on_failure {
            (
                "ActingCommand 已经停下了（安装没有通过，向导正式关闭了它），不用再停",
                "ActingCommand is already stopped (the install failed, and the wizard closed it formally), so there is nothing to stop",
            )
        } else {
            (
                "ActingCommand 已经停下了（向导换配置之前正式关闭了它），不用再停",
                "ActingCommand is already stopped (the wizard closed it formally before switching the configuration), so there is nothing to stop",
            )
        };
        steps.push(match left.pause {
            Pause::Held => Said::new(
                format!("{zh}；首次暂停记在它的运行记录里，下次启动时会先恢复。"),
                format!("{en}; the first-start pause is kept in its records and comes back first at its next start."),
            ),
            Pause::Unconfirmed => Said::new(
                format!("{zh}；首次暂停没有确认：下次启动以后，先在监控台看它是不是暂停着。"),
                format!("{en}; the first-start pause is not confirmed: after its next start, look in the console whether it is paused."),
            ),
            Pause::None => Said::new(format!("{zh}。"), format!("{en}.")),
        });
    }
    if left.watchdog {
        steps.push(if lab_entries {
            Said::new(
                format!("关掉开机自动运行（看门狗）：运行 {actinglab} watchdog uninstall。"),
                format!("Turn the automatic start (the watchdog) off: run {actinglab} watchdog uninstall."),
            )
        } else {
            watchdog_task_said(&root)
        });
    }
    if !left.shortcuts.is_empty() {
        let list: Vec<String> = left.shortcuts.iter().map(|path| path.display().to_string()).collect();
        steps.push(Said::new(
            format!("删掉向导建的快捷方式：{}。", list.join("、")),
            format!("Delete the shortcuts the wizard created: {}.", list.join(", ")),
        ));
    }
    if let Some(tools) = &left.pre_laid_tools {
        let tools = strip_verbatim(&tools.to_string_lossy());
        steps.push(Said::new(
            format!("向导在开始安装之前为手机页先铺的 Tools 工具（adb 和 Lab 在里面）留在 {tools}。删的时候如果提示文件被占用，是里面的 adb 还在后台开着：重启电脑以后再删。"),
            format!("The Tools the wizard laid for the phone page before the install (adb and the Lab among them) stay in {tools}. Should deleting them say a file is in use, the adb in them still runs in the background: restart the computer, then delete them."),
        ));
    }
    if left.bindings_dir.is_some() || left.bind_left_running {
        let private = left.bindings_dir.as_ref().map_or_else(
            || format!("{root}\\{STATE_DIR}\\{}", devices::PRIVATE_DIR),
            |dir| strip_verbatim(&dir.to_string_lossy()),
        );
        let (zh_bound, en_bound) = if left.phones.is_empty() {
            ("还没有手机绑上".to_owned(), "no phone was bound yet".to_owned())
        } else {
            (format!("已绑上 {}", left.phones.join("、")), format!("bound: {}", left.phones.join(", ")))
        };
        // What the folder holds as last read back: every entry, whatever its name (a binding
        // file, the `.tmp` of a write that failed), or why it could not be read.
        let list: Vec<String> = left.bindings.iter().map(|path| strip_verbatim(&path.to_string_lossy())).collect();
        let (mut zh, mut en) = match (&left.bindings_dir, &left.bindings_unread) {
            (None, _) => (
                format!("绑定手机还没有在 {private} 写下什么（{zh_bound}）。"),
                format!("Binding the phones wrote nothing in {private} yet ({en_bound})."),
            ),
            (Some(_), Some(why)) => (
                format!("绑定手机时建了 {private}（{zh_bound}），里面有什么读不出（{why}）。"),
                format!("Binding the phones created {private} ({en_bound}); what it holds cannot be read ({why})."),
            ),
            (Some(_), None) if list.is_empty() => (
                format!("绑定手机时建了 {private}（{zh_bound}），里面没有文件。"),
                format!("Binding the phones created {private} ({en_bound}), with no file in it."),
            ),
            (Some(_), None) => (
                format!("绑定手机时写下了 {}（{zh_bound}）。", list.join("、")),
                format!("Binding the phones left {} ({en_bound}).", list.join(", ")),
            ),
        };
        if left.bind_left_running {
            zh.push_str(&format!("有一次绑定超时后还留着在跑（向导没有终止它），它之后可能还会往 {private} 里写。"));
            en.push_str(&format!(
                " A bind that did not finish in time was left running (the wizard did not end it), and it may write in {private} later."
            ));
        }
        // A file there may hold the phones' serials: one listed, one that could not be read, one
        // a bind left running may still write.
        if !list.is_empty() || left.bindings_unread.is_some() || left.bind_left_running {
            zh.push_str(&format!("{private} 里的文件可能存着手机的序列号，不要发给别人。"));
            en.push_str(&format!(" The files in {private} may hold the phones' serials, so do not send them to anyone."));
        }
        zh.push_str("这些都在安装文件夹里面，随整个文件夹一起删掉。");
        en.push_str(" All of it lies inside the install folder and goes when the whole folder is deleted.");
        steps.push(Said::new(zh, en));
    }
    if left.runner_left_running {
        steps.push(Said::new(
            format!("有一次放外部程序宿主或登记外部程序超时后还留着在跑（向导没有终止它），它之后可能还会往 {root} 里写：等它结束，或者重启电脑以后，再删文件夹。"),
            format!("A placement of an external program's host or a registration of an external program that did not finish in time was left running (the wizard did not end it), and it may still write in {root}: wait for it to end, or restart the computer, before deleting the folder."),
        ));
    }
    steps.push(if steps.is_empty() {
        Said::new(
            format!("可以删除整个 {root} 文件夹，再重新运行向导。"),
            format!("The whole {root} folder may be deleted and the wizard run again."),
        )
    } else {
        Said::new(
            format!("做完上面几项，再删除整个 {root} 文件夹，就可以重新运行向导。"),
            format!("Then delete the whole {root} folder and run the wizard again."),
        )
    });
    steps
}

/// How a person turns the watchdog of the root `root` (as written for a person, no verbatim
/// prefix) off without the Lab's command line, which an install without the Lab's entries does
/// not show: its task deleted in Windows' Task Scheduler, found at the top of its library by the
/// beginning of the name the Lab gives it and by the root its description names (Runtime
/// `contracts/runtime-watchdog.md` at 287d6987, lines 486-489 and 500). The console has no button
/// for it: its settings page only reads the watchdog.
pub fn watchdog_task_said(root: &str) -> Said {
    Said::new(
        format!("关掉开机自动运行（看门狗）：打开 Windows 的「任务计划程序」，在「任务计划程序库」最上一层删掉名字以「ActingCommand Runtime watchdog」开头、说明里写着 {root} 的那一项任务。"),
        format!("Turn the automatic start (the watchdog) off: open Windows' Task Scheduler and, at the top of the Task Scheduler Library, delete the task whose name begins with \"ActingCommand Runtime watchdog\" and whose description names {root}."),
    )
}

/// The name of the console's shortcut for the root folder named `folder`: attempt 1 is the plain
/// name, each later one adds its number, for when a shortcut of that name is already there.
pub fn shortcut_name(lang: Lang, folder: &str, attempt: u32) -> String {
    let label = if attempt <= 1 { folder.to_owned() } else { format!("{folder} {attempt}") };
    match lang {
        Lang::Zh => format!("ActingCommand 监控台（{label}）.lnk"),
        Lang::En => format!("ActingCommand Console ({label}).lnk"),
    }
}

/// Why the install stopped: the step (`None` for the checks before anything is written), the
/// reason, the log when there is one, whether anything was written, and what was left.
#[derive(Debug, Clone)]
pub struct Failure {
    pub step: Option<Step>,
    pub reason: Said,
    pub log: Option<PathBuf>,
    pub wrote: bool,
    pub left: Left,
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.step {
            Some(step) => write!(
                formatter,
                "第 {} 步「{}」失败 / step {} \"{}\" failed: {}",
                step.number(),
                step.title().zh,
                step.number(),
                step.title().en,
                self.reason
            ),
            None => write!(formatter, "安装前的检查没有通过 / the checks before the install failed: {}", self.reason),
        }
    }
}

/// What an install asks for.
#[derive(Debug, Clone)]
pub struct Request {
    pub set_dir: PathBuf,
    pub root: PathBuf,
    pub plan: Plan,
    /// The Tools [`pre_lay_tools`] laid into `root` before the install, which the install takes
    /// as its own (see the module's description); `None`: the root must be new or empty.
    pub pre_laid: Option<PreLaid>,
    /// The run's key salt the phone page listed the phones with: step 7 hands the Lab the same
    /// one, so that each phone's device key ([`crate::plan::PlanHandset::device_key`]) finds its
    /// phone again. Required with phones; `None` without.
    pub key_salt: Option<KeySalt>,
}

/// The Tools laid into `<root>\tools` before the install ([`pre_lay_tools`]).
#[derive(Debug, Clone)]
pub struct PreLaid {
    /// The root they were laid into.
    pub root: PathBuf,
    /// `<root>\tools`.
    pub dir: PathBuf,
    /// The files laid, the manifest not counted (as step 2 counts them).
    pub files: usize,
    /// Their bytes.
    pub bytes: u64,
    /// The lines the install log is to carry, each with the time it was said (milliseconds
    /// since the Unix epoch): the log opens with the install, which writes them first.
    pub lines: Vec<(u128, String)>,
}

impl PreLaid {
    /// One more line for the install log, stamped now: what the phone page's device bridge,
    /// these Tools, answered before the install ([`PreLaid::lines`]).
    pub fn note(&mut self, line: &str) {
        self.lines.push((unix_ms(), line.to_owned()));
    }
}

/// Why [`pre_lay_tools`] stopped, and what it left; nothing is deleted.
#[derive(Debug, Clone)]
pub struct PreLayFailure {
    pub reason: Said,
    /// Whether anything was written: the root folder, `<root>\tools`, files in it.
    pub wrote: bool,
    /// `<root>\tools`, where whatever was laid stays.
    pub dir: PathBuf,
}

/// What [`pre_lay_tools`] says as it goes: each line also kept, stamped, for the install log.
struct Told<'a> {
    report: &'a mut dyn FnMut(Event),
    lines: Vec<(u128, String)>,
}

impl Told<'_> {
    fn say(&mut self, said: Said) {
        self.lines.push((unix_ms(), said.to_string()));
        (self.report)(Event::Line(said));
    }

    fn plain(&mut self, said: Said) {
        (self.report)(Event::Plain(said));
    }

    fn bytes(&mut self, done: u64, total: u64) {
        (self.report)(Event::Bytes { done, total });
    }
}

/// What the Tools are laid before the install for: the phone page's device bridge, the question
/// to the set's Lab whether it can leave the Lab's entries out (`lab_entry`), or the look at an
/// application's external program's folder (`runners`). The standby list uses a temporary root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaidFor {
    Phones,
    LabEntries,
    Runners,
    Standby,
}

/// Lays the Tools of the checked `set` into `<root>\tools` before the install: the one write
/// before "Install", for the phone page or for the question to the set's Lab (`laid_for`; see the
/// module's description). The root must be one the install could take, new or empty
/// ([`check_root`], with room for the Tools). The Tools zip is checked once more against the set
/// (the set's folder is not the wizard's, and its check was a while ago); then every file its
/// manifest lists but the two MCP programs ([`lab_entry::MCP_PROGRAMS`], which only the install
/// lays, and only with the Lab's entries) is unpacked as a new file and read back against its
/// manifest's size and SHA-256, as step 2 lays them, and the manifest after them. `report` hears
/// each line (kept for the log in [`PreLaid::lines`]), the same news in a person's words
/// ([`Event::Plain`]) and the bytes laid. A failure says what it left.
pub fn pre_lay_tools(
    set: &VerifiedSet,
    root: &Path,
    laid_for: LaidFor,
    report: &mut dyn FnMut(Event),
) -> Result<PreLaid, PreLayFailure> {
    let dir = root.join(Program::Tools.dir());
    let mut told = Told { report, lines: Vec::new() };
    let mut wrote = false;
    match lay_tools_early(set, root, &dir, laid_for, &mut told, &mut wrote) {
        Ok((files, bytes)) => Ok(PreLaid {
            root: root.to_path_buf(),
            dir,
            files,
            bytes,
            lines: told.lines,
        }),
        Err(reason) => Err(PreLayFailure { reason, wrote, dir }),
    }
}

/// [`pre_lay_tools`]'s work: the files and bytes laid; `wrote` set once anything is written.
fn lay_tools_early(
    set: &VerifiedSet,
    root: &Path,
    dir: &Path,
    laid_for: LaidFor,
    told: &mut Told<'_>,
    wrote: &mut bool,
) -> Result<(usize, u64), Said> {
    let verified = set.program(Program::Tools);
    let (plain, why) = match laid_for {
        LaidFor::Phones => (
            Said::new("正在把设备桥（adb 和 Lab）铺进安装位置……", "Laying the device bridge (adb and the Lab) into the install folder…"),
            Said::new(
                "开始安装之前先铺 Tools 工具（手机页的设备桥要用）",
                "the Tools laid before the install (the phone page's device bridge needs them)",
            ),
        ),
        LaidFor::LabEntries => (
            Said::new("正在把 Lab 铺进安装位置，好问它能不能不装那两个入口……", "Laying the Lab into the install folder, to ask it whether it can leave the two entries out…"),
            Said::new(
                "开始安装之前先铺 Tools 工具（要问安装集里的 Lab 能不能不装给智能体和人直接用的入口）",
                "the Tools laid before the install (the install set's Lab is to be asked whether it can leave out the entries for agents and for people)",
            ),
        ),
        LaidFor::Runners => (
            Said::new("正在把 Lab 铺进安装位置，好让它看看选的 MAA 文件夹……", "Laying the Lab into the install folder, for it to look at the MAA folder chosen…"),
            Said::new(
                "开始安装之前先铺 Tools 工具（要让安装集里的 Lab 看看应用的外部程序文件夹里是什么）",
                "the Tools laid before the install (the install set's Lab is to say what an application's external program's folder holds)",
            ),
        ),
        LaidFor::Standby => (
            Said::new("正在准备读取待机包……", "Preparing to list standby packages…"),
            Said::new("在临时文件夹里铺安装集的 Lab，读待机包列表", "the set's Lab laid in a temporary folder for the standby list"),
        ),
    };
    told.plain(plain);
    told.say(why.with(format!("{} → {}", verified.zip.display(), dir.display())));
    let issues = check_root(root, verified.bytes);
    if !issues.is_empty() {
        return Err(joined(issues.iter().map(RootIssue::said).collect()));
    }
    let entry = &set.set.runtime.tools_zip;
    let (sha256, size) = sha256_file(&verified.zip, &mut |_: u64| {})
        .map_err(|error| io_said("读不出 Tools zip", "the Tools zip cannot be read", &verified.zip, error))?;
    if size != entry.size || !sha256.eq_ignore_ascii_case(&entry.sha256) {
        return Err(Said::new(
            "Tools zip 与安装集不符（核对之后被改过）",
            "the Tools zip does not match the install set (it changed after the check)",
        )
        .with(format!("{}: expected {} bytes {}, found {size} bytes {sha256}", verified.zip.display(), entry.size, entry.sha256)));
    }
    told.say(Said::new("Tools zip 铺之前又核了一次 SHA-256", "the Tools zip's SHA-256 checked again before it is laid")
        .with(format!("{} {sha256}", entry.file)));
    let existed = root.exists();
    fs::create_dir_all(root).map_err(|error| io_said("建不了安装文件夹", "the install folder cannot be created", root, error))?;
    *wrote |= !existed;
    fs::create_dir(dir).map_err(|error| io_said("建不了文件夹", "the folder cannot be created", dir, error))?;
    *wrote = true;
    let mut archive = Archive::open(&verified.zip)?;
    // Never the MCP programs: only the install lays them, and only with the Lab's entries.
    let files = laid_files(Program::Tools, &verified.manifest.files, false);
    let total: u64 = files.iter().map(|file| file.size_bytes).sum();
    let mut done = 0u64;
    let mut count = 0usize;
    for file in files {
        done += lay_file(&mut archive, file, &under(dir, &file.path))?;
        count += 1;
        told.bytes(done, total);
    }
    archive.extract(MANIFEST_FILE, &dir.join(MANIFEST_FILE))?;
    told.say(Said::new("Tools 工具已在开始安装之前铺好并逐个核对", "the Tools laid out before the install and checked").with(format!(
        "{} ({count} files; not before the install: {})",
        dir.display(),
        lab_entry::MCP_PROGRAMS.join(", ")
    )));
    told.plain(match laid_for {
        LaidFor::Phones => Said::new("已铺好：设备桥（adb 和 Lab）", "Laid out: the device bridge (adb and the Lab)"),
        LaidFor::LabEntries | LaidFor::Runners | LaidFor::Standby => Said::new("已铺好：Lab", "Laid out: the Lab"),
    });
    Ok((count, done))
}

/// The files of `program` the install lays, in its manifest's order: all of them, but the
/// Tools' two MCP programs without the Lab's entries (`lab_entries` false; [`lab_entry::lays`]).
fn laid_files(program: Program, files: &[ManifestFile], lab_entries: bool) -> Vec<&ManifestFile> {
    files.iter().filter(|file| lab_entry::lays(program, &file.path, lab_entries)).collect()
}

/// What one entry below a folder is ([`entries_below`]).
enum Found {
    File,
    Folder,
    /// A link of any kind (a symbolic link, a junction), or what is neither file nor folder.
    Other,
}

/// Every entry below `dir`, each with its path relative to it (`/`-separated) and its own path;
/// a link is never followed.
fn entries_below(dir: &Path) -> Result<Vec<(String, PathBuf, Found)>, Said> {
    let unreadable = |path: &Path, error: io::Error| io_said("读不出文件夹", "the folder cannot be read", path, error);
    let mut found = Vec::new();
    let mut pending = vec![(String::new(), dir.to_path_buf())];
    while let Some((prefix, folder)) = pending.pop() {
        for entry in fs::read_dir(&folder).map_err(|error| unreadable(&folder, error))? {
            let entry = entry.map_err(|error| unreadable(&folder, error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            let path = entry.path();
            let kind = entry.file_type().map_err(|error| unreadable(&path, error))?;
            if kind.is_dir() {
                pending.push((relative.clone(), path.clone()));
                found.push((relative, path, Found::Folder));
            } else if kind.is_file() {
                found.push((relative, path, Found::File));
            } else {
                found.push((relative, path, Found::Other));
            }
        }
    }
    Ok(found)
}

/// Checks that `dir` holds the Tools of `verified` exactly as [`pre_lay_tools`] laid them: each
/// file the Tools lay before the install (every one but the two MCP programs,
/// [`lab_entry::MCP_PROGRAMS`], whose absence is what is expected), of its manifest's size and
/// SHA-256, the manifest as the zip holds it, and nothing else (no other file, an MCP program
/// among them, no folder that holds none of them, no link); names compared as Windows compares
/// them. Returns how many files and bytes, the manifest not counted; a problem names the file.
fn laid_tools(dir: &Path, verified: &VerifiedProgram) -> Result<(usize, u64), Said> {
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            return Err(Said::new("先铺的 tools 不是文件夹", "the tools laid before the install are no folder").with(dir.display()))
        }
        Err(error) => {
            return Err(io_said("先铺的 tools 不在了", "the tools laid before the install are not there", dir, error))
        }
    }
    // Each file expected, by its name as Windows compares it: the manifest's path, and its file
    // (`None` for the manifest itself).
    let mut expected: BTreeMap<String, (&str, Option<&ManifestFile>)> = laid_files(Program::Tools, &verified.manifest.files, false)
        .into_iter()
        .map(|file| (file.path.to_ascii_lowercase(), (file.path.as_str(), Some(file))))
        .collect();
    expected.insert(MANIFEST_FILE.to_ascii_lowercase(), (MANIFEST_FILE, None));
    let folders: BTreeSet<String> = expected
        .keys()
        .flat_map(|path| path.match_indices('/').map(|(at, _)| path[..at].to_owned()).collect::<Vec<_>>())
        .collect();
    let mut seen = BTreeSet::new();
    let mut count = 0usize;
    let mut bytes = 0u64;
    for (relative, path, found) in entries_below(dir)? {
        let key = relative.to_ascii_lowercase();
        let file = match found {
            Found::Folder if folders.contains(&key) => continue,
            Found::File if expected.contains_key(&key) && seen.insert(key.clone()) => expected[&key].1,
            // Never laid before the install: one there is not the wizard's.
            Found::File if lab_entry::is_mcp_program(&relative) => {
                return Err(Said::new(
                    "先铺的 tools 里有向导在开始安装之前从不铺的 MCP 程序",
                    "the tools laid before the install hold an MCP program the wizard never lays before the install",
                )
                .with(path.display()))
            }
            _ => {
                return Err(Said::new(
                    "先铺的 tools 里多出了清单没有的东西",
                    "the tools laid before the install hold something their manifest does not list",
                )
                .with(path.display()))
            }
        };
        let (sha256, size) = sha256_file(&path, &mut |_: u64| {})
            .map_err(|error| io_said("读不出先铺的文件", "a file laid before the install cannot be read", &path, error))?;
        let (want_size, want_sha256) = match file {
            Some(file) => (file.size_bytes, file.sha256.clone()),
            // The manifest lists no digest of its own: the zip's entry is the one laid.
            None => {
                let (zip_sha256, zip_size) = Archive::open(&verified.zip)?.hash(MANIFEST_FILE)?;
                (zip_size, zip_sha256)
            }
        };
        if size != want_size || !sha256.eq_ignore_ascii_case(&want_sha256) {
            return Err(Said::new(
                "先铺的 tools 里的文件与清单不符",
                "a file of the tools laid before the install does not match the manifest",
            )
            .with(format!("{}: expected {want_size} bytes {want_sha256}, found {size} bytes {sha256}", path.display())));
        }
        if file.is_some() {
            count += 1;
            bytes += size;
        }
    }
    if let Some((_, (missing, _))) = expected.iter().find(|(key, _)| !seen.contains(*key)) {
        return Err(Said::new(
            "先铺的 tools 少了清单列出的文件",
            "the tools laid before the install lack a file their manifest lists",
        )
        .with(under(dir, missing).display()));
    }
    Ok((count, bytes))
}

/// A finished install.
#[derive(Debug, Clone)]
pub struct Done {
    pub root: PathBuf,
    pub log: PathBuf,
    pub config: PathBuf,
    pub console: PathBuf,
    pub shortcuts: Vec<PathBuf>,
    pub started: bool,
    pub paused: bool,
    pub watchdog: bool,
    /// How many instances the configuration binds, the phones' among them.
    pub instances: usize,
    /// The phones' instances step 7 bound, by alias.
    pub phones: Vec<String>,
    /// The external programs step 9 attached, by application.
    pub runners: Vec<runners::Registered>,
    /// The standby package of each application that has one, by alias, as step 6 wrote it.
    pub standby: Vec<(String, String)>,
    /// Where each of those registrations kept the candidate as it was before it
    /// (`<candidate>.prev-<ms>`, in the root): files the install wrote and left.
    pub runner_backups: Vec<String>,
    /// What each step did, in order.
    pub summary: Vec<(Step, Said)>,
}

/// One instance as the configuration will bind it.
struct Bound {
    index: u16,
    alias: String,
    game: String,
    server: String,
    application_id: String,
    touch_backend: String,
    capture_backend: String,
    start_emulator: bool,
    standby_package: Option<String>,
}

/// One phone's instance as the configuration will name it and step 7 bind it.
struct Handset {
    alias: String,
    game: String,
    server: String,
    application_id: String,
    touch_backend: String,
    capture_backend: String,
    /// The phone's device key, as the phone page listed it.
    device_key: String,
    standby_package: Option<String>,
}

/// An external program to attach in step 9: the application, its game, and the program's folder.
struct Wanted {
    alias: String,
    game: String,
    home: String,
}

/// What the checks found, for the steps.
struct Checked {
    set: VerifiedSet,
    mumu_root: Option<String>,
    bound: Vec<Bound>,
    handsets: Vec<Handset>,
    runners: Vec<Wanted>,
    /// The Tools the checks laid to ask the set's Lab about its entries, when no page laid them
    /// before ([`ask_lab_entries`]): from then on as laid before the install.
    laid_now: bool,
}

struct Run<'a> {
    log: InstallLog,
    report: &'a mut dyn FnMut(Event),
    root: PathBuf,
    lang: Lang,
    wrote: bool,
    left: Left,
    summary: Vec<(Step, Said)>,
}

impl Run<'_> {
    fn say(&mut self, said: Said) -> Result<(), Said> {
        self.note(&said)?;
        (self.report)(Event::Line(said));
        Ok(())
    }

    /// A command's answer: `said` with [`runtime::Answer::reason`] to the log and whoever
    /// listens, then the answer's whole stdout ([`runtime::Answer::log_stdout`]) on a line of its
    /// own in the log only.
    fn answered(&mut self, said: Said, answer: &runtime::Answer) -> Result<(), Said> {
        self.say(said.with(answer.reason()))?;
        if let Some(stdout) = answer.log_stdout() {
            self.log
                .line(&format!("  {} stdout: {stdout}", answer.command))
                .map_err(|error| Said::new("日志写不进去", "the log cannot be written").with(error))?;
        }
        Ok(())
    }

    /// A line for the log only: what the step events already tell whoever listens.
    fn note(&mut self, said: &Said) -> Result<(), Said> {
        self.log
            .line(&said.to_string())
            .map_err(|error| Said::new("日志写不进去", "the log cannot be written").with(error))
    }

    fn fail(&mut self, step: Option<Step>, reason: Said) -> Failure {
        let line = match step {
            Some(step) => format!("FAILED step {} {}: {reason}", step.number(), step.title()),
            None => format!("FAILED checks: {reason}"),
        };
        // The failure is reported whether or not the log takes it.
        if let Err(error) = self.log.line(&line) {
            (self.report)(Event::Line(
                Said::new("日志写不进去", "the log cannot be written").with(error),
            ));
        }
        if let Some(step) = step {
            (self.report)(Event::Failed(step, reason.clone()));
        }
        self.stop_after_failure();
        Failure {
            step,
            reason,
            log: self.log.path().map(Path::to_path_buf),
            wrote: self.wrote,
            left: self.left.clone(),
        }
    }

    /// After a failure, a Runtime of the root that may be running without a pause the install
    /// confirmed ([`Pause::Held`]) is closed formally (`request-shutdown`, judged as step 15's
    /// close is): a failed install leaves no Runtime playing the games. A close that is refused
    /// or fails leaves `running` set, so the failure says how to stop it by hand ([`cleanup`]).
    fn stop_after_failure(&mut self) {
        if !self.left.running || self.left.pause == Pause::Held {
            return;
        }
        self.plain(Said::new(
            "安装没有通过，正在停下向导启动的 ActingCommand……",
            "The install failed; stopping the ActingCommand the wizard started…",
        ));
        let root = self.root.clone();
        let closed = runtime::request_shutdown(&root).and_then(|closed| {
            if let Err(error) = self.answered(Said::new("shutdown 答复", "shutdown answered"), &closed) {
                (self.report)(Event::Line(error));
            }
            runtime::judge_shutdown(closed.code, closed.line.as_ref()).map(|_| ()).map_err(|problem| problem.with(closed.reason()))
        });
        let said = match closed {
            Ok(()) => {
                self.left.running = false;
                self.left.closed = true;
                self.left.stopped_on_failure = true;
                Said::new("安装没有通过，向导已经停下它启动的 ActingCommand", "the install failed; the wizard closed the ActingCommand it started")
            }
            Err(problem) => Said::new(
                "安装没有通过，向导也没能停下它启动的 ActingCommand，请照下面的办法手工停",
                "the install failed, and the wizard could not close the ActingCommand it started; stop it by hand as below",
            )
            .with_said(&problem),
        };
        if let Err(error) = self.note(&said) {
            (self.report)(Event::Line(error));
        }
        (self.report)(Event::Line(said));
    }

    /// Runs one step: heard as started, then finished with its summary, or failed. The log
    /// gets a line at each end; listeners hear the events alone, so nothing is said twice.
    fn step(&mut self, step: Step, work: impl FnOnce(&mut Self) -> Result<Said, Said>) -> Result<(), Failure> {
        (self.report)(Event::Started(step));
        if let Err(reason) = self.note(&Said::new(
            format!("开始第 {} 步：{}", step.number(), step.title().zh),
            format!("step {} begins: {}", step.number(), step.title().en),
        )) {
            return Err(self.fail(Some(step), reason));
        }
        match work(&mut *self) {
            Ok(summary) => {
                if let Err(reason) = self.note(&Said::new(
                    format!("第 {} 步完成：{}", step.number(), summary.zh),
                    format!("step {} done: {}", step.number(), summary.en),
                )) {
                    return Err(self.fail(Some(step), reason));
                }
                self.summary.push((step, summary.clone()));
                (self.report)(Event::Finished(step, summary));
                Ok(())
            }
            Err(reason) => Err(self.fail(Some(step), reason)),
        }
    }

    fn skip(&mut self, step: Step, why: Said) -> Result<(), Failure> {
        if let Err(reason) = self.note(&Said::new(
            format!("跳过第 {} 步「{}」：{}", step.number(), step.title().zh, why.zh),
            format!("step {} \"{}\" skipped: {}", step.number(), step.title().en, why.en),
        )) {
            return Err(self.fail(Some(step), reason));
        }
        (self.report)(Event::Skipped(step, why));
        Ok(())
    }

    fn bytes(&mut self, done: u64, total: u64) {
        (self.report)(Event::Bytes { done, total });
    }

    fn plain(&mut self, said: Said) {
        (self.report)(Event::Plain(said));
    }
}

/// `base` joined with a `/`-separated relative path.
fn under(base: &Path, relative: &str) -> PathBuf {
    relative.split('/').fold(base.to_path_buf(), |path, segment| path.join(segment))
}

fn io_said(zh: &str, en: &str, path: &Path, error: io::Error) -> Said {
    Said::new(zh, en).with(format!("{}: {error}", path.display()))
}

/// Installs `request` (see the module's description); `report` hears every event.
pub fn install(request: &Request, report: &mut dyn FnMut(Event)) -> Result<Done, Failure> {
    let mut run = Run {
        log: InstallLog::pending(),
        report,
        root: request.root.clone(),
        lang: request.plan.lang(),
        wrote: false,
        left: Left::default(),
        summary: Vec::new(),
    };
    if let Some(pre_laid) = &request.pre_laid {
        // Written before the install began: the failure counts it and says where it stays, and
        // the log, once open, carries first what was said as it was laid.
        run.wrote = true;
        run.left.pre_laid_tools = Some(pre_laid.dir.clone());
        for (at, line) in &pre_laid.lines {
            if let Err(error) = run.log.earlier(*at, line) {
                let reason = Said::new("日志写不进去", "the log cannot be written").with(error);
                return Err(run.fail(None, reason));
            }
        }
    }
    // The wizard's settings file: which one was read and the waits it changed, or that there is
    // none, and whatever of it could not be taken (`tuning`); the log only, as the window's first
    // page and the command line have said it.
    for line in tuning::log_lines() {
        if let Err(reason) = run.note(&line) {
            return Err(run.fail(None, reason));
        }
    }
    let checked = match check(request, &mut run) {
        Ok(checked) => checked,
        Err(reason) => return Err(run.fail(None, reason)),
    };
    let plan = &request.plan;
    let root = request.root.clone();
    let started = plan.options.start_after_install;
    let paused = started && plan.options.pause_first_start;
    // The Lab's entries for agents and for people (`lab_entry`): with neither box ticked the
    // checks have asked the set's Lab, which can leave them out.
    let entries = lab_entries(&plan.options);
    // The Tools laid before the install: by the phone page, or by the checks to ask the Lab.
    let pre_laid = request.pre_laid.is_some() || checked.laid_now;
    // The Runtime starts without its instances, the phones' among them, which come once the
    // pause holds.
    let staged = paused && !(checked.bound.is_empty() && checked.handsets.is_empty());
    let aliases: Vec<String> = checked
        .bound
        .iter()
        .map(|bound| bound.alias.clone())
        .chain(checked.handsets.iter().map(|handset| handset.alias.clone()))
        .collect();

    run.step(Step::Prepare, |run| prepare(run))?;
    run.step(Step::Programs, |run| lay_programs(run, &checked.set, pre_laid, entries))?;
    run.step(Step::Vision, |run| place_vision(run, &checked.set))?;
    run.step(Step::Packs, |run| lay_packs(run, &checked.set, &plan.games))?;
    run.step(Step::PackCheck, |run| check_packs(run, &plan.games))?;
    let mut part = PathBuf::new();
    run.step(Step::Config, |run| {
        let (path, summary) = write_config(run, &checked)?;
        part = path;
        Ok(summary)
    })?;
    match (checked.handsets.is_empty(), request.key_salt.as_ref()) {
        (true, _) => run.skip(Step::Phones, Said::new("没有手机实例", "no phone's instance"))?,
        (false, Some(salt)) => run.step(Step::Phones, |run| bind_phones(run, &part, &checked.handsets, salt))?,
        // The checks refuse phones without the salt; should one get here, it fails loud.
        (false, None) => run.step(Step::Phones, |_| Err(no_key_salt()))?,
    }
    let config_path = root.join(CONFIG_FILE);
    let full_path = staged.then(|| root.join(FULL_CONFIG));
    run.step(Step::CheckConfig, |run| {
        check_config(run, &part, &config_path, checked.mumu_root.is_some(), full_path.as_deref())
    })?;
    let mut runners = Vec::new();
    let mut runner_backups = Vec::new();
    if checked.runners.is_empty() {
        run.skip(Step::Runners, Said::new("没有给应用选外部程序", "no application was given an external program"))?;
    } else {
        // The file that holds the applications: the full configuration while the first start runs
        // without them, else the configuration in place, by a copy.
        let candidate = match &full_path {
            Some(full) => Candidate::Full(full.clone()),
            None => Candidate::Copy { live: config_path.clone(), part: part.clone() },
        };
        run.step(Step::Runners, |run| {
            let attached = attach_runners(run, &checked.set, &checked.runners, &candidate)?;
            runners = attached.runners;
            runner_backups = attached.backups;
            Ok(attached.summary)
        })?;
    }
    run.step(Step::Adopt, |run| adopt(run, entries))?;
    run.step(Step::ConsoleSettings, |run| {
        let developer = plan.options.developer;
        let harness = plan.options.agent_harness;
        let path = console::write_settings(&run.root, run.lang, developer, harness)?;
        Ok(match (developer, harness) {
            (false, false) => Said::new("已写", "written"),
            (true, false) => Said::new("已写，带开发者声明", "written, with the developer declaration"),
            (false, true) => Said::new("已写，带智能体 harness", "written, with the agent harness"),
            (true, true) => Said::new("已写，带开发者声明和智能体 harness", "written, with the developer declaration and the agent harness"),
        }
        .with(path.display()))
    })?;
    if plan.options.desktop_shortcut || plan.options.start_menu_shortcut {
        run.step(Step::Shortcuts, |run| make_shortcuts(run, plan))?;
    } else {
        run.skip(Step::Shortcuts, Said::new("没有勾选", "not chosen"))?;
    }
    if started {
        run.step(Step::Start, |run| start(run))?;
    } else {
        run.skip(Step::Start, Said::new("没有勾选「装完就启动」", "\"start after install\" was not chosen"))?;
    }
    if paused {
        run.step(Step::Pause, |run| pause(run))?;
    } else if plan.options.pause_first_start {
        run.skip(Step::Pause, Said::new("向导没有启动 Runtime", "the wizard did not start the Runtime"))?;
    } else {
        run.skip(Step::Pause, Said::new("没有勾选", "not chosen"))?;
    }
    match &full_path {
        Some(full) => run.step(Step::Bind, |run| bind(run, full, aliases.len()))?,
        None if aliases.is_empty() => run.skip(Step::Bind, Said::new("没有应用", "no application"))?,
        None => run.skip(
            Step::Bind,
            Said::new(
                format!("应用已随第 {} 步的配置就位", Step::CheckConfig.number()),
                format!("the applications came with the configuration of step {}", Step::CheckConfig.number()),
            ),
        )?,
    }
    if started {
        run.step(Step::Status, |run| status(run, paused, &aliases))?;
    } else {
        run.skip(Step::Status, Said::new("向导没有启动 Runtime", "the wizard did not start the Runtime"))?;
    }
    if plan.options.watchdog {
        run.step(Step::Watchdog, |run| watchdog(run))?;
    } else {
        run.skip(Step::Watchdog, Said::new("没有勾选（默认关）", "not chosen (off by default)"))?;
    }
    let log = run.log.path().map(Path::to_path_buf).unwrap_or_else(|| root.join(crate::log::LOG_FILE));
    // The log only: the caller says the end itself, from `Done`. A log that takes no more
    // lines now changes nothing of an install that is complete.
    let _ = run.note(&Said::new("安装完成", "the install is complete").with(root.display()));
    Ok(Done {
        console: root.join("ui").join("acui.exe"),
        config: config_path,
        log,
        shortcuts: run.left.shortcuts.clone(),
        started,
        paused,
        watchdog: plan.options.watchdog,
        instances: aliases.len(),
        phones: run.left.phones.clone(),
        runners,
        runner_backups,
        standby: standby_of(&checked),
        summary: run.summary,
        root,
    })
}

/// Why phones cannot be bound without the run's key salt.
fn no_key_salt() -> Said {
    Said::new(
        "这次安装没有列手机时用的那把设备键盐，绑不了手机：手机只能在向导窗口里列出并在同一次运行里装上",
        "this install has no key salt the phones were listed with, so no phone can be bound: phones are listed and installed in one run of the wizard's window",
    )
}

/// The checks before anything is written (but the Tools laid before the install,
/// [`Request::pre_laid`]).
fn check(request: &Request, run: &mut Run<'_>) -> Result<Checked, Said> {
    let plan = &request.plan;
    run.say(Said::new("安装开始", "install begins").with(format!(
        "{} → {}",
        request.set_dir.display(),
        request.root.display()
    )))?;
    let issues = text_issues(&request.root.to_string_lossy());
    if !issues.is_empty() {
        return Err(joined(issues.iter().map(|issue| issue.said()).collect()));
    }
    if let Some(pre_laid) = &request.pre_laid {
        if pre_laid.root != request.root {
            return Err(Said::new(
                "先铺的 Tools 在另一个文件夹里，不是这次要装的位置",
                "the Tools laid before the install are in another folder than this install's",
            )
            .with(format!("{}, {}", pre_laid.dir.display(), request.root.display())));
        }
    }
    // A phone is found again in step 7 by the key the phone page listed it with, under the same
    // salt: without the salt none can be, which is said before anything is written.
    if !plan.handsets.is_empty() && request.key_salt.is_none() {
        let aliases: Vec<&str> = plan.handsets.iter().map(|handset| handset.alias.as_str()).collect();
        return Err(no_key_salt().with(aliases.join(", ")));
    }
    let set = {
        let report = &mut *run.report;
        let log = &mut run.log;
        let mut failed_log: Option<io::Error> = None;
        let verified = verify_set(&request.set_dir, &mut |event: Event| {
            if let Event::Line(said) = &event {
                if let Err(error) = log.line(&said.to_string()) {
                    failed_log.get_or_insert(error);
                }
            }
            report(event);
        });
        if let Some(error) = failed_log {
            return Err(Said::new("日志写不进去", "the log cannot be written").with(error));
        }
        verified?
    };
    let problems = plan_problems(plan, &set.games());
    if !problems.is_empty() {
        return Err(joined(problems));
    }
    let needed = set.space_needed(&plan.games);
    let tools = set.program(Program::Tools);
    let issues = match &request.pre_laid {
        None => check_root(&request.root, needed),
        // The Tools laid before the install are on the disk already, but the MCP programs: those
        // bytes less to find room for.
        Some(pre_laid) => check_root_beside_tools(&request.root, needed.saturating_sub(pre_laid.bytes)),
    };
    if !issues.is_empty() {
        let pre_laid = request.pre_laid.is_some();
        return Err(joined(
            issues
                .iter()
                .map(|issue| match issue {
                    RootIssue::NotEmpty if pre_laid => Said::new(
                        "安装位置里除了向导在开始安装之前先铺的 tools，还有别的东西",
                        "the install folder holds something besides the tools the wizard laid before the install",
                    ),
                    issue => issue.said(),
                })
                .collect(),
        ));
    }
    if request.pre_laid.is_some() {
        let dir = request.root.join(Program::Tools.dir());
        run.plain(Said::new("正在核对开始安装之前先铺的 Tools……", "Checking the Tools laid before the install…"));
        let (count, _) = laid_tools(&dir, tools)?;
        run.say(Said::new(
            "安装位置里只有向导在开始安装之前先铺的 Tools，逐个核过，都与安装集一致",
            "the install folder holds only the Tools the wizard laid before the install, each file checked against the install set",
        )
        .with(format!("{} ({count} files)", dir.display())))?;
    }
    run.say(Said::new("安装位置可用", "the install folder is usable").with(request.root.display()))?;
    run.plain(Said::new("已核对：安装位置可以用", "Checked: the install folder can be used"));

    let mut mumu_root = plan.mumu_root.clone();
    if !plan.instances.is_empty() {
        run.plain(Said::new("正在核对模拟器……", "Checking the emulators…"));
        let mut lines = Vec::new();
        let given = plan.mumu_root.as_deref().map(Path::new);
        let discovery = mumu::discover(given, tuning::get().mumu_query(), &mut |said: Said| lines.push(said));
        let scanned = occupancy::scan(&mut |said: Said| lines.push(said));
        for line in lines {
            run.say(line)?;
        }
        if let Some(problem) = discovery.problem {
            return Err(problem);
        }
        let Some(found) = discovery.found else {
            return Err(Said::new("没找到 MuMu 模拟器", "no MuMu emulator was found"));
        };
        mumu_root = Some(strip_verbatim(&found.root.to_string_lossy()));
        run.say(Said::new("MuMu 里的模拟器", "the emulators in MuMu").with(
            discovery
                .instances
                .iter()
                .map(|instance| {
                    let port = instance.adb_port.map_or_else(String::new, |port| format!(" adb {port}"));
                    format!("#{} {}{}{port}", instance.index, instance.name, if instance.running { " (running)" } else { "" })
                })
                .collect::<Vec<_>>()
                .join(", "),
        ))?;
        for wanted in &plan.instances {
            let Some(instance) = discovery.instances.iter().find(|instance| instance.index == wanted.index) else {
                return Err(Said::new(
                    format!("MuMu 里没有序号为 {} 的模拟器", wanted.index),
                    format!("MuMu has no emulator with index {}", wanted.index),
                ));
            };
            if let Some((other, alias)) = occupancy::used_by(&scanned, instance) {
                let whose = other.name();
                if !wanted.confirmed_in_use {
                    return Err(Said::new(
                        format!(
                            "模拟器 #{}「{}」已被别的 ActingCommand 用着（{whose}，别名 {alias}）；确定要用就在计划里写 confirmed_in_use",
                            instance.index, instance.name
                        ),
                        format!(
                            "emulator #{} \"{}\" is in use by another ActingCommand ({whose}, alias {alias}); to take it anyway the plan says confirmed_in_use",
                            instance.index, instance.name
                        ),
                    ));
                }
                run.say(Said::new("确认过：使用另一套正在用的模拟器", "confirmed: an emulator another installation uses is taken")
                    .with(format!("#{} ({whose}, {alias})", instance.index)))?;
            }
        }
    }

    let mut bound = Vec::new();
    for wanted in &plan.instances {
        let game = set
            .bundle(&wanted.game)
            .map(|bundle| &bundle.game)
            .ok_or_else(|| Said::new("安装集里没有这个游戏", "the install set has no such game").with(&wanted.game))?;
        let server = game
            .server(&wanted.server)
            .ok_or_else(|| Said::new("这个游戏没有这个区服", "the game has no such server").with(&wanted.server))?;
        bound.push(Bound {
            index: wanted.index,
            alias: wanted.alias.clone(),
            game: wanted.game.clone(),
            server: wanted.server.clone(),
            application_id: server.application_id.clone(),
            touch_backend: wanted.touch_backend.clone(),
            capture_backend: wanted.capture_backend.clone(),
            start_emulator: wanted.start_emulator,
            standby_package: wanted.standby_package.clone(),
        });
    }
    let mut handsets = Vec::new();
    for wanted in &plan.handsets {
        let game = set
            .bundle(&wanted.game)
            .map(|bundle| &bundle.game)
            .ok_or_else(|| Said::new("安装集里没有这个游戏", "the install set has no such game").with(&wanted.game))?;
        let server = game
            .server(&wanted.server)
            .ok_or_else(|| Said::new("这个游戏没有这个区服", "the game has no such server").with(&wanted.server))?;
        handsets.push(Handset {
            alias: wanted.alias.clone(),
            game: wanted.game.clone(),
            server: wanted.server.clone(),
            application_id: server.application_id.clone(),
            touch_backend: wanted.touch_backend.clone(),
            capture_backend: wanted.capture_backend.clone(),
            device_key: wanted.device_key.clone(),
            standby_package: wanted.standby_package.clone(),
        });
    }
    if !handsets.is_empty() {
        run.say(Said::new("手机实例（安装时绑定）", "phones' instances (bound during the install)").with(
            handsets
                .iter()
                .map(|handset| format!("{} {}", handset.alias, handset.device_key))
                .collect::<Vec<_>>()
                .join(", "),
        ))?;
    }
    let runners = wanted_runners(run, &set, plan)?;
    // Last, once every read-only check passed: without the Lab's entries, whether the set's Lab
    // can leave them out.
    let laid_now = if lab_entries(&plan.options) {
        false
    } else {
        ask_lab_entries(run, &set, request)?
    };
    Ok(Checked {
        set,
        mumu_root,
        bound,
        handsets,
        runners,
        laid_now,
    })
}

/// The external programs of the plan, before anything is written: each application's game (the
/// plan's rules made sure the application is the plan's, one folder each, no copy named twice by
/// its name); each folder there and a folder, and no copy named twice as the disk resolves them
/// (another spelling, a link: [`crate::plan::copy_taken`], the Runtime's own rule,
/// `install-cli.md:2922-2932`); whether the set carries the host of each game, said in the log
/// (without one, only a declaration beside the program's folder can say what it is).
fn wanted_runners(run: &mut Run<'_>, set: &VerifiedSet, plan: &Plan) -> Result<Vec<Wanted>, Said> {
    let mut wanted: Vec<Wanted> = Vec::new();
    let mut resolved: Vec<(String, PathBuf)> = Vec::new();
    for runner in &plan.runners {
        let game = plan
            .instances
            .iter()
            .find(|instance| instance.alias == runner.instance)
            .map(|instance| instance.game.clone())
            .or_else(|| plan.handsets.iter().find(|handset| handset.alias == runner.instance).map(|handset| handset.game.clone()))
            .ok_or_else(|| {
                Said::new("外部程序要接给计划里的一个应用，计划里没有这个应用", "an external program is given to an application of the plan, and the plan has no such application")
                    .with(&runner.instance)
            })?;
        let home = Path::new(&runner.home);
        let canonical = fs::canonicalize(home).map_err(|error| {
            io_said("找不到外部程序的文件夹", "the external program's folder cannot be found", home, error).with(&runner.instance)
        })?;
        if !canonical.is_dir() {
            return Err(Said::new("外部程序的文件夹不是文件夹", "the external program's folder is no folder").with(format!("{}: {}", runner.instance, runner.home)));
        }
        let key = strip_verbatim(&canonical.to_string_lossy());
        if let Some((first, _)) = resolved.iter().find(|(_, other)| crate::plan::same_copy(&strip_verbatim(&other.to_string_lossy()), &key)) {
            return Err(crate::plan::copy_taken(first, &runner.instance, &runner.home));
        }
        resolved.push((runner.instance.clone(), canonical));
        let carried = match set.host(&game) {
            Some((zip, _)) => format!("the set's host {}", zip.display()),
            None => "no host in the set: only a declaration beside the folder can say what the program is".to_owned(),
        };
        run.say(Said::new("外部程序（安装时接给应用）", "external program (attached during the install)").with(format!(
            "{} ({game}) ← {}; {carried}",
            runner.instance, runner.home
        )))?;
        wanted.push(Wanted { alias: runner.instance.clone(), game, home: runner.home.clone() });
    }
    Ok(wanted)
}

/// The last of the checks without the Lab's entries (see the module's description): the set's
/// Lab, from the Tools laid before the install, asked `help adopt` ([`lab_entry::ask`]). Tools
/// not laid yet are laid first as the phone page lays them ([`LaidFor::LabEntries`]), which is
/// written before the install and counted so ([`Left::pre_laid_tools`]); whether it laid them.
/// A Lab whose `adopt` does not take `--mcp` stops the install here
/// ([`lab_entry::cannot_leave_out`]).
fn ask_lab_entries(run: &mut Run<'_>, set: &VerifiedSet, request: &Request) -> Result<bool, Said> {
    let root = &request.root;
    let laid_now = request.pre_laid.is_none();
    if laid_now {
        let dir = root.join(Program::Tools.dir());
        let mut wrote = false;
        let (laid, lines) = {
            let mut told = Told { report: &mut *run.report, lines: Vec::new() };
            let laid = lay_tools_early(set, root, &dir, LaidFor::LabEntries, &mut told, &mut wrote);
            (laid, told.lines)
        };
        if wrote {
            run.wrote = true;
            run.left.pre_laid_tools = Some(dir);
        }
        for (at, line) in &lines {
            run.log
                .earlier(*at, line)
                .map_err(|error| Said::new("日志写不进去", "the log cannot be written").with(error))?;
        }
        laid?;
    }
    run.plain(Said::new(
        "正在问安装集里的 Lab 能不能不装给智能体和人直接用的入口……",
        "Asking the install set's Lab whether it can leave out the entries for agents and for people…",
    ));
    let asked = lab_entry::ask(root)?;
    run.answered(Said::new("help adopt 答复", "help adopt answered"), &asked.answer)?;
    if !asked.takes_mcp {
        return Err(lab_entry::cannot_leave_out().with(asked.answer.reason()));
    }
    run.say(
        Said::new(
            "安装集里的 Lab 能不装给智能体和人直接用的入口（它的 adopt 认 --mcp）：这两个程序不铺，接管时用 adopt --mcp false",
            "the install set's Lab can leave out the entries for agents and for people (its adopt takes --mcp): the two programs are not laid, and the root is adopted with adopt --mcp false",
        )
        .with(lab_entry::MCP_PROGRAMS.join(", ")),
    )?;
    Ok(laid_now)
}

fn joined(problems: Vec<Said>) -> Said {
    let zh: Vec<String> = problems.iter().map(|problem| problem.zh.clone()).collect();
    let en: Vec<String> = problems.iter().map(|problem| problem.en.clone()).collect();
    Said::new(zh.join("；"), en.join("; "))
}

fn prepare(run: &mut Run<'_>) -> Result<Said, Said> {
    let root = run.root.clone();
    fs::create_dir_all(&root).map_err(|error| io_said("建不了安装文件夹", "the install folder cannot be created", &root, error))?;
    run.wrote = true;
    run.log
        .open(&root)
        .map_err(|error| io_said("建不了日志", "the log cannot be created", &root, error))?;
    for name in [STATE_DIR, PACKAGES_DIR] {
        let dir = root.join(name);
        fs::create_dir(&dir).map_err(|error| io_said("建不了文件夹", "the folder cannot be created", &dir, error))?;
    }
    let log = run.log.path().map(Path::to_path_buf).unwrap_or_default();
    Ok(Said::new("已建", "created").with(format!("{}, state, packages; log {}", root.display(), log.display())))
}

/// The manifest's `file` of `archive` unpacked to `target`, a new file, then read back against
/// the manifest's size and SHA-256; returns its size.
fn lay_file(archive: &mut Archive, file: &ManifestFile, target: &Path) -> Result<u64, Said> {
    let written = archive.extract(&file.path, target)?;
    let (sha256, size) = sha256_file(target, &mut |_: u64| {})
        .map_err(|error| io_said("读不回刚写的文件", "the file just written cannot be read back", target, error))?;
    if written != file.size_bytes || size != file.size_bytes || !sha256.eq_ignore_ascii_case(&file.sha256) {
        return Err(Said::new("写出的文件与清单不符", "the file written does not match the manifest").with(format!(
            "{}: expected {} bytes {}, found {size} bytes {sha256}",
            target.display(),
            file.size_bytes,
            file.sha256
        )));
    }
    Ok(size)
}

/// Step 2: each program's files laid into its folder and read back, the Tools' two MCP programs
/// left out without the Lab's entries (`lab_entries` false; [`laid_files`]). With `pre_laid`, the
/// Tools are there already ([`pre_lay_tools`], never with the MCP programs): checked again file
/// by file ([`laid_tools`]) and written no more; a file that differs, one too many or one missing
/// fails the step, named. With the Lab's entries the MCP programs are then laid beside them, each
/// read back as any other.
fn lay_programs(run: &mut Run<'_>, set: &VerifiedSet, pre_laid: bool, lab_entries: bool) -> Result<Said, Said> {
    let total: u64 = Program::ALL
        .iter()
        .flat_map(|program| laid_files(*program, &set.program(*program).manifest.files, lab_entries))
        .map(|file| file.size_bytes)
        .sum();
    let mut done = 0u64;
    let mut counts = Vec::new();
    for program in Program::ALL {
        let verified = set.program(program);
        let dir = run.root.join(program.dir());
        if pre_laid && program == Program::Tools {
            let (count, bytes) = laid_tools(&dir, verified)?;
            done += bytes;
            run.bytes(done, total);
            run.say(
                Said::new(
                    "Tools 工具已在开始安装之前先铺，逐个核过，不再写",
                    "the Tools were laid before the install: each file checked again, none written again",
                )
                .with(format!("{} ({count} files)", dir.display())),
            )?;
            let mut line = format!("{} {count} (laid before the install, checked)", program.dir());
            // Never laid before the install: laid now, when the Lab's entries are.
            let entries: Vec<&ManifestFile> = verified
                .manifest
                .files
                .iter()
                .filter(|file| lab_entries && lab_entry::is_mcp_program(&file.path))
                .collect();
            if !entries.is_empty() {
                let mut archive = Archive::open(&verified.zip)?;
                for file in &entries {
                    done += lay_file(&mut archive, file, &under(&dir, &file.path))?;
                    run.bytes(done, total);
                }
                let names: Vec<&str> = entries.iter().map(|file| file.path.as_str()).collect();
                run.say(
                    Said::new(
                        "给智能体和人直接用 Lab 的入口已铺进先铺的 Tools 并核对",
                        "the Lab's entries for agents and for people laid beside the Tools laid before the install, and checked",
                    )
                    .with(format!("{}: {}", dir.display(), names.join(", "))),
                )?;
                line.push_str(&format!(" + {}", entries.len()));
            }
            counts.push(line);
            continue;
        }
        fs::create_dir(&dir).map_err(|error| io_said("建不了文件夹", "the folder cannot be created", &dir, error))?;
        let mut archive = Archive::open(&verified.zip)?;
        let mut count = 0usize;
        for file in laid_files(program, &verified.manifest.files, lab_entries) {
            done += lay_file(&mut archive, file, &under(&dir, &file.path))?;
            count += 1;
            run.bytes(done, total);
        }
        archive.extract(MANIFEST_FILE, &dir.join(MANIFEST_FILE))?;
        run.say(
            Said::new(format!("{}已铺好并逐个核对", program.label().zh), format!("{} laid out and checked", program.label().en))
                .with(format!("{} ({count} files)", dir.display())),
        )?;
        counts.push(format!("{} {count}", program.dir()));
    }
    let mut summary = Said::new("已铺并核对", "laid out and checked").with(counts.join(", "));
    if !lab_entries {
        let left_out = Said::new(
            "没有铺给智能体和人直接用 Lab 的入口（选项页两项都没勾）",
            "the Lab's entries for agents and for people not laid (neither box of the options page ticked)",
        )
        .with(lab_entry::MCP_PROGRAMS.join(", "));
        run.say(left_out.clone())?;
        summary = summary.with_said(&left_out);
    }
    Ok(summary)
}

/// The set's file `placed` copied from `source` to `target`, a new file (its folders created),
/// then read back against the set's size and SHA-256; returns the bytes written.
fn copy_checked(source: &Path, target: &Path, placed: &PlacedFile) -> Result<u64, Said> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| io_said("建不了文件夹", "the folder cannot be created", parent, error))?;
    }
    let mut input = fs::File::open(source).map_err(|error| io_said("读不出安装集里的文件", "a file of the install set cannot be read", source, error))?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(|error| io_said("新建不了文件", "the file cannot be created", target, error))?;
    io::copy(&mut input, &mut output).map_err(|error| io_said("复制失败", "the copy failed", target, error))?;
    output.sync_all().map_err(|error| io_said("写盘失败", "the file could not be written to disk", target, error))?;
    drop(output);
    let (sha256, size) = sha256_file(target, &mut |_: u64| {})
        .map_err(|error| io_said("读不回刚写的文件", "the file just written cannot be read back", target, error))?;
    if size != placed.size || !sha256.eq_ignore_ascii_case(&placed.sha256) {
        return Err(Said::new("放好的文件与安装集不符", "the file placed does not match the install set").with(format!(
            "{}: expected {} bytes {}, found {size} bytes {sha256}",
            target.display(),
            placed.size,
            placed.sha256
        )));
    }
    Ok(size)
}

/// The vision files below `<root>\vision` (DirectML's with them when the set carries it), then
/// the vision models' licences below `<root>\licenses\vision`, each read back against the set.
fn place_vision(run: &mut Run<'_>, set: &VerifiedSet) -> Result<Said, Said> {
    let vision = run.root.join("vision");
    let total = set.vision_bytes;
    let mut done = 0u64;
    for file in &set.set.vision.files {
        done += copy_checked(&set.dir.join(&file.file), &under(&vision, &file.path), file)?;
        run.bytes(done, total);
    }
    if set.set.carries_directml() {
        run.say(Said::new(
            "已放 DirectML 和它的许可文件（这一版配置仍用 CPU）",
            "DirectML and its licence files placed (this version's configuration still uses the CPU)",
        )
        .with(under(&vision, DIRECTML_LIBRARY).display()))?;
    }
    let licences = run.root.join(LICENSES_DIR).join(VISION_LICENSES_DIR);
    for licence in &set.set.vision.licenses {
        let target = under(&licences, &licence.path);
        done += copy_checked(&set.dir.join(&licence.file), &target, licence)?;
        run.say(Said::new("已放视觉模型的许可文件", "a vision model's licence file placed").with(format!(
            "{} ← {}",
            target.display(),
            licence.file
        )))?;
        run.bytes(done, total);
    }
    let mut summary = Said::new("已放并核对", "placed and checked").with(format!(
        "{} ({} files)",
        vision.display(),
        set.set.vision.files.len()
    ));
    if !set.set.vision.licenses.is_empty() {
        summary = summary.with(format!("{} ({} licence files)", licences.display(), set.set.vision.licenses.len()));
    }
    Ok(summary)
}

/// Recheck the zip just before unpacking it, for the install and for the offline standby list.
pub(crate) fn checked_bundle_zip(bundle: &VerifiedBundle) -> Result<String, Said> {
    let (sha256, size) = sha256_file(&bundle.zip, &mut |_: u64| {})
        .map_err(|error| io_said("读不出标准包 zip", "the standard package zip cannot be read", &bundle.zip, error))?;
    if size != bundle.entry.size || !sha256.eq_ignore_ascii_case(&bundle.entry.sha256) {
        return Err(Said::new(
            "标准包 zip 与安装集不符（核对之后被改过）",
            "the standard package zip does not match the install set (it changed after the check)",
        )
        .with(format!(
            "{}: expected {} bytes {}, found {size} bytes {sha256}",
            bundle.zip.display(),
            bundle.entry.size,
            bundle.entry.sha256
        )));
    }
    Ok(sha256)
}

/// The same installed game root in both places. `progress` hears each entry's bytes.
pub(crate) fn unpack_bundle(bundle: &VerifiedBundle, packages: &Path, mut progress: impl FnMut(u64)) -> Result<PathBuf, Said> {
    let game_root = packages.join(&bundle.entry.game);
    fs::create_dir(&game_root).map_err(|error| io_said("建不了文件夹", "the folder cannot be created", &game_root, error))?;
    let mut archive = Archive::open(&bundle.zip)?;
    for (name, target) in &bundle.layout {
        let expected = archive.size_of(name).unwrap_or(0);
        let path = under(&game_root, target);
        let written = archive.extract(name, &path)?;
        if written != expected {
            return Err(Said::new("解出的大小与 zip 不符", "the size unpacked does not match the zip")
                .with(format!("{}: expected {expected}, found {written}", path.display())));
        }
        progress(written);
    }
    Ok(game_root)
}

fn lay_packs(run: &mut Run<'_>, set: &VerifiedSet, games: &[String]) -> Result<Said, Said> {
    let packages = run.root.join(PACKAGES_DIR);
    let chosen: Vec<_> = games.iter().filter_map(|game| set.bundle(game)).collect();
    let total: u64 = chosen
        .iter()
        .map(|bundle| bundle.bytes + bundle.entry.files.iter().map(|file| file.size).sum::<u64>())
        .sum();
    let mut done = 0u64;
    let mut laid = Vec::new();
    for bundle in chosen {
        let sha256 = checked_bundle_zip(bundle)?;
        run.say(Said::new("标准包 zip 铺之前又核了一次 SHA-256", "the standard package zip's SHA-256 checked again before it is laid")
            .with(format!("{} {sha256}", bundle.entry.file)))?;
        let game_root = unpack_bundle(bundle, &packages, |written| {
            done += written;
            run.bytes(done, total);
        })?;
        run.say(Said::new("标准包已铺", "standard package laid out").with(format!(
            "{} ← {} ({} packs)",
            game_root.display(),
            bundle.entry.file,
            bundle.index.packs.len()
        )))?;
        let licenses = run.root.join(LICENSES_DIR).join(&bundle.entry.game);
        for file in &bundle.entry.files {
            let target = under(&licenses, &file.path);
            done += copy_checked(&set.dir.join(&file.file), &target, file)?;
            run.say(Said::new("已放标准包随带的文件", "a standard package's own file placed").with(format!(
                "{} ← {}",
                target.display(),
                file.file
            )))?;
            run.bytes(done, total);
        }
        laid.push(match bundle.entry.files.len() {
            0 => bundle.entry.game.clone(),
            count => format!("{} (+{count} licence files)", bundle.entry.game),
        });
    }
    if laid.is_empty() {
        return Ok(Said::new("没有选游戏，不铺包", "no game chosen, nothing laid out"));
    }
    Ok(Said::new("已铺", "laid out").with(laid.join(", ")))
}

fn check_packs(run: &mut Run<'_>, games: &[String]) -> Result<Said, Said> {
    let root = run.root.clone();
    for game in games {
        let game_root = root.join(PACKAGES_DIR).join(game);
        let answer = runtime::standard_pack_check(&root, &game_root)?;
        run.answered(Said::new("standard-pack check 答复", "standard-pack check answered").with(game), &answer)?;
        if !answer.ok() {
            return Err(Said::new("标准包检查没有通过", "the standard package check failed")
                .with(format!("{game}: {}", answer.reason())));
        }
    }
    if games.is_empty() {
        return Ok(Said::new("没有选游戏", "no game chosen"));
    }
    Ok(Said::new("通过", "passed").with(games.join(", ")))
}

fn write_config(run: &mut Run<'_>, checked: &Checked) -> Result<(PathBuf, Said), Said> {
    let state_root = strip_verbatim(&run.root.join(STATE_DIR).to_string_lossy());
    let mut instances = Vec::new();
    for bound in &checked.bound {
        instances.push(ConfigInstance {
            alias: bound.alias.clone(),
            instance_id: config::mint_instance_id()?,
            instance_index: bound.index,
            application_id: bound.application_id.clone(),
            game: bound.game.clone(),
            server: bound.server.clone(),
            touch_backend: bound.touch_backend.clone(),
            capture_backend: bound.capture_backend.clone(),
            start_emulator: bound.start_emulator,
            standby_package: bound.standby_package.clone(),
        });
    }
    let mut handsets = Vec::new();
    for handset in &checked.handsets {
        handsets.push(HandsetInstance {
            alias: handset.alias.clone(),
            instance_id: config::mint_instance_id()?,
            application_id: handset.application_id.clone(),
            game: handset.game.clone(),
            server: handset.server.clone(),
            touch_backend: handset.touch_backend.clone(),
            capture_backend: handset.capture_backend.clone(),
            standby_package: handset.standby_package.clone(),
        });
    }
    for (alias, package) in standby_of(checked) {
        run.say(Said::new("待机包", "standby package").with(format!("{alias}: {package} (idle.action return_home)")))?;
    }
    let input = ConfigInput {
        state_root,
        salt: config::mint_salt()?,
        mumu_root: checked.mumu_root.clone(),
        instances,
    };
    let part = run.root.join(CONFIG_PART);
    write_new(&part, &config::render(&config::build_with_handsets(&input, &handsets)))?;
    for instance in &input.instances {
        run.say(Said::new("实例", "instance").with(format!(
            "{} = MuMu #{} {}/{} {} ({} / {}{})",
            instance.alias,
            instance.instance_index,
            instance.game,
            instance.server,
            instance.instance_id,
            instance.touch_backend,
            instance.capture_backend,
            if instance.start_emulator { ", start_emulator" } else { "" }
        )))?;
    }
    for handset in &handsets {
        run.say(Said::new("手机实例", "phone's instance").with(format!(
            "{} = {} {}/{} {} ({} / {})",
            handset.alias,
            config::HANDSET_KIND,
            handset.game,
            handset.server,
            handset.instance_id,
            handset.touch_backend,
            handset.capture_backend
        )))?;
    }
    Ok((
        part.clone(),
        Said::new("配置候选已写（密钥盐不记日志）", "configuration candidate written (the salt is not logged)").with(format!(
            "{} ({} instances, {} of them phones)",
            part.display(),
            input.instances.len() + handsets.len(),
            handsets.len()
        )),
    ))
}

/// Step 7 (see the module's description): each phone's instance bound to its phone by the
/// root's own Lab ([`devices::bind`]) against the candidate `part` step 6 wrote, by the device
/// key the phone page listed it with under the run's `salt`, each answer judged
/// ([`devices::judge_bind`]: `device_binding_changed`, else the refusal's code in a person's
/// words); the first that fails stops the step. After each bind, whatever it answered, what the
/// binds left in the state root is read back ([`read_back_bindings`]), and a bind left running
/// past its time is counted as one that may still write there ([`Left::bind_left_running`]);
/// each phone bound is counted ([`Left::phones`]). An answer taken whole while another process,
/// most likely the adb server the Lab started, still held its output is judged as any other, the
/// log saying so ([`devices::held_said`]).
fn bind_phones(run: &mut Run<'_>, part: &Path, handsets: &[Handset], salt: &KeySalt) -> Result<Said, Said> {
    let root = run.root.clone();
    let private = root.join(STATE_DIR).join(devices::PRIVATE_DIR);
    let file = private.join(devices::BINDINGS_FILE);
    for handset in handsets {
        run.plain(Said::new(
            format!("正在绑定手机上的应用「{}」……", handset.alias),
            format!("Binding the phone's application \"{}\"…", handset.alias),
        ));
        let answer = devices::bind(&root, &handset.alias, &handset.device_key, part, salt);
        run.left.bind_left_running |= matches!(&answer, Err(failed) if failed.left_running);
        read_back_bindings(&private, &mut run.left);
        if let Some(why) = run.left.bindings_unread.clone() {
            run.say(Said::new("读不出绑定手机写下的文件夹", "the folder the phones' binds write cannot be read back").with(why))?;
        }
        let answer = answer.map_err(|failed| failed.reason)?;
        run.answered(Said::new("devices bind 答复", "devices bind answered").with(&handset.alias), &answer)?;
        if answer.held {
            run.note(&devices::held_said().with(&handset.alias))?;
        }
        devices::judge_bind(answer.code, answer.line.as_ref()).map_err(|problem| {
            Said::new("手机上的应用没有绑上", "the phone's application was not bound")
                .with(&handset.alias)
                .with_said(&problem)
        })?;
        run.left.phones.push(handset.alias.clone());
        run.say(Said::new("手机上的应用已绑定", "the phone's application is bound").with(format!(
            "{} ← {}",
            handset.alias, handset.device_key
        )))?;
    }
    if !file.is_file() {
        return Err(Said::new(
            "绑定都答复了成功，状态根里却没有绑定文件",
            "every bind answered success, yet the state root holds no binding file",
        )
        .with(file.display()));
    }
    Ok(Said::new("已绑定", "bound").with(format!("{} → {}", run.left.phones.join(", "), file.display())))
}

/// What step 7's binds left in `private` (`<root>\state\private`), read back into `left`
/// ([`Left::bindings`]): the folder when it is there, and every entry `read_dir` finds in it,
/// whatever its name; why it cannot be read, when it cannot. Nothing is opened or deleted.
fn read_back_bindings(private: &Path, left: &mut Left) {
    left.bindings_dir = None;
    left.bindings.clear();
    left.bindings_unread = None;
    let read = match fs::read_dir(private) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        read => read,
    };
    left.bindings_dir = Some(private.to_path_buf());
    let entries = read.and_then(|entries| entries.map(|entry| entry.map(|entry| entry.path())).collect::<io::Result<Vec<PathBuf>>>());
    match entries {
        Ok(mut entries) => {
            entries.sort();
            left.bindings = entries;
        }
        Err(error) => left.bindings_unread = Some(format!("{}: {error}", private.display())),
    }
}

/// The standby package of each application that has one, by alias, emulators' first.
fn standby_of(checked: &Checked) -> Vec<(String, String)> {
    let emulators = checked.bound.iter().map(|bound| (&bound.alias, &bound.standby_package));
    let phones = checked.handsets.iter().map(|handset| (&handset.alias, &handset.standby_package));
    emulators
        .chain(phones)
        .filter_map(|(alias, package)| Some((alias.clone(), package.clone()?)))
        .collect()
}

/// Where step 9 registers (see the module's description): the full configuration, a candidate
/// beside the one in place already; or a copy of the configuration in place (`live`) at `part`,
/// which takes its place once it is checked.
enum Candidate {
    Full(PathBuf),
    Copy { live: PathBuf, part: PathBuf },
}

impl Candidate {
    fn path(&self) -> &Path {
        match self {
            Candidate::Full(full) => full.as_path(),
            Candidate::Copy { part, .. } => part.as_path(),
        }
    }
}

/// Step 9 (see the module's description), each part's answer judged, the first that fails ending
/// the step: the root's Lab asked whether its rows take what the step needs ([`runners::ask`]);
/// the host of each game concerned that the set carries placed ([`runners::judge_host_place`]),
/// one past its time left running and counted ([`Left::runner_left_running`]); the candidate made
/// ([`Candidate`]); for each application its folder looked at against the candidate
/// ([`runners::read_inspect`]: a copy another runner has, or an add the Lab says it would refuse,
/// stops here in the Lab's words), the plan ([`runners::read_plan`]: the entry the look composed,
/// and nothing a link leads out of a folder, since no one is there to say they read it) and the
/// change carrying the plan's digest ([`runners::judge_add`]); then the candidate checked by the
/// Runtime, read back for every program attached to its application, and a copy put in place of
/// the configuration it was made of, which must still be the one it was made of.
fn attach_runners(run: &mut Run<'_>, set: &VerifiedSet, wanted: &[Wanted], candidate: &Candidate) -> Result<AttachedRunners, Said> {
    let root = run.root.clone();
    run.plain(Said::new("正在问 Lab 能不能给应用接外部程序……", "Asking the Lab whether it attaches external programs during the install…"));
    let asked = runners::ask(&root, &runners::NEEDED)?;
    for answer in &asked.answers {
        run.answered(Said::new("help 答复", "help answered"), answer)?;
    }
    if !asked.missing.is_empty() {
        return Err(Said::new(
            "安装集里的 Lab 不能在安装时给应用接外部程序，它缺",
            "the install set's Lab cannot attach an external program to an application during the install: it lacks",
        )
        .with(asked.missing.join(", ")));
    }
    // The hosts, each game once, in the plan's order.
    let mut games: Vec<&str> = Vec::new();
    for wanted in wanted {
        if !games.contains(&wanted.game.as_str()) {
            games.push(&wanted.game);
        }
    }
    let mut placed: Vec<String> = Vec::new();
    for game in games {
        let Some((zip, sums)) = set.host(game) else {
            run.say(Said::new("安装集没有带这个游戏的外部程序宿主，不放", "the install set carries no host for this game's external program: none placed").with(game))?;
            continue;
        };
        run.plain(Said::new("正在放外部程序的宿主……", "Placing the external program's host…"));
        let answer = runners::host_place(&root, &zip, &sums);
        run.left.runner_left_running |= matches!(&answer, Err(failed) if failed.left_running);
        let answer = answer.map_err(|failed| failed.reason)?;
        run.answered(Said::new("external-runner host place 答复", "external-runner host place answered").with(game), &answer)?;
        let host = runners::judge_host_place(answer.code, answer.line.as_ref())
            .map_err(|problem| Said::new("外部程序的宿主没有放好", "the external program's host was not placed").with(game).with_said(&problem))?;
        run.say(Said::new("外部程序的宿主已放好", "the external program's host is placed").with(format!(
            "{game}: {} {} → {}{}",
            host.kind,
            host.version,
            host.folder,
            if host.newest { "" } else { " (not the newest of its kind here)" }
        )))?;
        placed.push(format!("{} {}", host.kind, host.version));
    }
    // The candidate: a copy of the configuration in place, or the full one.
    let made_from = match candidate {
        Candidate::Full(_) => None,
        Candidate::Copy { live, part } => {
            let bytes = fs::read(live).map_err(|error| io_said("读不出就位的配置", "the configuration in place cannot be read", live, error))?;
            let text = String::from_utf8(bytes.clone())
                .map_err(|error| Said::new("就位的配置不是 UTF-8", "the configuration in place is not UTF-8").with(format!("{}: {error}", live.display())))?;
            write_new(part, &text)?;
            run.say(Said::new("给外部程序用的配置候选（就位配置的副本）", "the candidate for the external programs (a copy of the configuration in place)").with(part.display()))?;
            Some(bytes)
        }
    };
    let path = candidate.path().to_path_buf();
    let mut attached: Vec<runners::Registered> = Vec::new();
    let mut backups: Vec<String> = Vec::new();
    for wanted in wanted {
        let not_attached = |problem: Said| {
            Said::new("外部程序没有接上", "the external program was not attached")
                .with(format!("{} ← {}", wanted.alias, wanted.home))
                .with_said(&problem)
        };
        let home = PathBuf::from(&wanted.home);
        run.plain(Said::new(format!("正在给「{}」接外部程序……", wanted.alias), format!("Attaching the external program of \"{}\"…", wanted.alias)));
        let answer = runners::inspect(&root, &home, Some(wanted.alias.as_str()), None, &path).map_err(not_attached)?;
        run.answered(Said::new("external-runner inspect 答复", "external-runner inspect answered").with(&wanted.alias), &answer)?;
        let seen = runners::read_inspect(answer.code, answer.line.as_ref()).map_err(not_attached)?;
        if let Some(in_use) = &seen.in_use {
            return Err(not_attached(runners::copy_in_use(in_use.alias.as_deref()).with(format!("{} ({})", in_use.path, in_use.runner))));
        }
        if let Some(refusal) = &seen.add_refused {
            return Err(not_attached(refusal.clone()));
        }
        let version = seen.version.as_ref().and_then(|version| version.version.clone());
        run.say(Said::new("外部程序的文件夹里是", "the external program's folder holds").with(format!(
            "{}: {} {}{}",
            wanted.alias,
            seen.kind,
            version.as_deref().unwrap_or("(version not read)"),
            match seen.version.as_ref().and_then(|version| version.in_range) {
                Some(false) => " (outside the versions its host serves)",
                _ => "",
            }
        )))?;
        let attach = runners::Attach { instance: wanted.alias.clone(), home: home.clone() };
        let answer = runners::plan(&root, &attach, &path).map_err(not_attached)?;
        run.answered(Said::new("external-runner add --plan 答复", "external-runner add --plan answered").with(&wanted.alias), &answer)?;
        let planned = runners::read_plan(answer.code, answer.line.as_ref()).map_err(not_attached)?;
        if seen.entry_sha256.as_deref().is_some_and(|looked| looked != planned.entry_sha256) {
            return Err(not_attached(Said::new(
                "查看文件夹时看到的登记和预演的不是同一份",
                "the entry the look at the folder composed is not the one the plan composed",
            )
            .with(format!("{} / {}", seen.entry_sha256.as_deref().unwrap_or("?"), planned.entry_sha256))));
        }
        if !planned.outside.is_empty() {
            return Err(not_attached(Said::new(
                "有链接把它的文件引到了文件夹外面；向导不替人确认这件事，可以装好以后在监控台里看过再接",
                "links lead some of its files out of its folders; the wizard does not take that as read for anyone, so attach it after the install in the console, where it is shown first",
            )
            .with(planned.outside.join("; "))));
        }
        let added = runners::add(&root, &attach, &planned.entry_sha256, &path);
        run.left.runner_left_running |= matches!(&added, Err(failed) if failed.left_running);
        let answer = added.map_err(|failed| not_attached(failed.reason))?;
        run.answered(Said::new("external-runner add 答复", "external-runner add answered").with(&wanted.alias), &answer)?;
        let added = runners::judge_add(answer.code, answer.line.as_ref(), &planned.entry_sha256).map_err(not_attached)?;
        run.say(Said::new("外部程序已接上", "the external program is attached").with(format!(
            "{} ← {} = {} ({} files); the candidate before kept as {}",
            wanted.alias, wanted.home, added.runner, planned.files, added.backup
        )))?;
        attached.push(runners::Registered {
            alias: wanted.alias.clone(),
            runner: added.runner,
            home: wanted.home.clone(),
            kind: seen.kind.clone(),
            version,
        });
        backups.push(added.backup);
    }
    // The candidate is the caller's to check (`install-cli.md:3077`), then read back.
    let checked = runtime::check_config(&root, &path)?;
    run.answered(Said::new("check-config 答复（接上外部程序以后）", "check-config answered (with the external programs)"), &checked.answer)?;
    if !checked.passed {
        return Err(check_refused(&checked, Said::new("Runtime 不接受接上外部程序以后的配置", "the Runtime refuses the configuration with the external programs")));
    }
    let text = fs::read_to_string(&path).map_err(|error| io_said("读不回配置候选", "the candidate cannot be read back", &path, error))?;
    let document: Value =
        serde_json::from_str(&text).map_err(|error| Said::new("配置候选读不懂", "the candidate does not parse").with(error))?;
    let missing: Vec<String> = attached
        .iter()
        .filter(|runner| !runners::registered(&document, &runner.runner, &runner.alias))
        .map(|runner| format!("{} ({})", runner.runner, runner.alias))
        .collect();
    if !missing.is_empty() {
        return Err(Said::new(
            "登记都答复了成功，配置候选里却没有这些接给应用的外部程序",
            "every registration answered success, yet the candidate does not attach these external programs",
        )
        .with(format!("{}: {}", path.display(), missing.join(", "))));
    }
    // A copy takes the place of the configuration it was made of, which nothing may have changed.
    if let (Candidate::Copy { live, part }, Some(before)) = (candidate, made_from) {
        let now = fs::read(live).map_err(|error| io_said("读不出就位的配置", "the configuration in place cannot be read", live, error))?;
        if now != before {
            return Err(Said::new(
                "接外部程序的时候，就位的配置被别的东西改了，向导不覆盖它",
                "the configuration in place changed while the external programs were attached, and the wizard does not overwrite it",
            )
            .with(live.display()));
        }
        fs::rename(part, live).map_err(|error| io_said("配置改不了名", "the configuration cannot be renamed into place", live, error))?;
        run.say(Said::new("接上外部程序的配置已就位", "the configuration with the external programs is in place").with(live.display()))?;
    }
    let summary = Said::new("已接上", "attached").with(format!(
        "{}{}; the candidate before each kept as {}",
        attached.iter().map(|runner| format!("{} ← {} = {}", runner.alias, runner.home, runner.runner)).collect::<Vec<_>>().join(", "),
        if placed.is_empty() { String::new() } else { format!("; hosts placed: {}", placed.join(", ")) },
        backups.join(", ")
    ));
    Ok(AttachedRunners { runners: attached, backups, summary })
}

/// What step 9 did: the programs attached, by application; where each registration kept the
/// candidate before it; the step's summary.
struct AttachedRunners {
    runners: Vec<runners::Registered>,
    backups: Vec<String>,
    summary: Said,
}

fn write_new(path: &Path, text: &str) -> Result<(), Said> {
    use std::io::Write;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| io_said("新建不了文件", "the file cannot be created", path, error))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| io_said("写不进文件", "the file cannot be written", path, error))
}

/// `check-config` of the candidate at `part`, with the MuMu folder the Runtime found pinned when
/// none was given, then put in place. With `full` (instances and the first-start pause), the
/// checked candidate is kept there instead, and the same configuration without its instances is
/// checked and put in place for the first start.
/// What a check-config that did not pass tells a person: `what`, and the Runtime's answer; a
/// phone's instance it notes unbound is named first ([`runtime::CheckConfig::unbound`]), since the
/// wizard installs none unbound and a Runtime from 0.12.205 passes such a candidate with a note.
fn check_refused(checked: &runtime::CheckConfig, what: Said) -> Said {
    if checked.unbound.is_empty() {
        return what.with(checked.answer.reason());
    }
    let aliases = checked.unbound.join("、");
    let english = checked.unbound.join(", ");
    Said::new(
        format!("这些手机应用没有绑定到手机：{aliases}。向导不装没绑定的手机应用：回到「手机」页给它们选好手机，或者不装这几个应用"),
        format!("these phone applications are bound to no phone: {english}. The wizard installs no phone application unbound: choose their phones on the Phones page again, or leave them out"),
    )
    .with(checked.answer.reason())
}

fn check_config(run: &mut Run<'_>, part: &Path, config_path: &Path, pinned: bool, full: Option<&Path>) -> Result<Said, Said> {
    let root = run.root.clone();
    let mut checked = runtime::check_config(&root, part)?;
    run.answered(Said::new("check-config 答复", "check-config answered"), &checked.answer)?;
    if !checked.passed {
        return Err(check_refused(&checked, Said::new("Runtime 不接受这份配置", "the Runtime refuses the configuration")));
    }
    let mut mumu = None;
    if !pinned {
        if let Some(found) = checked.mumu_root.clone() {
            // Pin what the Runtime's own resolution found, and check the file again.
            let text = fs::read_to_string(part).map_err(|error| io_said("读不回配置候选", "the candidate cannot be read back", part, error))?;
            let document: Value = serde_json::from_str(&text)
                .map_err(|error| Said::new("配置候选读不懂", "the candidate does not parse").with(error))?;
            fs::write(part, config::render(&config::with_mumu_root(&document, &found)))
                .map_err(|error| io_said("写不进配置候选", "the candidate cannot be written", part, error))?;
            run.say(Said::new("钉上 Runtime 找到的 MuMu 位置，再校验一次", "pinned the MuMu folder the Runtime found; checking again").with(&found))?;
            checked = runtime::check_config(&root, part)?;
            run.answered(Said::new("check-config 答复", "check-config answered"), &checked.answer)?;
            if !checked.passed {
                return Err(check_refused(&checked, Said::new("Runtime 不接受这份配置", "the Runtime refuses the configuration")));
            }
            mumu = Some(found);
        }
    }
    if config_path.exists() {
        return Err(Said::new("配置文件已经在了，向导不覆盖", "a configuration file is already there; the wizard never overwrites one")
            .with(config_path.display()));
    }
    let mut summary = match full {
        None => {
            fs::rename(part, config_path)
                .map_err(|error| io_said("配置改不了名", "the configuration cannot be renamed into place", config_path, error))?;
            Said::new("通过并就位", "passed and in place").with(config_path.display())
        }
        Some(full) => {
            if full.exists() {
                return Err(Said::new("完整配置的文件已经在了，向导不覆盖", "the full configuration's file is already there; the wizard never overwrites one")
                    .with(full.display()));
            }
            fs::rename(part, full)
                .map_err(|error| io_said("完整配置改不了名", "the full configuration cannot be renamed", full, error))?;
            run.say(Said::new("带应用的完整配置已通过，先留着，暂停之后再换上", "the full configuration with the applications passed; it waits until the pause holds")
                .with(full.display()))?;
            let text = fs::read_to_string(full).map_err(|error| io_said("读不回完整配置", "the full configuration cannot be read back", full, error))?;
            let document: Value = serde_json::from_str(&text)
                .map_err(|error| Said::new("完整配置读不懂", "the full configuration does not parse").with(error))?;
            write_new(part, &config::render(&config::without_instances(&document)))?;
            let first = runtime::check_config(&root, part)?;
            run.answered(
                Said::new("check-config 答复（首次启动用的配置，不带实例）", "check-config answered (the first start's configuration, without instances)"),
                &first.answer,
            )?;
            if !first.passed {
                return Err(check_refused(&first, Said::new("Runtime 不接受首次启动用的配置", "the Runtime refuses the first start's configuration")));
            }
            fs::rename(part, config_path)
                .map_err(|error| io_said("配置改不了名", "the configuration cannot be renamed into place", config_path, error))?;
            Said::new(
                "通过；先放不带应用的配置，带应用的完整配置等暂停之后换上",
                "passed; the configuration without applications is in place, the full one waits for the pause",
            )
            .with(format!("{}, {}", config_path.display(), full.display()))
        }
    };
    if let Some(found) = mumu {
        summary = summary.with(format!("mumu_root {found}"));
    }
    Ok(summary)
}

/// Step 10: `actinglab adopt`, or `adopt --mcp false` without the Lab's entries
/// ([`lab_entry::adopt_words`]), which the checks asked the Lab about first.
fn adopt(run: &mut Run<'_>, lab_entries: bool) -> Result<Said, Said> {
    let answer = runtime::adopt(&run.root.clone(), lab_entries)?;
    run.answered(Said::new("adopt 答复", "adopt answered"), &answer)?;
    if !answer.ok() {
        return Err(Said::new("Runtime 的安装器没有接管", "the Runtime's installer did not take the root").with(answer.reason()));
    }
    let taken = if lab_entries {
        Said::new("已接管", "taken")
    } else {
        Said::new(
            "已接管，记下了不装给智能体和人直接用 Lab 的入口（adopt --mcp false）",
            "taken, recorded as without the Lab's entries for agents and for people (adopt --mcp false)",
        )
    };
    Ok(taken.with(answer.outcome.code.clone().unwrap_or_default()))
}

/// The shortcuts asked for, each under a name of its own that names the root folder
/// ([`shortcut_name`]): a shortcut already there under a name is never touched, the next name is
/// taken.
fn make_shortcuts(run: &mut Run<'_>, plan: &Plan) -> Result<Said, Said> {
    let root = run.root.clone();
    let folder = last_segment(&root.to_string_lossy()).unwrap_or("ActingCommand").to_owned();
    let target = root.join("ui").join("acui.exe");
    let workdir = root.join("ui");
    let mut wanted = Vec::new();
    if plan.options.desktop_shortcut {
        wanted.push(platform::desktop_dir()?);
    }
    if plan.options.start_menu_shortcut {
        wanted.push(platform::start_menu_programs_dir()?);
    }
    let mut made = Vec::new();
    for dir in wanted {
        let Some(lnk) = (1..=99u32)
            .map(|attempt| dir.join(shortcut_name(run.lang, &folder, attempt)))
            .find(|lnk| fs::symlink_metadata(lnk).is_err())
        else {
            return Err(Said::new("快捷方式的名字都已被占用", "every name for the shortcut is taken").with(dir.display()));
        };
        platform::create_shortcut(&lnk, &target, &workdir, "ActingCommand 监控台 / ActingCommand Console")?;
        run.left.shortcuts.push(lnk.clone());
        run.say(Said::new("已建快捷方式", "shortcut created").with(lnk.display()))?;
        made.push(lnk.display().to_string());
    }
    Ok(Said::new("已建", "created").with(made.join(", ")))
}

/// `actinglab up`, judged by [`runtime::judge_up`]: exit 0 and no post-start check of the
/// failing class `fail`; one outside that class that fails (a slow ledger open) is noted. The
/// Runtime counts as maybe running from the moment it is asked to start.
fn up(run: &mut Run<'_>, failed: Said) -> Result<Said, Said> {
    run.left.running = true;
    run.left.closed = false;
    let answer = runtime::up(&run.root.clone())?;
    run.answered(Said::new("up 答复", "up answered"), &answer)?;
    let read = runtime::judge_up(answer.code, answer.line.as_ref())
        .map_err(|problem| failed.with_said(&problem).with(answer.reason()))?;
    let mut summary = Said::new("已就绪", "ready").with(format!(
        "{} post-start checks, none of the failing class failed",
        read.checks.unwrap_or_default()
    ));
    if !read.failed.is_empty() {
        summary = summary.with(format!("noted: {}", runtime::failed_checks_text(&read.failed)));
    }
    if let Some(pid) = read.pid {
        summary = summary.with(format!("pid {pid}"));
    }
    if let Some(caveat) = read.caveat {
        summary = summary.with(format!("caveat {caveat}"));
    }
    Ok(summary)
}

fn start(run: &mut Run<'_>) -> Result<Said, Said> {
    up(run, Said::new("Runtime 没有正常起来", "the Runtime did not start cleanly"))
}

fn pause(run: &mut Run<'_>) -> Result<Said, Said> {
    let answer = runtime::pause_all(&run.root.clone(), FIRST_START_REASON)?;
    run.answered(Said::new("pause 答复", "pause answered"), &answer)?;
    if !answer.ok() {
        return Err(Said::new("没能暂停", "the pause was refused").with(answer.reason()));
    }
    run.left.pause = Pause::Held;
    Ok(Said::new(
        "已暂停所有应用；在监控台确认无误后点「全部开始执勤」",
        "every application is paused; after a look in the console, press \"put all on duty\"",
    )
    .with(format!("reason {FIRST_START_REASON}")))
}

/// Step 15 (see the module's description), three parts, each answer judged: the formal close
/// ([`runtime::judge_shutdown`]); the full configuration at `full` put in place by the Runtime's
/// `config replace` (bound to its SHA-256) while no Runtime runs ([`runtime::judge_replace`]),
/// and the file in place read back; the installer's start again ([`runtime::judge_up`]), which
/// restores the pause before any instance is prepared.
fn bind(run: &mut Run<'_>, full: &Path, count: usize) -> Result<Said, Said> {
    let root = run.root.clone();
    let (sha256, _) = sha256_file(full, &mut |_: u64| {})
        .map_err(|error| io_said("读不出完整配置", "the full configuration cannot be read", full, error))?;

    run.plain(Said::new("正在停下 ActingCommand……", "Stopping ActingCommand…"));
    let closed = runtime::request_shutdown(&root)?;
    run.answered(Said::new("shutdown 答复", "shutdown answered"), &closed)?;
    runtime::judge_shutdown(closed.code, closed.line.as_ref()).map_err(|problem| {
        Said::new("没能先停下 Runtime", "the Runtime could not be closed first")
            .with_said(&problem)
            .with(closed.reason())
    })?;
    run.left.running = false;
    run.left.closed = true;

    run.plain(Said::new("正在换上带应用的设置……", "Switching to the settings with the applications…"));
    let swapped = runtime::config_replace(&root, full, &sha256)?;
    run.answered(Said::new("config replace 答复", "config replace answered"), &swapped)?;
    let replaced = runtime::judge_replace(swapped.code, swapped.line.as_ref()).map_err(|problem| {
        Said::new("没能换上带应用的配置", "the configuration with the applications was not put in place")
            .with_said(&problem)
            .with(swapped.reason())
    })?;
    let live = root.join(CONFIG_FILE);
    let (now, _) = sha256_file(&live, &mut |_: u64| {})
        .map_err(|error| io_said("读不出配置文件", "the configuration cannot be read", &live, error))?;
    if !now.eq_ignore_ascii_case(&sha256) {
        return Err(Said::new("就位的配置不是带应用的那一份", "the configuration in place is not the one with the applications")
            .with(format!("{}: {now}, expected {sha256}", live.display())));
    }
    run.say(Said::new("带应用的配置已换上（Runtime 停着）", "the configuration with the applications is in place (no Runtime running)")
        .with(format!(
            "{}, replaced file kept as {}",
            replaced.code.as_deref().unwrap_or("?"),
            replaced.backup.as_deref().unwrap_or("?")
        )))?;

    run.plain(Said::new("正在重新启动 ActingCommand……", "Starting ActingCommand again…"));
    // The start brings the instances; until its checks pass (`pauses` among them), the pause
    // is not confirmed.
    run.left.pause = Pause::Unconfirmed;
    let started = up(run, Said::new("换上配置以后 Runtime 没有正常起来", "the Runtime did not start cleanly with the new configuration"))?;
    run.left.pause = Pause::Held;
    Ok(Said::new(
        "已停下、换上带应用的配置、再启动",
        "closed, the configuration with the applications put in place, started again",
    )
    .with(format!("{count} applications"))
    .with_said(&started))
}

fn watchdog(run: &mut Run<'_>) -> Result<Said, Said> {
    run.left.watchdog = true;
    let answer = runtime::watchdog_install(&run.root.clone())?;
    run.answered(Said::new("watchdog install 答复", "watchdog install answered"), &answer)?;
    if !answer.ok() {
        return Err(Said::new("看门狗没装上", "the watchdog was not installed").with(answer.reason()));
    }
    Ok(Said::new("已装", "installed").with(answer.outcome.code.clone().unwrap_or_default()))
}

/// The last read: the Runtime answers; with the pause, the pause holds and no instance runs a
/// task (a run under way means the pause came too late: that is a failure, never a success);
/// every instance the configuration binds is there.
fn status(run: &mut Run<'_>, paused: bool, aliases: &[String]) -> Result<Said, Said> {
    // Until this read shows it whole, the pause is not confirmed: a failure here (no answer, no
    // first-start pause, a task under way, an instance missing) closes the Runtime
    // ([`Run::stop_after_failure`]).
    if paused {
        run.left.pause = Pause::Unconfirmed;
    }
    let answer = runtime::status(&run.root.clone())?;
    run.answered(Said::new("status 答复", "status answered"), &answer)?;
    if !answer.ok() {
        return Err(Said::new("状态读不出", "the status cannot be read").with(answer.reason()));
    }
    let Some(line) = answer.line.as_ref() else {
        return Err(Said::new("状态读不懂", "the status does not parse").with(answer.reason()));
    };
    let read = runtime::read_status(line);
    if !read.online {
        return Err(Said::new("Runtime 没有应答", "the Runtime does not answer").with(answer.reason()));
    }
    if paused {
        match read.global_pause.as_deref() {
            Some(FIRST_START_REASON) => {}
            Some(other) => {
                return Err(Said::new(
                    "Runtime 在线，但全局暂停不是首次暂停",
                    "the Runtime is online, but its global pause is not the first-start pause",
                )
                .with(format!("reason {other}")))
            }
            None => {
                return Err(Said::new(
                    "Runtime 在线，但状态里看不到首次暂停",
                    "the Runtime is online, but its status shows no first-start pause",
                ))
            }
        }
    }
    if paused && !read.running.is_empty() {
        return Err(Said::new(
            "暂停之后仍有任务在跑：ActingCommand 已经在操作游戏，首次暂停没有挡住",
            "tasks run after the pause: ActingCommand is already operating the games, and the first-start pause did not hold them",
        )
        .with(read.running.join(", ")));
    }
    let missing: Vec<&str> = aliases
        .iter()
        .filter(|alias| !read.aliases.contains(alias))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Err(Said::new("Runtime 的状态里缺少这些应用", "the Runtime's status lacks these applications").with(missing.join(", ")));
    }
    if paused {
        run.left.pause = Pause::Held;
    }
    let mut summary = Said::new("在线", "online").with(format!("{} applications", read.aliases.len()));
    if let Some(reason) = read.global_pause {
        summary = summary.with(format!("global pause {reason}"));
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_numbered_in_their_order() {
        assert_eq!(Step::ALL.len(), 17);
        for (at, step) in Step::ALL.iter().enumerate() {
            assert_eq!(step.number(), at + 1);
            assert!(!step.title().zh.is_empty() && !step.title().en.is_empty());
        }
        // The phones are bound against the candidate, before its check; the external programs are
        // attached once the configuration is in place (a host is placed only in a root the Lab can
        // locate), before the root is handed over: steps 8, 9 and 10.
        assert_eq!(Step::Config.number() + 1, Step::Phones.number());
        assert_eq!(Step::Phones.number() + 1, Step::CheckConfig.number());
        assert_eq!(Step::CheckConfig.number() + 1, Step::Runners.number());
        assert_eq!(Step::Runners.number() + 1, Step::Adopt.number());
        assert_eq!((Step::CheckConfig.number(), Step::Runners.number(), Step::Adopt.number()), (8, 9, 10));
        // The instances come after the pause, the last read after them, the watchdog last.
        assert!(Step::Pause.number() < Step::Bind.number());
        assert!(Step::Bind.number() < Step::Status.number());
        assert!(Step::Status.number() < Step::Watchdog.number());
    }

    #[test]
    fn a_failure_names_only_what_the_install_left() {
        let root = Path::new(r"\\?\X:\Root\");
        // Nothing but the folder.
        let nothing = cleanup(root, &Left::default(), true);
        assert_eq!(nothing.len(), 1);
        assert!(nothing[0].zh.contains(r"X:\Root 文件夹"), "{}", nothing[0]);
        assert!(!nothing[0].zh.contains(r"\\?\"));
        // Everything: the Runtime, its pause, the watchdog, two shortcuts, then the folder.
        let all = cleanup(root, &everything(), true);
        assert_eq!(all.len(), 4);
        assert!(all[0].zh.contains("挂着首次暂停"));
        assert!(all[0].en.contains(r#""X:\Root\tools\actinglab.exe" shutdown --wait 60s"#), "{}", all[0]);
        assert!(all[0].zh.contains(r"X:\Root\ui\acui.exe 长按「请求关闭」"));
        assert!(all[1].en.contains(r#""X:\Root\tools\actinglab.exe" watchdog uninstall."#), "{}", all[1]);
        assert!(!all.iter().any(|said| said.en.contains("actingctl") || said.zh.contains("actingctl")));
        assert!(all[2].zh.contains(r"X:\Desk\a.lnk、X:\Menu\b.lnk"));
        assert!(all[2].en.contains(r"X:\Desk\a.lnk, X:\Menu\b.lnk"));
        assert!(all[3].en.starts_with("Then delete the whole"));
        // A start without the pause says so.
        let running = cleanup(root, &Left { running: true, ..Left::default() }, true);
        assert_eq!(running.len(), 2);
        assert!(running[0].zh.contains("没有暂停") && running[0].en.contains("not paused"));
        // What step 7's binds left is named, before the folder: every file read back in
        // `private`, a write's `.tmp` too, with the serials' warning; a folder without a file
        // says so and warns of none; a folder that could not be read, and a bind left running
        // that may still write there, warn too, the latter naming the folder before it is made.
        let private = Some(PathBuf::from(r"X:\Root\state\private"));
        let files = vec![
            PathBuf::from(r"X:\Root\state\private\device-bindings.json"),
            PathBuf::from(r"X:\Root\state\private\device-bindings.json.tmp"),
        ];
        let bound = cleanup(root, &Left { phones: vec!["p1".into()], bindings_dir: private.clone(), bindings: files, ..Left::default() }, true);
        assert_eq!(bound.len(), 2);
        assert!(bound[0].en.contains(r"X:\Root\state\private\device-bindings.json.tmp") && bound[0].en.contains("bound: p1"), "{}", bound[0]);
        assert!(bound[0].zh.contains("可能存着手机的序列号") && bound[0].zh.contains("不要发给别人"), "{}", bound[0]);
        assert!(!bound[0].en.contains("left running"), "{}", bound[0]);
        let folder = cleanup(root, &Left { bindings_dir: private.clone(), ..Left::default() }, true);
        assert!(folder[0].en.contains("with no file in it") && !folder[0].en.contains("serials"), "{}", folder[0]);
        let unread = cleanup(root, &Left { bindings_dir: private, bindings_unread: Some("denied".into()), ..Left::default() }, true);
        assert!(unread[0].en.contains("cannot be read (denied)") && unread[0].en.contains("serials"), "{}", unread[0]);
        let bind_running = cleanup(root, &Left { bind_left_running: true, ..Left::default() }, true);
        assert_eq!(bind_running.len(), 2);
        assert!(bind_running[0].en.contains(r"wrote nothing in X:\Root\state\private yet"), "{}", bind_running[0]);
        assert!(bind_running[0].en.contains(r"may write in X:\Root\state\private later"), "{}", bind_running[0]);
        assert!(bind_running[0].en.contains("serials") && bind_running[0].zh.contains("之后可能还会往"), "{}", bind_running[0]);
        // Step 15 closed the Runtime and failed before it started again: nothing to stop, the
        // pause kept; no command to stop it is given.
        let closed = cleanup(root, &Left { closed: true, pause: Pause::Held, ..Left::default() }, true);
        assert_eq!(closed.len(), 2);
        assert!(closed[0].zh.contains("不用再停") && closed[0].en.contains("nothing to stop"), "{}", closed[0]);
        assert!(closed[0].zh.contains("首次暂停记在"));
        assert!(!closed[0].en.contains("shutdown --wait"));
        assert!(closed[1].en.starts_with("Then delete the whole"));
        // Started again after the close: the start counts, the close no longer does.
        let again = cleanup(root, &Left { running: true, closed: true, pause: Pause::Held, ..Left::default() }, true);
        assert!(again[0].en.contains("shutdown --wait") && again[0].en.contains("may still be running"), "{}", again[0]);
        // The pause not confirmed, and the Runtime not closed: it may be playing; never
        // "under the first-start pause".
        let unconfirmed = cleanup(root, &Left { running: true, pause: Pause::Unconfirmed, ..Left::default() }, true);
        assert!(unconfirmed[0].zh.contains("首次暂停没有确认") && unconfirmed[0].en.contains("may be playing"), "{}", unconfirmed[0]);
        assert!(!unconfirmed[0].zh.contains("挂着首次暂停"));
        assert!(unconfirmed[0].en.contains("shutdown --wait"));
        // Closed by the wizard after the failure: nothing to stop, and the pause still not
        // confirmed for the next start.
        let stopped = cleanup(
            root,
            &Left { closed: true, stopped_on_failure: true, pause: Pause::Unconfirmed, ..Left::default() },
            true,
        );
        assert!(stopped[0].zh.contains("安装没有通过") && stopped[0].en.contains("nothing to stop"), "{}", stopped[0]);
        assert!(stopped[0].zh.contains("首次暂停没有确认") && !stopped[0].en.contains("shutdown --wait"));
        // Shortcuts alone.
        let shortcuts = cleanup(root, &Left { shortcuts: vec![PathBuf::from(r"X:\Desk\a.lnk")], ..Left::default() }, true);
        assert_eq!(shortcuts.len(), 2);
        assert!(!shortcuts.iter().any(|said| said.en.contains("actinglab")));
        // An external runner's registration left running may still write the candidate: it is
        // waited for before the folder goes.
        let registering = cleanup(root, &Left { runner_left_running: true, ..Left::default() }, true);
        assert_eq!(registering.len(), 2);
        assert!(registering[0].en.contains(r"may still write in X:\Root:"), "{}", registering[0]);
        assert!(registering[0].zh.contains("重启电脑"), "{}", registering[0]);
        assert!(registering[1].en.starts_with("Then delete the whole"));
    }

    /// What a failure can leave at most: the Runtime under its pause, the watchdog, two shortcuts.
    fn everything() -> Left {
        Left {
            running: true,
            closed: false,
            stopped_on_failure: false,
            pause: Pause::Held,
            watchdog: true,
            shortcuts: vec![PathBuf::from(r"X:\Desk\a.lnk"), PathBuf::from(r"X:\Menu\b.lnk")],
            pre_laid_tools: None,
            phones: Vec::new(),
            bindings_dir: None,
            bindings: Vec::new(),
            bindings_unread: None,
            bind_left_running: false,
            runner_left_running: false,
        }
    }

    #[test]
    fn without_the_lab_entries_a_failure_names_no_command_line_of_the_lab() {
        let root = Path::new(r"\\?\X:\Root\");
        let all = cleanup(root, &everything(), false);
        // The same steps, in the same order.
        assert_eq!(all.len(), cleanup(root, &everything(), true).len());
        assert!(!all.iter().any(|said| said.en.contains("actinglab") || said.zh.contains("actinglab")), "{all:?}");
        // The Runtime by the console's own button alone.
        assert!(all[0].zh.contains(r"X:\Root\ui\acui.exe 长按「请求关闭」") && all[0].zh.contains("挂着首次暂停"), "{}", all[0]);
        assert!(all[0].en.contains(r#"open X:\Root\ui\acui.exe and hold "Request Shutdown"."#), "{}", all[0]);
        // The watchdog's task in the Task Scheduler, by its name and the root it names.
        assert_eq!(all[1], watchdog_task_said(r"X:\Root"));
        assert!(all[1].en.contains("Task Scheduler") && all[1].en.contains("\"ActingCommand Runtime watchdog\""), "{}", all[1]);
        assert!(all[1].zh.contains("任务计划程序") && all[1].zh.contains(r"说明里写着 X:\Root 的"), "{}", all[1]);
        // Every other kind of what was left reads as before.
        for left in [
            Left { running: true, pause: Pause::Unconfirmed, ..Left::default() },
            Left { running: true, ..Left::default() },
            Left { closed: true, pause: Pause::Held, ..Left::default() },
            Left { shortcuts: vec![PathBuf::from(r"X:\Desk\a.lnk")], ..Left::default() },
            Left { bind_left_running: true, ..Left::default() },
        ] {
            let without = cleanup(root, &left, false);
            assert_eq!(without.len(), cleanup(root, &left, true).len());
            assert!(!without.iter().any(|said| said.en.contains("actinglab") || said.en.contains("shutdown --wait")), "{without:?}");
        }
    }

    #[test]
    fn the_tools_laid_before_the_install_never_hold_the_mcp_programs() {
        let file = |path: &str| ManifestFile { path: path.to_owned(), size_bytes: 1, sha256: "0".repeat(64) };
        let files = vec![
            file("actinglab.exe"),
            file("actinglab-mcp.exe"),
            file("actingcommand-mcp-entry-g2.exe"),
            file("actingwatch.exe"),
            file("platform-tools/adb.exe"),
        ];
        fn paths(laid: Vec<&ManifestFile>) -> Vec<String> {
            laid.into_iter().map(|file| file.path.clone()).collect()
        }
        // Before the install, and step 2 without the entries: the Lab and the rest, no MCP program.
        let without = vec!["actinglab.exe", "actingwatch.exe", "platform-tools/adb.exe"];
        assert_eq!(paths(laid_files(Program::Tools, &files, false)), without);
        // Step 2 with the entries: every file.
        assert_eq!(paths(laid_files(Program::Tools, &files, true)).len(), files.len());
        // Nothing else does without them.
        assert_eq!(paths(laid_files(Program::Runtime, &files, false)).len(), files.len());
        assert_eq!(paths(laid_files(Program::Console, &files, false)).len(), files.len());
    }

    #[test]
    fn a_shortcut_names_its_root_folder_and_numbers_a_taken_name() {
        assert_eq!(shortcut_name(Lang::Zh, "AC2", 1), "ActingCommand 监控台（AC2）.lnk");
        assert_eq!(shortcut_name(Lang::Zh, "AC2", 2), "ActingCommand 监控台（AC2 2）.lnk");
        assert_eq!(shortcut_name(Lang::En, "AC2", 1), "ActingCommand Console (AC2).lnk");
        assert_eq!(shortcut_name(Lang::En, "AC2", 3), "ActingCommand Console (AC2 3).lnk");
        assert_eq!(shortcut_name(Lang::En, "AC2", 0), "ActingCommand Console (AC2).lnk");
    }
}
