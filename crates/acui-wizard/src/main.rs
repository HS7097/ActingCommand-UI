// SPDX-License-Identifier: GPL-3.0-only
//! `acsetup`, the 0.12 setup wizard. Without arguments it opens its window (`gui`, UI-W2b);
//! with a command it is a command line that writes to the caller's console. Both share the
//! whole back end (`acui_wizard`). The release build is a window program, so no black console
//! window comes up when it is opened from Explorer; its command line attaches to the console
//! it was started from.
//!
//! Exit codes: 0 done, 1 failed (stderr says which step and why; the window: the install
//! failed or the window could not open), 2 usage.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
mod gui;

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use acui_wizard::manifest::Program;
use acui_wizard::mumu::{self, Discovery};
use acui_wizard::occupancy::{self, OtherRoot};
use acui_wizard::plan::{lab_entries, parse_plan};
use acui_wizard::root::size_text;
use acui_wizard::set::{verify_set, VerifiedSet};
use acui_wizard::tuning::{self, FILE_NAME};
use acui_wizard::winpath::strip_verbatim;
use acui_wizard::{cleanup, install, watchdog_task_said, Event, Request, Said, Step};

const USAGE: &str = "\
acsetup — ActingCommand 安装向导 / setup wizard (0.12)

  acsetup
      不带参数：打开安装向导窗口 / without arguments: opens the setup window
  acsetup check-set --set <安装集文件夹 / install set folder>
      只核对安装集，打印摘要 / checks the install set only and prints what it holds
  acsetup discover [--mumu-root <MuMu 文件夹 / folder>]
      列出 MuMu 里的模拟器和别的 ActingCommand 用着的模拟器（只读）
      / lists MuMu's emulators and those another ActingCommand uses (read only)
  acsetup install --set <文件夹 / folder> --root <新的安装文件夹 / new install folder> --plan <plan.json>
      照计划安装 / installs as the plan says";

const EXIT_CODES: &str = "退出码 / exit codes: 0 完成 / done, 1 失败 / failed, 2 用法 / usage";

/// The usage: the commands, the settings file's keys as the wizard reads them, the exit codes.
fn usage_text() -> String {
    format!("{USAGE}\n\n{}\n\n{EXIT_CODES}", tuning::help_text())
}

const SET_LIMIT: u64 = 1 << 20;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    // `acsetup.toml` beside this program, read once for the whole run, the window's or the
    // command line's, before any wait is taken; the wizard never writes it.
    let kept = tuning::set(tuning::beside_program());
    if arguments.is_empty() {
        // The window says what the file held that could not be taken on its first page.
        return gui::run();
    }
    desktop::attach_console();
    if !kept {
        eprintln!("{FILE_NAME} 已经读过一次，这次不再读 / {FILE_NAME} was read already and is not read again");
    }
    for issue in tuning::issues() {
        eprintln!("{issue}");
    }
    let Some(command) = arguments.first().and_then(|word| word.to_str()).map(str::to_owned) else {
        eprintln!("{}", usage_text());
        return ExitCode::from(2);
    };
    let flags = match parse_flags(&arguments[1..]) {
        Ok(flags) => flags,
        Err(problem) => return usage(&problem),
    };
    match command.as_str() {
        "-h" | "--help" | "help" if arguments.len() == 1 => {
            println!("{}", usage_text());
            ExitCode::SUCCESS
        }
        "check-set" => match only(&flags, &["--set"]).and_then(|()| required(&flags, "--set")) {
            Ok(set) => check_set(&set),
            Err(problem) => usage(&problem),
        },
        "discover" => match only(&flags, &["--mumu-root"]) {
            Ok(()) => discover(flags.iter().find(|(flag, _)| flag == "--mumu-root").map(|(_, value)| PathBuf::from(value))),
            Err(problem) => usage(&problem),
        },
        "install" => {
            let parsed = only(&flags, &["--set", "--root", "--plan"]).and_then(|()| {
                Ok((required(&flags, "--set")?, required(&flags, "--root")?, required(&flags, "--plan")?))
            });
            match parsed {
                Ok((set, root, plan)) => run_install(&set, &root, &plan),
                Err(problem) => usage(&problem),
            }
        }
        other => usage(&format!("unknown command {other}")),
    }
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("{problem}\n\n{}", usage_text());
    ExitCode::from(2)
}

