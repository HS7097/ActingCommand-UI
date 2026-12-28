// SPDX-License-Identifier: GPL-3.0-only
//! The agent harness, in the setup wizard's words 「已装智能体 harness（要用它做资源和目标）」 ("An
//! agent harness is installed (to make resources and goals with it)"), unticked by default. With
//! the developer declaration (`developer`) it is the gate of what the console shows a person of
//! the Lab used directly: the command lines of the Lab it would have them run, which it never runs
//! itself ([`lab_entries_shown`]). The owner's decision is that whoever installs with the wizard
//! is asked (「勾了任意一个才lab……只要是用安装向导部署的话，都得问一句这个」): with neither ticked
//! the wizard leaves the Lab's entries for agents (its MCP programs) out, and the console does not
//! show how to use the Lab directly. The Lab does not read it.
//!
//! The settings file `acui.toml` holds it as [`KEY`]: [`DECLARED`] is installed, and no line of
//! the key is not. Any other value is an issue the settings reader says, the line kept, and is
//! not installed. The setup wizard writes the line when its options page's box is ticked; the
//! console's settings page writes it, or removes the key's lines, as its switch turns.

/// The key in the settings file.
pub const KEY: &str = "agent_harness";

/// The key's one value: installed. The developer declaration's own (`developer::DECLARED`).
pub const DECLARED: &str = crate::developer::DECLARED;

/// Whether a value of the key, its quotes stripped, says installed: only [`DECLARED`], as
/// written. Any other value is one the reader says is unknown, and is not installed.
pub fn is_declared(value: &str) -> bool {
    value == DECLARED
}

/// Whether the console shows a person how to use the Lab directly (a command line of the Lab to
/// run): when the developer declaration is made or the agent harness is installed, as the
/// settings page's switches stand now.
pub fn lab_entries_shown(developer: bool, agent_harness: bool) -> bool {
    developer || agent_harness
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_yes_says_installed() {
        assert!(is_declared("yes"));
        for other in ["", "no", "Yes", "YES", "true", "1", " yes", "yes ", "\"yes\""] {
            assert!(!is_declared(other), "{other:?}");
        }
        // The same one value as the developer declaration, and its own key.
        assert_eq!(DECLARED, crate::developer::DECLARED);
        assert_ne!(KEY, crate::developer::KEY);
    }

    #[test]
    fn either_switch_shows_the_lab_and_neither_hides_it() {
        assert!(!lab_entries_shown(false, false));
        assert!(lab_entries_shown(true, false));
        assert!(lab_entries_shown(false, true));
        assert!(lab_entries_shown(true, true));
    }
}
