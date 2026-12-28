//! Small, platform-independent decisions, kept apart from the Win32 code so they
//! can be unit-tested anywhere.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Text larger than this is not recorded: every list refresh and search decrypts it.
pub const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
/// Upper bound of one list response (the largest allowed `max_history`).
pub const MAX_LIST_ITEMS: usize = 20_000;

/// `KeePass`, `keepass.exe` and `KeePass.EXE` all name the same program.
pub fn is_excluded_app(process: &str, excluded: &[String]) -> bool {
    fn stem(name: &str) -> String {
        let lower = name.trim().to_lowercase();
        lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
    }
    let process = stem(process);
    !process.is_empty() && excluded.iter().any(|entry| stem(entry) == process)
}

/// True when a NUL-terminated UTF-16 text surely exceeds `max_utf8` bytes of
/// UTF-8 (which never needs fewer bytes than UTF-16 needs units).
pub fn utf16_exceeds(bytes: &[u8], max_utf8: usize) -> bool {
    bytes
        .chunks_exact(2)
        .take(max_utf8.saturating_add(1))
        .take_while(|unit| unit != &[0u8, 0])
        .count()
        > max_utf8
}

/// RGBA size of a clipboard bitmap, read from its BITMAPINFOHEADER (or later).
pub fn dib_rgba_bytes(header: &[u8]) -> Option<u64> {
    let size = u32::from_le_bytes(header.get(0..4)?.try_into().ok()?);
    if size < 40 {
        return None;
    }
    let width = i32::from_le_bytes(header.get(4..8)?.try_into().ok()?);
    let height = i32::from_le_bytes(header.get(8..12)?.try_into().ok()?);
    Some(
        u64::from(width.unsigned_abs())
            .saturating_mul(u64::from(height.unsigned_abs()))
            .saturating_mul(4),
    )
}

/// RGBA size of a PNG, read from its IHDR chunk.
pub fn png_rgba_bytes(data: &[u8]) -> Option<u64> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") || data.get(12..16)? != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(data.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(data.get(20..24)?.try_into().ok()?);
    Some(
        u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4),
    )
}

/// A global hotkey must not take over ordinary typing or editing shortcuts.
///
/// Accepted: anything with Alt or Win, Ctrl+Shift+key, and Ctrl+F-key / Ctrl+Space.
/// Rejected: a bare key, Shift+key, Ctrl+letter/digit (Ctrl+C, Ctrl+V, ...), Alt+F4.
pub fn is_safe_shortcut(shortcut: &str) -> bool {
    let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
    let mut key: Option<String> = None;
    for part in shortcut.split('+').map(|p| p.trim().to_ascii_lowercase()) {
        match part.as_str() {
            "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "super" | "meta" | "cmd" | "command" => win = true,
            "" => return false,
            _ if key.is_none() => key = Some(part),
            _ => return false,
        }
    }
    let Some(key) = key else { return false };
    if alt && !ctrl && !shift && !win && key == "f4" {
        return false;
    }
    if alt || win {
        return true;
    }
    if !ctrl {
        return false;
    }
    let is_function_key = key.len() > 1 && key.starts_with('f');
    shift || is_function_key || key == "space"
}

/// What the current foreground window means for "where should Ctrl+V go".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreground {
    /// A real application window: remember it.
    App,
    /// The desktop: there is nothing to paste into, forget the old target.
    Desktop,
    /// Taskbar, tray, ZeroClip itself, hidden windows: keep what we had.
    Ignore,
}

pub fn classify_foreground(class: &str, is_own: bool, visible: bool) -> Foreground {
    const DESKTOP: [&str; 2] = ["Progman", "WorkerW"];
    const SHELL: [&str; 5] = [
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "NotifyIconOverflowWindow",
        "TopLevelWindowForOverflowXamlIsland",
        "XamlExplorerHostIslandWindow",
    ];
    if is_own || !visible || class.is_empty() {
        return Foreground::Ignore;
    }
    if DESKTOP.iter().any(|c| class.eq_ignore_ascii_case(c)) {
        return Foreground::Desktop;
    }
    if SHELL.iter().any(|c| class.eq_ignore_ascii_case(c)) {
        return Foreground::Ignore;
    }
    Foreground::App
}

