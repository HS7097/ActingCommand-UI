// SPDX-License-Identifier: GPL-3.0-only
//! The person's light or dark choice for apps, as Windows keeps it for them
//! (`AppsUseLightTheme` under their own Personalize key): 0 is dark, 1 light. #524 509l: what
//! the console's "as the system has it" shows, where the std widgets can no longer say it.

use windows::core::w;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

/// Dark or not, read now; none when Windows keeps no such value or it does not read.
pub fn system_dark() -> Option<bool> {
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `value` and `size` outlive the call, and `size` gives `value`'s bytes, which a
    // REG_DWORD fills; the key and the value's names are constant wide strings.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(value == 0)
}
