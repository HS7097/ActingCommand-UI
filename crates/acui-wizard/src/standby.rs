// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #526 standby: the package an application rests by in place of its game's return-home
//! package. The owner's direction: it is set per application, from each of the three entries (the
//! wizard, the console, the Lab); none chosen, none is enabled. The wizard offers it on the
//! applications page and writes it into the configuration (`config`, `idle.standby_package` with
//! `idle.action` `return_home`; Runtime b550c845 `contracts/runtime-config.md:2457-2514`, "The
//! standby package").
//!
//! Since Runtime 0.12.200 the install set's own Lab can judge the packages offline. It takes
//! an unpacked game root, not the zip or the install root (Runtime a32c9b8d
//! `contracts/lab-operations.json:681-694`, `crates/lab-ops/src/standby.rs:310-351`). Only the
//! Lab decides eligibility. It leaves the application's binding and recognition models to the
//! Runtime, not the offline list.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use acui_host::child::{outcome_text, OnTimeout};
use acui_host::lab::{lab, words};
use serde::Deserialize;
use serde_json::Value;

use crate::devices::param_names;
use crate::tuning;
use crate::engine::{checked_bundle_zip, pre_lay_tools, unpack_bundle, LaidFor};
use crate::plan::standby_problem;
use crate::set::{VerifiedBundle, VerifiedSet};
use crate::{Lang, Said};

/// One game's answer to `standby packages`, shared by the applications that chose that game.
#[derive(Debug, Deserialize)]
pub struct Listing {
    servers: Vec<Server>,
    not_judged: Vec<String>,
    #[serde(default)]
    warnings: Vec<Warning>,
}

#[derive(Debug, Deserialize)]
struct Warning {
    outcome: Value,
}

#[derive(Debug, Deserialize)]
pub struct Server {
    game_id: String,
    server_id: String,
    pub packages: Vec<Package>,
    unfit_total: usize,
    unfit: Vec<Unfit>,
}

#[derive(Debug, Deserialize)]
struct Unfit {
    package_id: String,
    standby_problem: String,
}

#[derive(Debug, Deserialize)]
pub struct Package {
    pub package_id: String,
    title: Option<BTreeMap<String, String>>,
}

impl Package {
    /// Follow the console's title preference, keeping the id to tell like titles apart.
    pub fn label(&self, lang: Lang) -> String {
        let Some(titles) = &self.title else {
            return self.package_id.clone();
        };
        let locales: &[&str] = match lang {
            Lang::Zh => &["zh-Hans", "zh", "zh-CN", "en"],
            Lang::En => &["en"],
        };
        match locales.iter().find_map(|locale| titles.get(*locale)).or_else(|| titles.values().next()) {
            Some(title) if !title.is_empty() => format!("{title} ({})", self.package_id),
            _ => self.package_id.clone(),
        }
    }
}

impl Listing {
    pub fn server(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|server| server.server_id == id)
    }

    /// The Lab's warnings are for the game, the unfit registrations for one server.
    pub fn warnings(&self) -> Vec<String> {
        self.warnings.iter().map(|warning| outcome_text(&warning.outcome)).collect()
    }
}

impl Server {
    pub fn unavailable(&self) -> Vec<String> {
        self.unfit.iter().map(|row| format!("{} ({})", row.package_id, row.standby_problem)).collect()
    }
}

/// A missing or contradictory answer must not look like a server that registers nothing.
fn read_listing(game: &str, line: &Value) -> Result<Listing, Said> {
    let invalid = || Said::new("待机包列表的答复不完整或不一致", "the standby list is incomplete or inconsistent");
    let listing = Listing::deserialize(line).map_err(|error| invalid().with(error))?;
    if listing.servers.is_empty()
        || listing.warnings.iter().any(|warning| warning.outcome["code"].as_str().is_none())
        || !["application_game", "models_installed"].iter().all(|name| listing.not_judged.iter().any(|item| item.as_str() == *name))
    {
        return Err(invalid().with(game));
    }
    let mut servers = BTreeSet::new();
    for server in &listing.servers {
        let mut ids = BTreeSet::new();
        if server.game_id != game
            || server.server_id.is_empty()
            || !servers.insert(&server.server_id)
            || server.unfit_total != server.unfit.len()
            || server.unfit.iter().any(|row| row.standby_problem.is_empty())
            || server.packages.iter().map(|row| &row.package_id)
                .chain(server.unfit.iter().map(|row| &row.package_id))
                .any(|id| standby_problem(id).is_some() || !ids.insert(id))
        {
            return Err(invalid().with(format!("{} / {}", server.game_id, server.server_id)));
        }
    }
    Ok(listing)
}