/// Clicking the tray icon takes focus away from the window *before* the click
/// is reported, so "was focused a moment ago" counts as focused.
pub fn should_hide_on_tray_click(
    visible: bool,
    minimized: bool,
    focused: bool,
    ms_since_blur: u64,
) -> bool {
    visible && !minimized && (focused || ms_since_blur < 500)
}

/// `C:\...` only: no UNC share, device path or relative path.
pub fn is_local_drive_path(path: &str) -> bool {
    matches!(
        path.as_bytes(),
        [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic()
    )
}

/// Writes `data` to `dir/stem.ext`, or `stem_2.ext`, ... without ever overwriting.
pub fn write_unique(dir: &Path, stem: &str, ext: &str, data: &[u8]) -> std::io::Result<PathBuf> {
    for n in 1..1000u32 {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}_{n}.{ext}")
        };
        let path = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(data)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_shortcuts_are_refused() {
        for s in ["V", "Shift+V", "Ctrl+V", "Ctrl+C", "Ctrl+1", "Alt+F4", "Alt", "", "Ctrl+"] {
            assert!(!is_safe_shortcut(s), "{s}");
        }
        for s in ["Alt+V", "Ctrl+Shift+V", "Super+V", "Ctrl+Alt+H", "Ctrl+F9", "Ctrl+Space"] {
            assert!(is_safe_shortcut(s), "{s}");
        }
    }

    #[test]
    fn desktop_forgets_the_target_but_the_taskbar_keeps_it() {
        assert_eq!(classify_foreground("Notepad", false, true), Foreground::App);
        assert_eq!(classify_foreground("WorkerW", false, true), Foreground::Desktop);
        assert_eq!(classify_foreground("Shell_TrayWnd", false, true), Foreground::Ignore);
        assert_eq!(classify_foreground("Notepad", true, true), Foreground::Ignore);
    }

    #[test]
    fn tray_click_closes_a_window_that_just_lost_focus() {
        assert!(should_hide_on_tray_click(true, false, false, 120));
        assert!(!should_hide_on_tray_click(true, false, false, 5_000));
        assert!(!should_hide_on_tray_click(false, false, false, 120));
    }

    #[test]
    fn saving_twice_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("zeroclip-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = write_unique(&dir, "img", "png", b"one").unwrap();
        let b = write_unique(&dir, "img", "png", b"two").unwrap();
        assert_ne!(a, b);
        assert_eq!(std::fs::read(a).unwrap(), b"one");
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(test)]
mod audit_tests {
    use super::*;

    #[test]
    fn excluded_apps_match_with_or_without_the_extension() {
        let list = vec!["keepass".to_string(), "Bitwarden.exe".to_string()];
        assert!(is_excluded_app("KeePass.exe", &list));
        assert!(is_excluded_app("bitwarden.EXE", &list));
        assert!(!is_excluded_app("KeePassXC.exe", &list));
        assert!(!is_excluded_app("", &[String::new()]));
    }

    #[test]
    fn oversized_clipboard_data_is_seen_from_its_header() {
        let text: Vec<u8> = "abcd\0zz".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(utf16_exceeds(&text, 3));
        assert!(!utf16_exceeds(&text, 4));
        let mut dib = [0u8; 12];
        dib[0] = 40;
        dib[4..8].copy_from_slice(&8000i32.to_le_bytes());
        dib[8..12].copy_from_slice(&(-6000i32).to_le_bytes());
        assert_eq!(dib_rgba_bytes(&dib), Some(192_000_000));
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(100u32.to_be_bytes());
        png.extend(50u32.to_be_bytes());
        assert_eq!(png_rgba_bytes(&png), Some(20_000));
    }
}
