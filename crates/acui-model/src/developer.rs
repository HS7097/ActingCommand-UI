// SPDX-License-Identifier: GPL-3.0-only
//! The developer declaration, in the owner's words 「我是开发者／我知道我在做什么」 ("I'm a
//! developer / I know what I'm doing"), unticked by default. It is a gate and nothing more:
//! declared, the console shows the switches only a developer should see; not declared, they stay
//! hidden and keep their defaults. The Lab does not read it.
//!
//! The settings file `acui.toml` holds it as [`KEY`]: [`DECLARED`] is declared, and no line of
//! the key is not. Any other value is an issue the settings reader says, the line kept, and is
//! not declared. The setup wizard writes the line when its options page's box is ticked; the
//! console's settings page writes it, or removes the key's lines, as its switch turns.

/// The key in the settings file.
pub const KEY: &str = "developer";

/// The key's one value: declared.
pub const DECLARED: &str = "yes";

/// Whether a value of the key, its quotes stripped, declares: only [`DECLARED`], as written.
/// Any other value is one the reader says is unknown, and is not declared.
pub fn is_declared(value: &str) -> bool {
    value == DECLARED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_yes_declares() {
        assert!(is_declared("yes"));
        for other in ["", "no", "Yes", "YES", "true", "1", " yes", "yes ", "\"yes\""] {
            assert!(!is_declared(other), "{other:?}");
        }
    }
}
