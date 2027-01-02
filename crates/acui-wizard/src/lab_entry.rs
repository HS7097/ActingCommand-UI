// SPDX-License-Identifier: GPL-3.0-only
//! The Lab's entries for agents and for people who use the Lab directly. The owner's decision:
//! 「勾了任意一个才lab……只要是用安装向导部署的话，都得问一句这个」. Whoever installs with the
//! wizard is asked on the options page whether they are a developer
//! ([`crate::plan::PlanOptions::developer`]) or have an agent harness that makes resources and
//! goals ([`crate::plan::PlanOptions::agent_harness`]); either box ticked lays the entries
//! ([`crate::plan::lab_entries`]). It is a question of the wizard, not a lock: another deployment
//! may do without it.
//!
//! With neither box ticked the install does without the two programs of the Tools an agent's MCP
//! client uses, [`MCP_PROGRAMS`] (Runtime `contracts/install-cli.md` at 287d6987, "Without the MCP
//! programs", lines 3708-3737; `crates/lab-rescue/src/install/manifest.rs` `OptionalPart::tools_files`):
//! they are not laid ([`lays`]), and the root is handed to the installer by `adopt --mcp false`
//! ([`adopt_words`]; the same contract, lines 225-245), which records `"without": ["mcp"]` in
//! `install\state.json` (lines 3396-3397) and keeps it through every update, rollback and undo.
//! `tools\actinglab.exe` is always laid: the wizard's own steps and the console run it. No
//! `mcp-entry\g2\` is placed and no MCP client is registered either way; the wizard never did.
//!
//! A Lab before 0.12.195 refuses `--mcp` as an unknown parameter, so before the install writes
//! anything of its own the set's Lab is asked with `help adopt` ([`ask`]), which reads only the
//! operation table its build embeds (`contracts/lab-operations.json` at 287d6987, the row `adopt`,
//! lines 3979-3997: its one parameter `mcp`). The table lives inside `actinglab.exe` and is in no
//! file of the Tools zip, so the Lab is run rather than read: from the Tools laid into the install
//! folder before the install, as the phone page lays them ([`crate::engine::pre_lay_tools`]), which
//! the install takes as its own. A Lab whose `adopt` does not take `mcp` stops the install before
//! it writes anything more, saying so ([`cannot_leave_out`]): the entries are never laid unasked.

use std::path::Path;

use serde_json::Value;

use crate::child::OnTimeout;
use crate::devices;
use crate::manifest::Program;
use crate::runtime::{self, Answer};
use crate::text::Said;
use crate::tuning;

/// The two programs of the Tools an agent's MCP client uses: the Lab's MCP server and the MCP
/// entry's second generation, each by its path in the Tools manifest (Runtime
/// `crates/lab-rescue/src/install/mcp_entry.rs` `SERVER_PROGRAM`, `mcp_config.rs`
/// `ENTRY_PROGRAM`).
pub const MCP_PROGRAMS: [&str; 2] = ["actinglab-mcp.exe", "actingcommand-mcp-entry-g2.exe"];
/// The Lab's row that hands the root to the installer, and its parameter that leaves the MCP
/// programs out.
pub const ADOPT_ROW: &str = "adopt";
pub const MCP_PARAM: &str = "mcp";

/// Whether `path`, a path of the Tools manifest, is one of [`MCP_PROGRAMS`], compared as Windows
/// compares names.
pub fn is_mcp_program(path: &str) -> bool {
    MCP_PROGRAMS.iter().any(|program| program.eq_ignore_ascii_case(path))
}

/// Whether the install lays `program`'s manifest file `path`: every file, but the Tools'
/// [`MCP_PROGRAMS`] when the Lab's entries are left out (`lab_entries` false).
pub fn lays(program: Program, path: &str, lab_entries: bool) -> bool {
    lab_entries || program != Program::Tools || !is_mcp_program(path)
}

/// The Lab's words that hand the root to the installer: `adopt` as before when the entries are
/// laid, `adopt --mcp false` when they are left out.
pub fn adopt_words(lab_entries: bool) -> &'static [&'static str] {
    if lab_entries {
        &[ADOPT_ROW]
    } else {
        &[ADOPT_ROW, "--mcp", "false"]
    }
}

/// Whether a `help adopt` answer lists `mcp` among the parameters of the row `adopt`
/// (`devices::param_names`): an answer for another row, or one with no parameters, does not.
pub fn takes_mcp(line: &Value) -> bool {
    devices::param_names(line, ADOPT_ROW).is_some_and(|names| names.iter().any(|name| name == MCP_PARAM))
}

/// What [`ask`] found: whether the Lab's `adopt` takes `--mcp`, and its answer, for the log.
#[derive(Debug, Clone)]
pub struct Asked {
    pub takes_mcp: bool,
    pub answer: Answer,
}

