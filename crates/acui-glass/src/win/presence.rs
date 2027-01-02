// SPDX-License-Identifier: GPL-3.0-only
//! Whether a person is at a window: it is the foreground window, and the window under the
//! pointer belongs to it. Workflow #535: a device window renews its capture only then.

use raw_window_handle::HasWindowHandle;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetCursorPos, GetForegroundWindow, WindowFromPoint, GA_ROOT,
};

use super::hwnd;

/// Read now; none without a live handle, or where the system gives no pointer position.
pub fn attended(window: &impl HasWindowHandle) -> Option<bool> {
    let own = hwnd::of_window(window).ok()?;
    // SAFETY: GetForegroundWindow takes nothing and answers a handle, null when none is in front.
    if unsafe { GetForegroundWindow() } != own {
        return Some(false);
    }
    let mut point = POINT::default();
    // SAFETY: `point` outlives the call, which writes that one POINT and keeps nothing.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    // SAFETY: WindowFromPoint takes the point by value and answers a handle, null over no window.
    let under = unsafe { WindowFromPoint(point) };
    if under.is_invalid() {
        return Some(false);
    }
    // SAFETY: GetAncestor takes a handle and a flag by value and answers a handle, null for none.
    Some(unsafe { GetAncestor(under, GA_ROOT) } == own)
}