/// `--flag value` pairs, each flag once.
fn parse_flags(words: &[OsString]) -> Result<Vec<(String, OsString)>, String> {
    let mut flags: Vec<(String, OsString)> = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let Some(flag) = word.to_str().filter(|flag| flag.starts_with("--")) else {
            return Err(format!("unexpected argument {}", word.to_string_lossy()));
        };
        let Some(value) = words.next() else {
            return Err(format!("{flag} needs a value"));
        };
        if flags.iter().any(|(seen, _)| seen == flag) {
            return Err(format!("{flag} is given twice"));
        }
        flags.push((flag.to_owned(), value.clone()));
    }
    Ok(flags)
}

fn only(flags: &[(String, OsString)], allowed: &[&str]) -> Result<(), String> {
    match flags.iter().find(|(flag, _)| !allowed.contains(&flag.as_str())) {
        Some((flag, _)) => Err(format!("unknown option {flag}")),
        None => Ok(()),
    }
}

/// The flag's value as an absolute path.
fn required(flags: &[(String, OsString)], name: &str) -> Result<PathBuf, String> {
    let value = flags
        .iter()
        .find(|(flag, _)| flag == name)
        .map(|(_, value)| PathBuf::from(value))
        .ok_or_else(|| format!("{name} is required"))?;
    std::path::absolute(&value).map_err(|error| format!("{name} {}: {error}", value.display()))
}

fn failed(said: &Said) -> ExitCode {
    eprintln!("失败 / failed: {said}");
    ExitCode::FAILURE
}

/// Prints the set's events: lines as they come, the hashing every tenth.
fn printer() -> impl FnMut(Event) {
    let mut shown = u64::MAX;
    move |event| match event {
        Event::Started(step) => println!("[{}/{}] {}", step.number(), Step::ALL.len(), step.title()),
        Event::Finished(step, said) => println!("[{}/{}] 完成 / done: {said}", step.number(), Step::ALL.len()),
        Event::Skipped(step, said) => println!("[{}/{}] 跳过 / skipped: {said}", step.number(), Step::ALL.len()),
        Event::Failed(step, said) => eprintln!("[{}/{}] 失败 / failed: {said}", step.number(), Step::ALL.len()),
        Event::Line(said) => println!("  {said}"),
        // The window's words for what the lines here say in full.
        Event::Plain(_) => {}
        Event::Bytes { done, total } => {
            let tenth = if total == 0 { 10 } else { done.saturating_mul(10) / total };
            if tenth != shown {
                shown = tenth;
                println!("  … {}% ({} / {})", tenth * 10, size_text(done), size_text(total));
            }
        }
    }
}

fn check_set(dir: &Path) -> ExitCode {
    let mut print = printer();
    let set = match verify_set(dir, &mut print) {
        Ok(set) => set,
        Err(error) => return failed(&error.said),
    };
    print_set(&set);
    println!("全部核对通过 / every file checked");
    ExitCode::SUCCESS
}

fn print_set(set: &VerifiedSet) {
    let runtime = &set.set.runtime;
    let console = &set.set.console;
    println!("安装集 / install set: {}", set.set.label);
    println!(
        "  Runtime {} {} (package [{}, {}])",
        runtime.tag, runtime.commit, set.package_range[0], set.package_range[1]
    );
    println!("  监控台 / console {} {}", console.tag, console.commit);
    for program in Program::ALL {
        let verified = set.program(program);
        println!(
            "  {}: {} files, {}",
            program.label(),
            verified.manifest.files.len(),
            size_text(verified.bytes)
        );
    }
    for bundle in &set.bundles {
        let servers: Vec<String> = bundle
            .game
            .servers
            .iter()
            .map(|server| format!("{} {} ({})", server.server, server.label, server.application_id))
            .collect();
        println!(
            "  游戏 / game {} 「{}」: {} packs, package [{}, {}], servers {}, {} licence files",
            bundle.entry.game,
            bundle.game.label,
            bundle.index.packs.len(),
            bundle.package[0],
            bundle.package[1],
            servers.join("; "),
            bundle.entry.files.len()
        );
    }
    println!(
        "  视觉 / vision {}: {} files{}, {} model licence files, {}",
        set.set.vision.provider,
        set.set.vision.files.len(),
        if set.set.carries_directml() { " (with DirectML, unused by the cpu provider)" } else { "" },
        set.set.vision.licenses.len(),
        size_text(set.vision_bytes)
    );
    println!(
        "  全部游戏约需 / all games need about {}",
        size_text(set.space_needed(&set.bundles.iter().map(|bundle| bundle.entry.game.clone()).collect::<Vec<_>>()))
    );
}

