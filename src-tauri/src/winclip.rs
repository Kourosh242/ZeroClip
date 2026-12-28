//! Thin Win32 helpers for the clipboard (Windows only).
//!
//! * `GetClipboardSequenceNumber` based change detection (no content is read until the
//!   clipboard really changed).
//! * Password-manager opt-out formats are checked **before** any content is read.
//! * `CF_HDROP` (files copied in Explorer) capture / restore.
//! * Working-set trimming for this process and its `msedgewebview2.exe` children.

use crate::rules::{classify_foreground, Foreground};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, GlobalFree, HANDLE, HWND, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardOwner,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, QueryFullProcessImageNameW, SetProcessWorkingSetSize,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_QUERY_INFORMATION,
    PROCESS_SET_QUOTA,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    SetForegroundWindow,
};

const CF_HDROP: u32 = 15;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

// ---------------------------------------------------------------------------
// Password-manager / "do not record" formats
// ---------------------------------------------------------------------------

/// Pure decision logic (unit-tested): skip when a manager flagged the content.
pub fn should_skip(has_exclude_monitor: bool, has_viewer_ignore: bool, can_include_history: Option<u32>) -> bool {
    has_exclude_monitor || has_viewer_ignore || can_include_history == Some(0)
}

fn registered_formats() -> &'static [u32; 3] {
    static FORMATS: OnceLock<[u32; 3]> = OnceLock::new();
    FORMATS.get_or_init(|| unsafe {
        let reg = |name: &str| {
            let w = wide(name);
            RegisterClipboardFormatW(w.as_ptr())
        };
        [
            reg("ExcludeClipboardContentFromMonitorProcessing"),
            reg("Clipboard Viewer Ignore"),
            reg("CanIncludeInClipboardHistory"),
        ]
    })
}

fn open_clipboard_retry() -> bool {
    for _ in 0..8 {
        if unsafe { OpenClipboard(null_mut()) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// True when the current clipboard content must NOT be read or stored because the
/// source application asked not to be monitored (password managers, Windows
/// "clipboard history" opt-out). Only format *presence* / a DWORD is inspected;
/// no clipboard content is touched.
pub fn clipboard_excluded_by_format() -> bool {
    let f = registered_formats();
    unsafe {
        let has_exclude = f[0] != 0 && IsClipboardFormatAvailable(f[0]) != 0;
        let has_ignore = f[1] != 0 && IsClipboardFormatAvailable(f[1]) != 0;
        if has_exclude || has_ignore {
            return true;
        }
        if f[2] != 0 && IsClipboardFormatAvailable(f[2]) != 0 {
            // Present: value 0 means "do not include in history". If the value cannot
            // be read we fail closed (skip).
            if !open_clipboard_retry() {
                return true;
            }
            let mut value: Option<u32> = None;
            let h = GetClipboardData(f[2]);
            if !h.is_null() {
                let p = GlobalLock(h);
                if !p.is_null() {
                    if GlobalSize(h) >= 4 {
                        value = Some(std::ptr::read_unaligned(p as *const u32));
                    }
                    GlobalUnlock(h);
                }
            }
            CloseClipboard();
            return match value {
                Some(v) => should_skip(false, false, Some(v)),
                None => true,
            };
        }
    }
    false
}

/// Looks at one clipboard format where it is, without copying it.
fn peek_format<T>(format: u32, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
    if unsafe { IsClipboardFormatAvailable(format) } == 0 || !open_clipboard_retry() {
        return None;
    }
    let result = unsafe {
        let handle = GetClipboardData(format);
        if handle.is_null() {
            None
        } else {
            let data = GlobalLock(handle) as *const u8;
            if data.is_null() {
                None
            } else {
                let size = GlobalSize(handle);
                let out = read(std::slice::from_raw_parts(data, size));
                GlobalUnlock(handle);
                Some(out)
            }
        }
    };
    unsafe { CloseClipboard() };
    result
}

pub fn text_too_large(max_utf8: usize) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    peek_format(CF_UNICODETEXT, |b| crate::rules::utf16_exceeds(b, max_utf8)).unwrap_or(false)
}

/// Reads only the dimensions, before the bitmap is copied and decoded.
pub fn image_too_large(max_rgba: usize) -> bool {
    const CF_DIB: u32 = 8;
    const CF_DIBV5: u32 = 17;
    static PNG: OnceLock<u32> = OnceLock::new();
    let png = *PNG.get_or_init(|| unsafe { RegisterClipboardFormatW(wide("PNG").as_ptr()) });
    let bytes = peek_format(png, crate::rules::png_rgba_bytes)
        .or_else(|| peek_format(CF_DIBV5, crate::rules::dib_rgba_bytes))
        .or_else(|| peek_format(CF_DIB, crate::rules::dib_rgba_bytes))
        .flatten();
    bytes.is_some_and(|n| n > max_rgba as u64)
}

/// Empties the Windows clipboard history (`Win+V`). Items the user pinned there
/// are kept by Windows itself. Returns false when history is off or unavailable.
pub fn clear_history() -> bool {
    windows::ApplicationModel::DataTransfer::Clipboard::ClearHistory().unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Process names (clipboard owner = the app that actually copied)
// ---------------------------------------------------------------------------

unsafe fn process_name_of_window(hwnd: HWND) -> Option<String> {
    if hwnd.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 {
        return None;
    }
    // `PROCESS_VM_READ` (what `GetModuleBaseNameW` needs) is refused for elevated
    // and protected processes, so a password manager running as Administrator made
    // this return `None` and its name silently disappeared from matching against
    // the excluded-apps list. `PROCESS_QUERY_LIMITED_INFORMATION` works across
    // integrity levels (it is the documented flag for this job), and
    // `QueryFullProcessImageNameW` then gives the path, from which only the file
    // name is kept.
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        // Fall back once: some very old/odd processes only answer the wider query.
        let wide = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
        if wide.is_null() {
            return None;
        }
        let name = image_name_of(wide);
        CloseHandle(wide);
        return name;
    }
    let name = image_name_of(handle);
    CloseHandle(handle);
    name
}

/// File name (last path component) of the executable behind `handle`.
fn image_name_of(handle: HANDLE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len: u32 = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
    };
    if ok == 0 || len == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.rsplit(['\\', '/']).next().map(|s| s.to_string())
}

/// Executable name of the window that owns the clipboard (e.g. `KeePass.exe`).
pub fn clipboard_owner_process_name() -> Option<String> {
    unsafe { process_name_of_window(GetClipboardOwner()) }
}

// ---------------------------------------------------------------------------
// CF_HDROP (files copied in Explorer)
// ---------------------------------------------------------------------------

/// Parses a `DROPFILES` block into a list of paths.
pub fn parse_dropfiles(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() < 20 {
        return None;
    }
    let offset = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let is_wide = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) != 0;
    if offset > bytes.len() {
        return None;
    }
    let data = &bytes[offset..];
    let mut files = Vec::new();
    if is_wide {
        let units: Vec<u16> = data
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        for part in units.split(|&u| u == 0) {
            if part.is_empty() {
                break;
            }
            files.push(String::from_utf16_lossy(part));
        }
    } else {
        for part in data.split(|&b| b == 0) {
            if part.is_empty() {
                break;
            }
            files.push(String::from_utf8_lossy(part).into_owned());
        }
    }
    if files.is_empty() {
        None
    } else {
        Some(files)
    }
}