/// The root's Lab asked `actinglab --json help adopt` (see the module's description). An answer
/// that is no success, or does not list `mcp`, counts as a Lab that cannot leave the entries out.
pub fn ask(root: &Path) -> Result<Asked, Said> {
    let words = ["help", ADOPT_ROW].map(std::ffi::OsString::from);
    let answer = runtime::lab(root, &words, tuning::get().lab_help(), OnTimeout::End)?;
    let takes_mcp = answer.ok() && answer.line.as_ref().is_some_and(takes_mcp);
    Ok(Asked { takes_mcp, answer })
}

/// Why an install that leaves the Lab's entries out cannot go on with this set's Lab.
pub fn cannot_leave_out() -> Said {
    Said::new(
        "这套安装文件里的 Lab 不能不装给智能体和人直接用的入口（它的 adopt 不认 --mcp，Runtime 0.12.195 起才有）：要装这一套，就得勾「我是开发者」或「已装智能体 harness」（计划文件里的 developer 或 agent_harness）；向导不会不问就装上这两个入口",
        "this install set's Lab cannot leave out the entries for agents and for people to use it directly (its adopt does not take --mcp, which Runtime 0.12.195 brings): to install this set, tick \"I'm a developer\" or \"An agent harness is installed\" (developer or agent_harness in a plan file); the wizard never lays the two entries unasked",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_tools_mcp_programs_are_left_out_and_only_without_the_entries() {
        // A Tools manifest as Runtime 0.12.195 lists it (`.github/workflows/windows-remote-build.yml`
        // `$toolFiles`), with a file of `platform-tools`.
        let tools = [
            "actinglab.exe",
            "actingledger.exe",
            "actingwatch.exe",
            "actinglab-mcp.exe",
            "actingcommand-mcp-entry-g2.exe",
            "actingcommand-adb-guard.exe",
            "platform-tools/adb.exe",
        ];
        let laid = |lab_entries: bool| -> Vec<&str> {
            tools.iter().copied().filter(|path| lays(Program::Tools, path, lab_entries)).collect()
        };
        assert_eq!(laid(true), tools.to_vec());
        assert_eq!(
            laid(false),
            vec!["actinglab.exe", "actingledger.exe", "actingwatch.exe", "actingcommand-adb-guard.exe", "platform-tools/adb.exe"]
        );
        // The Lab's command line is always laid.
        assert!(lays(Program::Tools, "actinglab.exe", false));
        // Names as Windows compares them; a file of that name in a folder of its own is another.
        assert!(!lays(Program::Tools, "ActingLab-MCP.exe", false));
        assert!(lays(Program::Tools, "sub/actinglab-mcp.exe", false));
        // Only the Tools do without them.
        for program in [Program::Runtime, Program::Console] {
            for path in MCP_PROGRAMS {
                assert!(lays(program, path, false), "{program:?} {path}");
            }
        }
    }

    #[test]
    fn adopt_leaves_the_programs_out_only_without_the_entries() {
        assert_eq!(adopt_words(true), ["adopt"]);
        assert_eq!(adopt_words(false), ["adopt", "--mcp", "false"]);
    }

    /// A `help <row>` answer (Runtime `apps/actinglab/src/cli_help.rs` `Entry::value`; the other
    /// members left out).
    fn help(row: &str, names: &[&str]) -> Value {
        let params: Vec<Value> = names
            .iter()
            .map(|name| json!({"name": name, "form": "option", "type": "boolean", "required": false}))
            .collect();
        json!({"command": {"name": row, "module": "rescue", "params": params}, "outcome": {"code": "x", "category": "success"}})
    }

    #[test]
    fn a_lab_leaves_the_entries_out_only_when_its_adopt_takes_mcp() {
        // Runtime 0.12.195 on.
        assert!(takes_mcp(&help("adopt", &["mcp"])));
        // Before it the row has no parameter.
        assert!(!takes_mcp(&help("adopt", &[])));
        // Another row's `mcp`, another parameter, a group's answer, a row without params.
        assert!(!takes_mcp(&help("new", &["mcp"])));
        assert!(!takes_mcp(&help("adopt", &["mcp_entries"])));
        assert!(!takes_mcp(&json!({"group": "adopt", "members": []})));
        assert!(!takes_mcp(&json!({"command": {"name": "adopt"}})));
        assert!(!takes_mcp(&json!({"outcome": {"code": "actingctl_usage_invalid", "category": "error"}})));
        // The refusal names both of the cases the person can choose from.
        let said = cannot_leave_out();
        assert!(said.zh.contains("我是开发者") && said.zh.contains("已装智能体 harness"), "{said}");
        assert!(said.en.contains("--mcp") && said.en.contains("agent_harness"), "{said}");
    }
}
