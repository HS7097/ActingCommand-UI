// SPDX-License-Identifier: GPL-3.0-only
//! The touch and capture backends an emulator instance takes, and the pairing the Runtime
//! refuses: what the wizard offers for a MuMu instance and the console offers when it adds one.
//! A phone's backends are the wizard's own (`acui_wizard::config`).

use crate::text::Said;

/// The touch and capture backends an emulator takes (Runtime `contracts/runtime-config.md`,
/// the backend table; `scrcpy` is a handset's).
pub const TOUCH_BACKENDS: [&str; 4] = ["adb_shell_input", "maatouch", "minitouch", "nemu_ipc"];
pub const CAPTURE_BACKENDS: [&str; 3] = ["adb", "droidcast_raw", "nemu_ipc"];
/// Today's production pair (the same table: "Nemu capture beside any touch backend is today's
/// production"), the wizard's default.
pub const DEFAULT_BACKEND: &str = "nemu_ipc";

/// What is wrong with a backend pair, or `None`: each one an emulator takes, and Nemu touch only
/// beside Nemu capture (Runtime `contracts/runtime-config.md`, the backend pairing).
pub fn backend_problem(touch: &str, capture: &str) -> Option<Said> {
    if !TOUCH_BACKENDS.contains(&touch) {
        return Some(Said::new("触控后端不可用", "the touch backend is not one an emulator takes").with(touch));
    }
    if !CAPTURE_BACKENDS.contains(&capture) {
        return Some(Said::new("截图后端不可用", "the capture backend is not one an emulator takes").with(capture));
    }
    if touch == "nemu_ipc" && capture != "nemu_ipc" {
        return Some(Said::new(
            "触控 nemu_ipc 必须配截图 nemu_ipc",
            "Nemu touch needs Nemu capture",
        ));
    }
    None
}