/// Builds a wide `DROPFILES` block for the given paths.
pub fn build_dropfiles(paths: &[String]) -> Vec<u8> {
    let mut buf = vec![0u8; 20];
    buf[0..4].copy_from_slice(&20u32.to_le_bytes());
    buf[16..20].copy_from_slice(&1u32.to_le_bytes());
    for p in paths {
        for u in p.encode_utf16() {
            buf.extend_from_slice(&u.to_le_bytes());
        }
        buf.extend_from_slice(&[0, 0]);
    }
    buf.extend_from_slice(&[0, 0]);
    buf
}

/// Reads the file list currently on the clipboard (`CF_HDROP`), if any.
pub fn read_file_list() -> Option<Vec<String>> {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 {
            return None;
        }
        if !open_clipboard_retry() {
            return None;
        }
        let mut out = None;
        let h = GetClipboardData(CF_HDROP);
        if !h.is_null() {
            let p = GlobalLock(h);
            if !p.is_null() {
                let size = GlobalSize(h);
                let bytes = std::slice::from_raw_parts(p as *const u8, size);
                out = parse_dropfiles(bytes);
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

/// Puts a file list on the clipboard as `CF_HDROP` (so Explorer / chat apps can paste files).
pub fn set_file_list(paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Err("No files to paste".to_string());
    }
    let data = build_dropfiles(paths);
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, data.len());
        if h.is_null() {
            return Err("GlobalAlloc failed".to_string());
        }
        let p = GlobalLock(h);
        if p.is_null() {
            GlobalFree(h);
            return Err("GlobalLock failed".to_string());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
        GlobalUnlock(h);

        if !open_clipboard_retry() {
            GlobalFree(h);
            return Err("Could not open the clipboard".to_string());
        }
        EmptyClipboard();
        // On success the system owns `h`; on failure it is still ours.
        let r = SetClipboardData(CF_HDROP, h);
        CloseClipboard();
        if r.is_null() {
            GlobalFree(h);
            return Err("SetClipboardData(CF_HDROP) failed".to_string());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Paste target (the window that had focus before ZeroClip was shown)
// ---------------------------------------------------------------------------

/// HWND of the foreground window, stored as `isize` (0 when there is none).
pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

/// Window class name, used to recognise the shell/taskbar.
fn window_class(hwnd: isize) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd as _, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

/// What `hwnd` means as a target for a synthetic Ctrl+V.
fn foreground_kind(hwnd: isize) -> Foreground {
    if hwnd == 0 || unsafe { IsWindow(hwnd as _) } == 0 {
        return Foreground::Ignore;
    }
    let visible = unsafe { IsWindowVisible(hwnd as _) } != 0;
    // Never target our own window (the WebView or our own dialogs).
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd as _, &mut pid) };
    let is_own = pid != 0 && pid == std::process::id();
    classify_foreground(&window_class(hwnd), is_own, visible)
}

/// Updates `slot` from the current foreground window (see [`Foreground`]).
pub fn track_paste_target(slot: &AtomicIsize) {
    let hwnd = foreground_window();
    match foreground_kind(hwnd) {
        Foreground::App => slot.store(hwnd, Ordering::Relaxed),
        Foreground::Desktop => slot.store(0, Ordering::Relaxed),
        Foreground::Ignore => {}
    }
}

/// Gives focus back to `hwnd`. Windows only allows `SetForegroundWindow` from the
/// process that owns the current foreground window (which ZeroClip is while it is
/// visible), so this normally succeeds right before we hide.
pub fn focus_window(hwnd: isize) -> bool {
    if hwnd == 0 || unsafe { IsWindow(hwnd as _) } == 0 {
        return false;
    }
    unsafe { SetForegroundWindow(hwnd as _) != 0 }
}

/// True while `hwnd` is the foreground window.
pub fn is_foreground(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { GetForegroundWindow() as isize } == hwnd
}

// ---------------------------------------------------------------------------
// Working-set trimming
// ---------------------------------------------------------------------------

/// Asks Windows to trim this process' working set (unused pages go to the standby list).
pub fn trim_working_set() {
    unsafe {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn exe_name(entry: &PROCESSENTRY32W) -> String {
    let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..end])
}

/// Trims this process and every descendant named `msedgewebview2.exe`.
pub fn trim_process_tree() {
    trim_working_set();
    let root = std::process::id();
    let mut all: Vec<(u32, u32, String)> = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                all.push((entry.th32ProcessID, entry.th32ParentProcessID, exe_name(&entry)));
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    let mut found: Vec<u32> = Vec::new();
    let mut frontier = vec![root];
    while let Some(parent) = frontier.pop() {
        for (pid, ppid, _) in &all {
            if *ppid == parent && *pid != root && !found.contains(pid) {
                found.push(*pid);
                frontier.push(*pid);
            }
        }
    }

    for pid in found {
        let is_webview = all
            .iter()
            .any(|(p, _, name)| *p == pid && name.eq_ignore_ascii_case("msedgewebview2.exe"));
        if !is_webview {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, 0, pid);
            if !h.is_null() {
                SetProcessWorkingSetSize(h, usize::MAX, usize::MAX);
                CloseHandle(h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_manager_flags_cause_skip() {
        assert!(should_skip(true, false, None));
        assert!(should_skip(false, true, None));
        assert!(should_skip(false, false, Some(0)));
        assert!(!should_skip(false, false, Some(1)));
        assert!(!should_skip(false, false, None));
    }

    #[test]
    fn dropfiles_roundtrip() {
        let files = vec!["C:\\Users\\a\\سلام.txt".to_string(), "D:\\x y\\b.png".to_string()];
        let block = build_dropfiles(&files);
        assert_eq!(parse_dropfiles(&block), Some(files));
    }

    #[test]
    fn dropfiles_rejects_garbage() {
        assert_eq!(parse_dropfiles(&[1, 2, 3]), None);
        let mut bad = vec![0u8; 20];
        bad[0..4].copy_from_slice(&9999u32.to_le_bytes());
        assert_eq!(parse_dropfiles(&bad), None);
    }

    /// Manual test (needs a real desktop session):
    /// `cargo test -- --ignored password_manager_format_blocks_capture`
    /// Puts the "Clipboard Viewer Ignore" format on the clipboard and expects the monitor to skip it.
    #[test]
    #[ignore]
    fn password_manager_format_blocks_capture() {
        unsafe {
            let w = wide("Clipboard Viewer Ignore");
            let fmt = RegisterClipboardFormatW(w.as_ptr());
            assert!(open_clipboard_retry());
            EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, 1);
            SetClipboardData(fmt, h);
            CloseClipboard();
        }
        assert!(clipboard_excluded_by_format());
    }
}
