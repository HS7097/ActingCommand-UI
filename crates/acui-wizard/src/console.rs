// SPDX-License-Identifier: GPL-3.0-only
//! The console's settings file of this root, `<root>\acui.toml`, which the console reads in its
//! root mode. The wizard writes `lang`, the language it ran in, then `developer = "yes"` when the
//! options page's developer declaration is ticked and `agent_harness = "yes"` when its agent
//! harness box is; every other key keeps the console's default by being absent (an undeclared
//! developer and no agent harness included), and no path key is written (the console takes its
//! paths from the root). The format is the console's own (`crates/acui-app/src/settings.rs`: its
//! header line, `key = "value"`; the keys and their one value are `acui_model::developer`'s and
//! `acui_model::agent_harness`'s). The global `%APPDATA%\ActingCommand\acui.toml` is never
//! written.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::text::{Lang, Said};

pub const SETTINGS_FILE: &str = "acui.toml";
/// The first line of a settings file the console creates (`settings.rs` `HEADER`).
const HEADER: &str = "# ActingCommand 监控台 / ActingCommand Console";
/// The developer declaration's line (`acui_model::developer`: its key and its one value). The
/// console shows the switches only a developer should see while the file holds it.
const DEVELOPER_LINE: &str = "developer = \"yes\"";
/// The agent harness's line (`acui_model::agent_harness`: its key and its one value). With the
/// developer's, the console shows how to use the Lab directly while the file holds either.
const AGENT_HARNESS_LINE: &str = "agent_harness = \"yes\"";

/// The file's whole text: the header, `lang`, the developer declaration's line when `developer`
/// (the options page's 「我是开发者／我知道我在做什么」) is ticked, and the agent harness's line
/// when `agent_harness` (「已装智能体 harness（要用它做资源和目标）」) is.
pub fn settings_text(lang: Lang, developer: bool, agent_harness: bool) -> String {
    let mut text = format!("{HEADER}\nlang = \"{}\"\n", lang.wire());
    for (ticked, line) in [(developer, DEVELOPER_LINE), (agent_harness, AGENT_HARNESS_LINE)] {
        if ticked {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

/// Writes `<root>\acui.toml`, a new file.
pub fn write_settings(root: &Path, lang: Lang, developer: bool, agent_harness: bool) -> Result<PathBuf, Said> {
    let path = root.join(SETTINGS_FILE);
    let failed = |error: &dyn std::fmt::Display| {
        Said::new("写不进监控台设置文件", "the console's settings file cannot be written")
            .with(format!("{}: {error}", path.display()))
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| failed(&error))?;
    file.write_all(settings_text(lang, developer, agent_harness).as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| failed(&error))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_developer_line_follows_lang_only_when_declared() {
        assert_eq!(
            settings_text(Lang::En, false, false),
            "# ActingCommand 监控台 / ActingCommand Console\nlang = \"en\"\n"
        );
        assert_eq!(
            settings_text(Lang::Zh, true, false),
            "# ActingCommand 监控台 / ActingCommand Console\nlang = \"zh\"\ndeveloper = \"yes\"\n"
        );
        // Undeclared, the file names no developer key at all, which the console reads as off.
        for lang in [Lang::Zh, Lang::En] {
            assert!(!settings_text(lang, false, false).contains("developer"));
            assert!(!settings_text(lang, false, true).contains("developer"));
        }
    }

    #[test]
    fn the_agent_harness_line_comes_only_when_ticked_after_the_developers() {
        assert_eq!(
            settings_text(Lang::En, false, true),
            "# ActingCommand 监控台 / ActingCommand Console\nlang = \"en\"\nagent_harness = \"yes\"\n"
        );
        assert_eq!(
            settings_text(Lang::Zh, true, true),
            "# ActingCommand 监控台 / ActingCommand Console\nlang = \"zh\"\ndeveloper = \"yes\"\nagent_harness = \"yes\"\n"
        );
        // Not ticked, the file names no agent_harness key at all, which the console reads as off.
        for lang in [Lang::Zh, Lang::En] {
            for developer in [false, true] {
                assert!(!settings_text(lang, developer, false).contains("agent_harness"));
            }
        }
    }
}
