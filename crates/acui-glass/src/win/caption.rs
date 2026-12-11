// SPDX-License-Identifier: GPL-3.0-only
//! #524 509p: the system's title bar of a window in the system's frame, drawn in the console's
//! look: the system's dark title bar or not (`DWMWA_USE_IMMERSIVE_DARK_MODE`, Windows 10 1809 and
//! later), and its colour black or the system's own (`DWMWA_CAPTION_COLOR`, Windows 11 only).
//! Each attribute is asked on its own; one the system refuses says which and what it returned.

use std::ffi::c_void;
use std::mem::size_of_val;

use raw_window_handle::HasWindowHandle;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWINDOWATTRIBUTE,
};

use super::hwnd;
use crate::{CaptionSet, GlassError};

/// Black as a COLORREF (0x00BBGGRR).
const BLACK: u32 = 0x0000_0000;

pub fn set_caption(window: &impl HasWindowHandle, dark: bool, black: bool) -> Result<CaptionSet, GlassError> {
    let hwnd = hwnd::of_window(window)?;
    let mode: i32 = i32::from(dark);
    let color: u32 = if black { BLACK } else { DWMWA_COLOR_DEFAULT };
    Ok(CaptionSet {
        dark_mode: set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, "DWMWA_USE_IMMERSIVE_DARK_MODE", &mode),
        color: set(hwnd, DWMWA_CAPTION_COLOR, "DWMWA_CAPTION_COLOR", &color),
    })
}

/// One attribute set to `value`; refused, the attribute's name and number, and what the system
/// returned (its HRESULT and message).
fn set<T>(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, name: &str, value: &T) -> Result<(), String> {
    // SAFETY: the pointer and the size describe `value`, which outlives the call; a stale handle
    // only makes the call fail.
    unsafe {
        DwmSetWindowAttribute(hwnd, attribute, value as *const T as *const c_void, size_of_val(value) as u32)
    }
    .map_err(|error| {
        format!(
            "{name} ({}) refused: HRESULT {:#010x} {}",
            attribute.0,
            error.code().0 as u32,
            error.message()
        )
    })
}
