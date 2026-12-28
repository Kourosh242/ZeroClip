//! The two shell calls of 1.8.0: open a link in the default browser, and the
//! classic Windows Save / Open dialogs for backup files.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `url` must already be validated: ShellExecute runs whatever it is given.
pub fn open_url(url: &str) -> Result<(), String> {
    let verb = wide("open");
    let target = wide(url);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Values of 32 and below are error codes.
    if result as usize > 32 {
        Ok(())
    } else {
        Err("Windows could not open the link".to_string())
    }
}

/// Shows the dialog and returns the chosen path, or None when it was cancelled.
/// Call on the UI thread; `owner` is the main window handle (or 0).
pub fn backup_file_dialog(owner: isize, save: bool) -> Result<Option<PathBuf>, String> {
    let filter: Vec<u16> = "ZeroClip backup (*.zcbackup)\0*.zcbackup\0\0"
        .encode_utf16()
        .collect();
    let extension = wide("zcbackup");
    let mut buffer = vec![0u16; 32_768];
    if save {
        let name = format!(
            "ZeroClip_{}.zcbackup",
            chrono::Local::now().format("%Y%m%d_%H%M")
        );
        for (slot, unit) in buffer.iter_mut().zip(name.encode_utf16()) {
            *slot = unit;
        }
    }

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner as _;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buffer.as_mut_ptr();
    ofn.nMaxFile = buffer.len() as u32;
    ofn.lpstrDefExt = extension.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    ofn.Flags |= if save {
        OFN_OVERWRITEPROMPT
    } else {
        OFN_FILEMUSTEXIST
    };

    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    if ok == 0 {
        // Zero means the user cancelled; anything else is a real failure.
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            code => Err(format!("The file dialog failed (code {code})")),
        };
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&buffer[..len]))))
}
