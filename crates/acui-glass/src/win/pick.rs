// SPDX-License-Identifier: GPL-3.0-only
//! #524 509s: the system's dialog that opens a picture file, owned by a window, for the Modern
//! Flat look's background in light and dark. It only names a file: nothing is read here.
//!
//! #524 509w: the dialog runs on a thread of its own, as the setup wizard's folder picker does,
//! never inside the window's event handling. Its modal loop run from inside winit's handling of
//! the click kept winit buffering: a repaint the window was asked for meanwhile (a reading landing)
//! made winit's WM_PAINT ask itself for another, again and again until the dialog closed (winit
//! 0.30.13 `platform_impl/windows/event_loop.rs` 1276-1297), so the window's thread spun and the
//! dialog barely drew.

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use raw_window_handle::HasWindowHandle;
use windows::core::{HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
};

use super::hwnd;

/// The file kinds the dialog offers: those the console decodes.
const PATTERNS: &str = "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif";

/// The thread the dialog runs on, by name in a crash report.
const THREAD: &str = "acui-picture-picker";

pub fn pick_picture(
    window: &impl HasWindowHandle,
    title: &str,
    kinds: &str,
    done: impl FnOnce(Result<Option<PathBuf>, String>) + Send + 'static,
) -> Result<(), String> {
    // The handle crosses to the dialog's thread as a number: the window stays the owner, so the
    // dialog stays above it and the window takes no input until it closes.
    let owner = hwnd::of_window(window).map_err(|error| error.to_string())?.0 as isize;
    let (title, kinds) = (title.to_owned(), kinds.to_owned());
    std::thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn(move || {
            let picked = catch_unwind(AssertUnwindSafe(|| on_this_thread(owner, &title, &kinds)))
                .unwrap_or_else(|_| Err(format!("the thread {THREAD} panicked")));
            done(picked);
        })
        .map(|_thread| ())
        .map_err(|error| format!("the thread {THREAD} could not start: {error}"))
}

/// The dialog in an apartment of this thread's own, set up and taken down around it.
fn on_this_thread(owner: isize, title: &str, kinds: &str) -> Result<Option<PathBuf>, String> {
    // SAFETY: plain COM initialisation of this thread, a new one that set up none before.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().map_err(|error| {
        format!("COM could not be set up: HRESULT {:#010x} {}", error.code().0 as u32, error.message())
    })?;
    let picked = ask(HWND(owner as *mut c_void), title, kinds);
    // SAFETY: balances the successful CoInitializeEx above, on the same thread, after every COM
    // object `ask` made is gone.
    unsafe { CoUninitialize() };
    picked
}

fn ask(owner: HWND, title: &str, kinds: &str) -> Result<Option<PathBuf>, String> {
    let failed = |what: &str, error: windows::core::Error| {
        format!("{what}: HRESULT {:#010x} {}", error.code().0 as u32, error.message())
    };
    // SAFETY: a COM object made and used on this thread, and released before `ask` returns; every
    // pointer handed to it outlives the call that takes it.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|error| failed("FileOpenDialog could not be made", error))?;
        let title = HSTRING::from(title);
        dialog.SetTitle(&title).map_err(|error| failed("SetTitle", error))?;
        let name = HSTRING::from(kinds);
        let spec = HSTRING::from(PATTERNS);
        let filters = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }];
        dialog.SetFileTypes(&filters).map_err(|error| failed("SetFileTypes", error))?;
        let options = dialog.GetOptions().map_err(|error| failed("GetOptions", error))?;
        dialog
            .SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)
            .map_err(|error| failed("SetOptions", error))?;
        match dialog.Show(Some(owner)) {
            Ok(()) => {}
            Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {
                return Ok(None);
            }
            Err(error) => return Err(failed("the dialog failed", error)),
        }
        let item = dialog.GetResult().map_err(|error| failed("GetResult", error))?;
        let path = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|error| failed("GetDisplayName", error))?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const c_void));
        let text = text.map_err(|error| format!("the file's path is not UTF-16: {error}"))?;
        Ok(Some(PathBuf::from(text)))
    }
}
