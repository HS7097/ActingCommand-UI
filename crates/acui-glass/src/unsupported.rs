// SPDX-License-Identifier: GPL-3.0-only
//! Every platform but Windows: the system's frame stays, so there is never a
//! `Frame`, and the calls that take a key have nothing to act on.

use std::rc::Rc;

use raw_window_handle::HasWindowHandle;

use crate::{Capability, Fade, FrameEvent, Geometry, GlassError, Step};

fn unsupported() -> GlassError {
    GlassError { step: Step::Unsupported, detail: "the Aero frame exists only on Windows".to_owned() }
}

pub fn capability() -> Capability {
    Capability::SolidOnly
}

/// No system choice of light or dark is read here: the std widgets' own stands.
pub fn system_dark() -> Option<bool> {
    None
}

/// Nothing says here which window is in front or where the pointer is.
pub fn attended(_window: &impl HasWindowHandle) -> Option<bool> {
    None
}

/// Nor where the pointer is.
pub fn pointer_at(_window: &impl HasWindowHandle) -> Option<(i32, i32)> {
    None
}

/// No title bar attribute is asked here.
pub fn set_caption(
    _window: &impl HasWindowHandle,
    _dark: bool,
    _black: bool,
) -> Result<crate::CaptionSet, GlassError> {
    let none = || Err("no title bar attribute off Windows".to_owned());
    Ok(crate::CaptionSet { dark_mode: none(), color: none() })
}

/// No file dialog here: `done` is never called.
pub fn pick_picture(
    _window: &impl HasWindowHandle,
    _title: &str,
    _kinds: &str,
    _done: impl FnOnce(Result<Option<std::path::PathBuf>, String>) + Send + 'static,
) -> Result<(), String> {
    Err("no file dialog off Windows".to_owned())
}

/// No file dialog here: `done` is never called.
pub fn pick_file(
    _window: &impl HasWindowHandle,
    _title: &str,
    _kinds: &str,
    _patterns: &str,
    _remember: u128,
    _done: impl FnOnce(Result<Option<std::path::PathBuf>, String>) + Send + 'static,
) -> Result<(), String> {
    Err("no file dialog off Windows".to_owned())
}

/// No folder dialog here: `done` is never called.
pub fn pick_folder(
    _window: &impl HasWindowHandle,
    _title: &str,
    _done: impl FnOnce(Result<Option<std::path::PathBuf>, String>) + Send + 'static,
) -> Result<(), String> {
    Err("no folder dialog off Windows".to_owned())
}

pub fn attach(
    _window: &impl HasWindowHandle,
    _geometry: Geometry,
    _sigma: f32,
    _sink: Rc<dyn Fn(FrameEvent)>,
) -> Result<isize, GlassError> {
    Err(unsupported())
}

pub fn same_window(_key: isize, _window: &impl HasWindowHandle) -> bool {
    false
}

pub fn set_geometry(_key: isize, _geometry: Geometry) {}

pub fn set_chrome(_key: isize, _on: bool) {}

pub fn show_glass(_key: isize, _fade: Option<Fade>) -> Result<(), GlassError> {
    Err(unsupported())
}

pub fn fade_out(_key: isize, _fade: Fade) -> Result<(), GlassError> {
    Err(unsupported())
}

pub fn hide_glass(_key: isize) -> Result<(), GlassError> {
    Err(unsupported())
}

pub fn detach(_key: isize) -> Result<(), GlassError> {
    Err(unsupported())
}

pub fn detach_to_sink(_key: isize) {}