fn discover(given: Option<PathBuf>) -> ExitCode {
    let mut notes = Vec::new();
    let discovery = mumu::discover(given.as_deref(), tuning::get().mumu_query(), &mut |said: Said| notes.push(said));
    let others = occupancy::scan(&mut |said: Said| notes.push(said));
    for note in &notes {
        println!("  {note}");
    }
    print_discovery(&discovery, &others);
    match (&discovery.problem, discovery.absent) {
        (Some(problem), false) => failed(problem),
        _ => ExitCode::SUCCESS,
    }
}

fn print_discovery(discovery: &Discovery, others: &[OtherRoot]) {
    match &discovery.found {
        Some(found) => println!(
            "MuMu: {} ({}), {}, version {}",
            found.root.display(),
            found.source.said(),
            found.manager.display(),
            discovery.version.as_deref().unwrap_or("?")
        ),
        None => println!("MuMu: -"),
    }
    if let Some(problem) = &discovery.problem {
        println!("  {problem}");
    }
    for instance in &discovery.instances {
        let state = if instance.running { "运行中 / running" } else { "未运行 / stopped" };
        let port = instance.adb_port.map_or_else(String::new, |port| format!(" adb {port}"));
        let used = match occupancy::used_by(others, instance) {
            Some((other, alias)) => format!(
                "；已被别的 ActingCommand 用着 / in use by another ActingCommand: {} ({alias})",
                other.name()
            ),
            None => String::new(),
        };
        println!("  #{} {} [{state}]{port}{used}", instance.index, instance.name);
    }
    for other in others {
        let process = other.pid.map_or_else(|| "(watchdog task)".to_owned(), |pid| format!("pid {pid}"));
        let root = other.root.as_ref().map_or_else(|| "?".to_owned(), |root| root.display().to_string());
        match (&other.instances, &other.unknown) {
            (Some(instances), _) => {
                let listed: Vec<String> = instances
                    .iter()
                    .map(|used| match (used.index, &used.name, &used.serial, used.port) {
                        (Some(index), _, _, _) => format!("{} #{index}", used.alias),
                        (None, Some(name), _, _) => format!("{} \"{name}\"", used.alias),
                        (None, None, Some(serial), _) => format!("{} {serial}", used.alias),
                        (None, None, None, Some(port)) => format!("{} adb {port}", used.alias),
                        (None, None, None, None) => format!("{} ?", used.alias),
                    })
                    .collect();
                println!("ActingCommand {process} {root}: {}", listed.join(", "));
            }
            (None, Some(reason)) => println!("ActingCommand {process} {root}: ? ({reason})"),
            (None, None) => println!("ActingCommand {process} {root}: ?"),
        }
    }
}

