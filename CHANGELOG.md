# Changelog

## [1.2.0] - 2026-12-04
### Added
- Strict SemVer comparison (`remote > current`) across all GitHub releases with unit tests (`cargo test`).
- In-app React confirmation modal for Panic Wipe (`🔥`), replacing native `window.confirm()`.
- Windows PE magic-byte (`MZ`) & size (`> 500 KB`) validation + UAC-safe `cmd.exe /C start` installer launch.

### Fixed
- **Updater:** Fixed bug where older releases (`1.0.0`) were offered as updates.
- **Window Stability:** Removed `WindowEvent::Focused(false)` auto-hide so Magic Wand (`Tab`), keyboard typing, and Panic Wipe (`🔥`) never close the app.
- **Header:** Removed redundant Minimize (`─`) button, keeping Close (`✕`) to System Tray.
- **NSIS Installer:** Set `installMode: "currentUser"` so users can change the installation directory.

## [1.1.0] - 2026-12-04
### Added
- Close (`✕`) and Minimize (`─`) window control buttons in the frameless header.
- Smart GitHub Tag + Architecture-Aware Updater (`x64` vs `x86`) with live download progress bar and automatic installer launch.

### Fixed
- **Global Shortcut (`Alt+V`):** Filtered `ShortcutState::Pressed` and added focus transition grace period.
- **System Tray:** Filtered `MouseButtonState::Up` + 600ms focus grace period so clicking the tray icon never immediately hides the window.
- **Magic Wand (`Tab`):** Added `e.stopPropagation()`, in-place SQLite update with fresh AES-256-GCM nonce, and `last_internal_hash` guard to prevent duplicate items.
- **Light Theme:** Full dual-theme support (`bg-white dark:bg-[#09090B]`) across Settings, QuickActionsMenu, and all components.

## [1.0.0] - 2026-12-04
- Initial production release of ZeroClip for Windows 10/11 (`x64` & `x86`).
