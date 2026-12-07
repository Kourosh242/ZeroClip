# Changelog

## [1.5.0] - 2026-12-06

> **Verification status.** The frontend was type-checked and built (`tsc --noEmit`,
> `vite build`). The Rust and NSIS changes in this release were **not** compiled in
> the author's sandbox (no Rust/NSIS toolchain available); they are validated by the
> CI bundle job on the pull request. Runtime behaviour is covered by the manual
> checklist in [`docs/TESTING.md`](./docs/TESTING.md).

### Fixed
- **Clipboard hint no longer lies about the hotkey:** the history search box said
  `جستجو... (Alt+V)` / `Search... (Alt+V)`. The shortcut is configurable, so the
  hint was wrong for anyone who changed it. The hotkey text was removed from both
  placeholders (Persian and English).
- **Installer: choosing a folder is now explained and safe.** Setup uses NSIS's own
  directory page; its Browse dialog is the legacy `SHBrowseForFolder` tree (no
  address bar, no drive list), which on Windows 11 looks broken. The page now says
  that a path can be typed directly, including another drive, and that a per-user
  install cannot write to `C:\Program Files`. Paths that setup cannot write are
  rejected by NSIS before the install starts instead of being silently ignored.
- **Quick Actions could show stale text after copying.** When the transformed text
  already existed in the history, the row was correctly left alone, but the UI kept
  the *old* card content next to a "copied" toast. The command now reports whether
  the text was a duplicate, the store refreshes the list after the transform (the
  category can change, e.g. a bank card becomes plain text), and the specific
  "an identical item already exists" toast is shown.
- **Paste could land in the wrong window (or nowhere).** `paste_item_by_id` hid the
  window and sent `Ctrl+V` after a fixed 80 ms delay, without checking where focus
  went. The window that was in front when ZeroClip was opened is now remembered, and
  focus is handed back to it *before* ZeroClip hides (the only order Windows allows
  `SetForegroundWindow` from the active app), then `Ctrl+V` is sent once that window
  really owns the foreground (bounded 300 ms wait, off the UI thread).
- **The database file grew and never shrank.** SQLite does not return pages freed by
  `DELETE` to the filesystem; measured on a WAL database, deleting the only row took
  the file from `218368` to `424368` bytes. `delete_item` now runs `VACUUM` only when
  free pages dominate the file (>256 free pages and >25% of all pages), so routine
  single deletions stay cheap while a churning history no longer leaks disk space.
  `clear_all` already vacuumed.
- **Updater: "Download and install" failed after a restart or a WebView reload.**
  The pending update was held in memory only, so the command returned
  *"No update has been checked yet"*. It now re-checks the feed (with the same
  strictly-newer and official-URL validation) when no pending update is in memory.

### Changed
- **Dead autostart argument removed:** the app was registered at login with
  `--minimized`, but nothing ever read that flag (the main window is created with
  `visible: false`, so starting with Windows already means "stay in the tray").

## [1.4.0] - 2026-12-06

> **Verification status.** Everything below was written before the code was ever
> compiled. It has now been through CI (`cargo check`/`clippy`/`test`, a full
> `tauri build`) on `windows-latest` — see the security review section for what
> changed. **Runtime behaviour (UI, clipboard, hotkey, installer, updater, RAM)
> is NOT verified by CI** and is covered by the manual checklist in
> [`docs/TESTING.md`](./docs/TESTING.md).

### Added
- **Native paste of images and files:** images are decoded in Rust and written with `set_image` (a real bitmap), files as `CF_HDROP`. Pasting works by item id, so full-size data never goes through the WebView.
- **Copied files (`CF_HDROP`)** are captured and restored; new "Files" category. A clipboard that contains **both** a bitmap and a file list (e.g. an image file copied in Explorer) is stored as the **image** — the file list is only used when no bitmap is readable.
- **Save Image** button on image cards and in the context menu (PNG in `Pictures\ZeroClip`, toast with the path).
- ZeroClip's own right-click menu (Paste, Pin, Save Image, More actions, Delete).
- Shortcut field in Settings (key capture), editable excluded apps, `auto_delete_days`; a visible warning when the global shortcut is taken by another app.
- Unit tests: 29 tests (28 run by CI; one manual test is `#[ignore]`d) covering crypto (HMAC RFC 4231 vector, nonce uniqueness, tamper), password-manager format decision, DROPFILES parsing, DB behaviour (encryption of metadata, pinning vs. expiry/pruning, preview truncation, duplicate transform), image pipeline, classifier, keyboard fix, version comparison and update-URL validation.

