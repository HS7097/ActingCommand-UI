// SPDX-License-Identifier: GPL-3.0-only
//! #524 509s: the system's dialog that opens a picture file, owned by a window, for the Modern
//! Flat look's background in light and dark. It only names a file: nothing is read here.

use std::ffi::c_void;
use std::path::PathBuf;

use raw_window_handle::HasWindowHandle;
use windows::core::{HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_CANCELLED;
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

pub fn pick_picture(
    window: &impl HasWindowHandle,
    title: &str,
    kinds: &str,
) -> Result<Option<PathBuf>, String> {
    let owner = hwnd::of_window(window).map_err(|error| error.to_string())?;
    // SAFETY: COM on the window's own thread, which winit made a single-threaded apartment for
    // drag and drop already: this only counts one more use of it, balanced below.
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let picked = ask(owner, title, kinds);
    if initialized {
        // SAFETY: balances the CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
    picked
}

fn ask(
    owner: windows::Win32::Foundation::HWND,
    title: &str,
    kinds: &str,
) -> Result<Option<PathBuf>, String> {
    let failed = |what: &str, error: windows::core::Error| {
        format!("{what}: HRESULT {:#010x} {}", error.code().0 as u32, error.message())
    };
    // SAFETY: a COM object made and used on this thread; every pointer handed to it outlives the
    // call that takes it.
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
