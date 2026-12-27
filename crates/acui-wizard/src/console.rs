// SPDX-License-Identifier: GPL-3.0-only
//! The console's settings file of this root, `<root>\acui.toml`, which the console reads in its
//! root mode. The wizard writes `lang`, the language it ran in, and, when the options page's
//! developer declaration is ticked, `developer = "yes"` after it; every other key keeps the
//! console's default by being absent (an undeclared developer included), and no path key is
//! written (the console takes its paths from the root). The format is the console's own
//! (`crates/acui-app/src/settings.rs`: its header line, `key = "value"`; the developer key and
//! value are `acui_model::developer`'s). The global `%APPDATA%\ActingCommand\acui.toml` is never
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

/// The file's whole text: the header, `lang`, and the developer declaration's line when
/// `developer` (the options page's 「我是开发者／我知道我在做什么」) is ticked.
pub fn settings_text(lang: Lang, developer: bool) -> String {
    let mut text = format!("{HEADER}\nlang = \"{}\"\n", lang.wire());
    if developer {
        text.push_str(DEVELOPER_LINE);
        text.push('\n');
    }
    text
}

/// Writes `<root>\acui.toml`, a new file.
pub fn write_settings(root: &Path, lang: Lang, developer: bool) -> Result<PathBuf, Said> {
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
    file.write_all(settings_text(lang, developer).as_bytes())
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
            settings_text(Lang::En, false),
            "# ActingCommand 监控台 / ActingCommand Console\nlang = \"en\"\n"
        );
        assert_eq!(
            settings_text(Lang::Zh, true),
            "# ActingCommand 监控台 / ActingCommand Console\nlang = \"zh\"\ndeveloper = \"yes\"\n"
        );
        // Undeclared, the file names no developer key at all, which the console reads as off.
        for lang in [Lang::Zh, Lang::En] {
            assert!(!settings_text(lang, false).contains("developer"));
        }
    }
}