fn run_install(set_dir: &Path, root: &Path, plan_path: &Path) -> ExitCode {
    let plan = match read_small(plan_path).and_then(|bytes| parse_plan(&bytes)) {
        Ok(plan) => plan,
        Err(said) => return failed(&said),
    };
    let request = Request {
        set_dir: set_dir.to_path_buf(),
        root: root.to_path_buf(),
        plan,
        // The command line lays nothing before the install: it has no phone page. Without the
        // Lab's entries the install's own checks lay the Tools to ask their Lab (`lab_entry`).
        pre_laid: None,
        // Nor a phone: a plan file holds none (`parse_plan`), so no key salt is needed.
        key_salt: None,
    };
    // Whether the Lab's entries for agents and for people are laid, and so whether a command
    // line of the Lab is shown.
    let entries = lab_entries(&request.plan.options);
    let mut print = printer();
    match install(&request, &mut print) {
        Ok(done) => {
            println!("安装完成 / installed: {}", done.root.display());
            println!("  监控台 / console: {}", done.console.display());
            println!("  配置 / configuration: {}", done.config.display());
            println!("  日志 / log: {}", done.log.display());
            for shortcut in &done.shortcuts {
                println!("  已建快捷方式 / shortcut created: {}", shortcut.display());
            }
            // Each application's external program and standby package, as the install wrote them.
            for runner in &done.runners {
                let version = runner.version.as_deref().unwrap_or("?");
                println!(
                    "  {} 的外部程序 / external program of {}: {} {version} ← {} ({})",
                    runner.alias, runner.alias, runner.kind, runner.home, runner.runner
                );
            }
            for (alias, package) in &done.standby {
                println!("  {alias} 的待机包 / standby package of {alias}: {package}");
            }
            for backup in &done.runner_backups {
                println!("  接外部程序之前的设置留底 / the settings before an external program was attached, kept: {backup}");
            }
            if request.plan.options.developer {
                println!("  已声明是开发者：监控台会显示只给开发者用的开关 / declared a developer: the console shows the switches meant only for developers");
            }
            if request.plan.options.agent_harness {
                println!("  已装智能体 harness：监控台会显示怎样直接用 Lab / an agent harness is installed: the console shows how to use the Lab directly");
            }
            if entries {
                println!("  已装 Lab 给智能体和人直接用的入口 / the Lab's entries for agents and for people are laid");
            } else {
                println!("  没装 Lab 给智能体和人直接用的入口（MCP） / the Lab's entries for agents and for people (MCP) are left out");
            }
            if done.paused {
                println!("  所有应用已暂停：在监控台确认无误后点「全部开始执勤」 / every application is paused: after a look in the console, press \"put all on duty\"");
            } else if done.instances > 0 {
                println!("  没有先暂停：ActingCommand 一启动，应用就开始执勤 / no first-start pause: the applications go on duty as soon as ActingCommand runs");
            }
            if done.watchdog && entries {
                let actinglab = done.root.join("tools").join("actinglab.exe");
                println!(
                    "  看门狗已装；删除这个文件夹前先运行 / the watchdog is installed; before deleting this folder, run: \"{}\" watchdog uninstall",
                    actinglab.display()
                );
            } else if done.watchdog {
                // No command line of the Lab without its entries: the task in the Task Scheduler.
                let root = strip_verbatim(&done.root.to_string_lossy()).trim_end_matches(['\\', '/']).to_owned();
                println!("  看门狗已装；删除这个文件夹前先 / the watchdog is installed; before deleting this folder: {}", watchdog_task_said(&root));
            }
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("{failure}");
            if let Some(log) = &failure.log {
                eprintln!("日志 / log: {}", log.display());
            }
            if failure.wrote {
                eprintln!("已写的东西原样留着，向导不删除任何东西；要重来，请照下面做 / what was written stays as it is, the wizard deletes nothing; to start again:");
                for (at, step) in cleanup(root, &failure.left, entries).iter().enumerate() {
                    eprintln!("  {}. {step}", at + 1);
                }
            }
            ExitCode::FAILURE
        }
    }
}

fn read_small(path: &Path) -> Result<Vec<u8>, Said> {
    let unreadable = |error: &dyn std::fmt::Display| {
        Said::new("文件读不出", "the file cannot be read").with(format!("{}: {error}", path.display()))
    };
    let file = fs::File::open(path).map_err(|error| unreadable(&error))?;
    let mut bytes = Vec::new();
    file.take(SET_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| unreadable(&error))?;
    if bytes.len() as u64 > SET_LIMIT {
        return Err(unreadable(&"larger than 1 MiB"));
    }
    Ok(bytes)
}
