# Changelog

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