### Changed
- **Updater:** migrated to `tauri-plugin-updater` — the minisign signature is verified before the installer runs; official-release HTTPS URL only; never installs a non-newer version. The release workflow publishes signed `x64` + `x86` artifacts and `latest.json` and verifies the feed. The custom downloader (`cmd /C start`) was removed.
- **Hotkey:** removed `GetAsyncKeyState` polling; only the OS hotkey (`RegisterHotKey` via the plugin). 300 ms debounce and focus logic unchanged. A failed registration is reported and never silently replaces the old shortcut.
- **Clipboard monitor:** change detection by `GetClipboardSequenceNumber`; password-manager formats (`ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore`, `CanIncludeInClipboardHistory = 0`) are checked before any read; the exclusion list is matched against the clipboard **owner** instead of the foreground window.
- **Memory:** image thumbnails (≤320 px JPEG) for the UI + encrypted PNG blob table; the monitor no longer re-encodes the clipboard every 250 ms; the list is paged (50 cards), searched/filtered in Rust, and dropped from the WebView while hidden; WebView2 is marked invisible and set to the LOW memory target level while hidden; the working sets of ZeroClip and its `msedgewebview2.exe` children are trimmed; low-memory Chromium flags.
- WebView2 lock-down: context menu, status bar, zoom, browser accelerator keys and devtools (release) disabled; drag & drop navigation blocked; `Ctrl+P/S/U/F/G/R`, `F3/F5/F7/F12` are handled by physical key (`e.code`) so they behave identically on a Persian layout.
- Strict CSP; unused plugins and permissions (`shell`, `notification`, `process`, JS updater/global-shortcut permissions) removed, together with the unused npm packages (`framer-motion`, `clsx`, `tailwind-merge`, and the JS bindings of process/shell/notification/updater/global-shortcut).
- `Cargo.lock` is committed, and `webview2-com` / `windows` are pinned to the exact versions `tauri`/`wry` resolve (single version in the graph).
- Close (`✕`), Alt+F4 and the taskbar close now hide to the tray instead of quitting.
- Settings are cached in memory (no SQLite read every 250 ms).

### Fixed
- Pasting an image/screenshot pasted base64 *text* (`set_text`) instead of an image.
- `Ctrl+P` opened the browser print dialog (Persian layout, open dialogs, empty list).
- **Data loss:** any keyring error used to generate and store a NEW master key, making the whole history unreadable. Only a missing credential creates a key now; other errors abort start-up with a message.
- `keyring` was built without a credential-store feature (`windows-native`).
- Bank-card number / IBAN metadata was stored unencrypted; it is encrypted now. Content hashes are HMAC-SHA256 (keyed) instead of plain SHA-256 (brute-forceable for OTP/PIN).
- Ghost Mode: content copied while Ghost was on was recorded when Ghost was turned off.
- OTP auto-burn only ran when the list was fetched; a background timer now enforces it, and pinned items are never burned (pinning clears the timer).
- Deleted data lingered in free pages: `secure_delete`, WAL checkpoint and `VACUUM` on wipe; legacy plaintext metadata is purged on migration.
- `Delete` pressed inside the search box deleted the selected item.
- Saving Settings silently disabled "launch at startup" (the checkbox now shows the real state and only changes when edited).
- Selection moved to another item after pin/delete/new copy; keyboard navigation now scrolls the selected card into view.
- Search matched image data; search is now text-only and covers the whole history, not just the newest 200 items.
- Quick Actions: no longer offered for images/files, update category/metadata after a transform, no native `alert()`, duplicate result handled.
- Double-click and `Enter` pasted different values for bank cards.
- Color detection treated sentences starting with `rgb(...)`/`hsl(...)` as colors; the keyboard fix corrupted digits/punctuation-only text.
- Update UI showed "update available" with no button when the installer was not uploaded yet.
- Version strings are no longer hard-coded in the UI (`getVersion()` from the app).
- Start-up failures now show a message box instead of exiting silently.
- **Was it compiled?** Before this release the code had never been built. The first CI run failed; fixed in this release: `SetProcessWorkingSetSize` import (windows-sys 0.59 path), the `webview2-com` version pin (two incompatible COM versions), the missing `Cargo.lock` (it was hidden by `*.db` in `.gitignore`), and pruning of image blobs for deleted/pinned items.
- **Installer:** the uninstaller no longer asks "delete your history?" during an in-app update (`/UPDATE`), and on a real uninstall it also removes the Credential Manager entry for the master key (best effort, see `src-tauri/windows/hooks.nsh`).

### Upgrade notes
- On first start the database is migrated (v2): rows that cannot be decrypted with the current key are removed (they were unrecoverable), old base64 images are converted to thumbnail + blob.
- `auto_delete_days` was never enforced before; it is reset to `0` (off) on upgrade so old history is not deleted unexpectedly.
- Content already on the clipboard when ZeroClip starts is not recorded.
- Upgrading from 1.3.0 or older goes through the old (unsigned) updater one last time; from 1.4.0 on every update is signature-verified. The signing key was rotated in this release; that breaks nobody because 1.3.0 did not verify signatures.
- Maintainers: set `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets (see README > Updates). They are required for both `tauri build` runs that produce updater artifacts.

## [1.3.0] - 2026-12-04
### Fixed
- **Global Shortcut (`Alt+V`):** Added dual-layer hotkey (Tauri plugin + Win32 `GetAsyncKeyState` fallback with 300ms debounce) and smart visibility/focus check with foreground pulse.
- **Always-on-Top:** Set `alwaysOnTop: false` and `skipTaskbar: false` in `tauri.conf.json` so ZeroClip behaves like a standard Windows app.
- **Updater Engine v2:** Added `/tags` fallback, 2-part SemVer parsing, `asset_ready` flag, and comprehensive unit tests.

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
