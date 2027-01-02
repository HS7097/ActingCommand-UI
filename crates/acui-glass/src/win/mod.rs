// SPDX-License-Identifier: GPL-3.0-only
//! Windows: the frame's native half. A subclass on each window gives it its own
//! hit test and holds its state (`subclass`); a second window under it carries
//! its glass (`underlay`), through Composition (`context`) and a blur (`gaussian`).

mod caption;
mod context;
mod dwm;
mod gaussian;
mod hittest;
mod hwnd;
mod pick;
mod presence;
mod scheme;
mod subclass;
mod underlay;

pub use subclass::{
    attach, detach, detach_to_sink, fade_out, hide_glass, same_window, set_chrome, set_geometry, show_glass,
};

pub use caption::set_caption;
pub use pick::{pick_file, pick_folder, pick_picture};
pub use presence::{attended, pointer_at};
pub use scheme::system_dark;

use crate::Capability;

pub fn capability() -> Capability {
    Capability::Glass
}
