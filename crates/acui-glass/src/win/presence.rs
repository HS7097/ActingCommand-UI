// SPDX-License-Identifier: GPL-3.0-only
//! Whether a person is at a window: it is the foreground window, and the window under the
//! pointer belongs to it. Workflow #535: a device window renews its capture only then. Under control
//! on the live video it says that somebody is there only when the pointer moves while they are.

use raw_window_handle::HasWindowHandle;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetCursorPos, GetForegroundWindow, WindowFromPoint, GA_ROOT,
};

use super::hwnd;

/// Read now; none without a live handle, or where the system gives no pointer position.
pub fn attended(window: &impl HasWindowHandle) -> Option<bool> {
    at(window).map(|pointer| pointer.is_some())
}

/// Where the pointer is on the screen while a person is at `window`, read now: none while they are
/// not, without a live handle, or where the system gives no pointer position.
pub fn pointer_at(window: &impl HasWindowHandle) -> Option<(i32, i32)> {
    at(window).flatten()
}

/// The pointer's position while the window is in front with the pointer over it, none while it is
/// not; none at all where that cannot be read.
fn at(window: &impl HasWindowHandle) -> Option<Option<(i32, i32)>> {
    let own = hwnd::of_window(window).ok()?;
    // SAFETY: GetForegroundWindow takes nothing and answers a handle, null when none is in front.
    if unsafe { GetForegroundWindow() } != own {
        return Some(None);
    }
    let mut point = POINT::default();
    // SAFETY: `point` outlives the call, which writes that one POINT and keeps nothing.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    // SAFETY: WindowFromPoint takes the point by value and answers a handle, null over no window.
    let under = unsafe { WindowFromPoint(point) };
    if under.is_invalid() {
        return Some(None);
    }
    // SAFETY: GetAncestor takes a handle and a flag by value and answers a handle, null for none.
    let over = unsafe { GetAncestor(under, GA_ROOT) } == own;
    Some(over.then_some((point.x, point.y)))
}