/// Called on the applications page's worker, on request only. Nothing goes into the chosen
/// install folder. The only folder removed is the new, privately owned temporary copy; report
/// a failed removal even if the read itself failed.
pub fn registered_standby_packages(set: &VerifiedSet, game: &str) -> Result<Listing, Said> {
    let bundle = set.bundle(game).ok_or_else(|| {
        Said::new("安装集里没有这个游戏", "this game is absent from the install set").with(game)
    })?;
    let scratch = tempfile::Builder::new().prefix("acsetup-standby-").tempdir()
        .map_err(|error| Said::new("建不了待机包临时文件夹", "cannot create a temporary folder for the standby list").with(error))?;
    let result = list_in(scratch.path(), set, bundle);
    let path = scratch.path().to_path_buf();
    if let Err(error) = scratch.close() {
        let cleanup = Said::new("清理待机包临时文件夹失败", "could not remove the temporary standby folder")
            .with(format!("{}: {error}", path.display()));
        return Err(match result {
            Err(first) => first.with_said(&cleanup),
            Ok(_) => cleanup,
        });
    }
    result
}

fn list_in(root: &Path, set: &VerifiedSet, bundle: &VerifiedBundle) -> Result<Listing, Said> {
    // Only the checked layouts, never paths supplied by the window or by the Lab. Archive::extract
    // creates new regular files, never links. Refuse ambiguous trailing dots or spaces on Windows.
    let game = &bundle.entry.game;
    let safe = |path: &str| crate::archive::safe_relative(path) && !path.split('/').any(|part| part.ends_with([' ', '.']));
    if !crate::layout::plain_name(game) || !safe(game)
        || bundle.layout.iter().any(|(_, target)| !safe(target))
        || set.program(crate::manifest::Program::Tools).manifest.files.iter().any(|file| !safe(&file.path))
    {
        return Err(Said::new("待机包的解压路径无效", "invalid unpacking path for the standby list").with(game));
    }
    pre_lay_tools(set, root, LaidFor::Standby, &mut |_| {}).map_err(|failure| failure.reason)?;
    let help = lab(root, &words(&["help", "standby", "packages"]), tuning::get().lab_help(), OnTimeout::End)?;
    let params = help.line.as_ref().and_then(|line| param_names(line, "standby packages"));
    if !help.ok() || !params.is_some_and(|params| params.iter().any(|name| name == "root")) {
        return Err(Said::new(
            "安装集里的 Lab 未确认支持离线读取待机包（需要 Runtime 0.12.200 或更新版本）",
            "this set's Lab did not confirm support for offline standby lists (requires Runtime 0.12.200 or later)",
        ).with(help.reason()));
    }

    let packages = root.join("packages");
    fs::create_dir(&packages).map_err(|error| Said::new("建不了临时标准包目录", "cannot create the temporary package folder").with(error))?;
    checked_bundle_zip(bundle)?;
    let game_root = unpack_bundle(bundle, &packages, |_| {})?;
    let mut args = words(&["standby", "packages", "--root"]);
    args.push(game_root.into_os_string());
    // Read only, so ended at its time (`wizard_standby_check_seconds`).
    let answer = lab(root, &args, tuning::get().standby_check(), OnTimeout::End)?;
    if !answer.ok() || answer.outcome.code.as_deref() != Some("lab_operation_completed")
        || !matches!(answer.outcome.category.as_deref(), Some("success" | "info" | "warning"))
    {
        return Err(Said::new("Lab 没有读到待机包列表", "the Lab did not return a standby list").with(answer.reason()));
    }
    let line = answer.line.as_ref().ok_or_else(|| Said::new("Lab 没有返回结果行", "the Lab returned no result line"))?;
    read_listing(game, line)
}
