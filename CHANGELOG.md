# Changelog

## [1.8.0] - 2026-12-28

> 102 unit tests. Manual desktop checks are in §16 of
> [`docs/TESTING.md`](./docs/TESTING.md).

### Added

- Password-protected backup (`.zcbackup`, Argon2id + AES-256-GCM): export all or pinned
  items, import merges without overwriting. One-time codes are never exported.
- Edit a text before pasting (`Ctrl+E`, right-click, Quick Actions). The original stays.
- Quick Actions: number to Persian words, text cleanup.
- Undo delete for 30 seconds (`Ctrl+Z`). Deleted items wait in memory only, so quitting
  removes them for good. Clear History and Panic Wipe cannot be undone.
- Dangerous-command badge and a confirmation before pasting such a text.
- Screen-share mode: blurs card numbers, one-time codes, JSON/JWT items and images.
- Open-link button (http/https only), Colors and JSON/JWT filters.
- Source code and creator links under About.

## [1.7.0] - 2026-12-24

> 54 unit tests. Desktop behaviour is covered by §15 of
> [`docs/TESTING.md`](./docs/TESTING.md).

### Data safety

- **Panic Wipe (🔥) keeps pinned items.** It removes every unpinned item, the system
  clipboard, the Windows clipboard history (`Win+V`) and any history backup.
- Deleting a pinned item (`Delete`, trash icon, context menu) now asks first.
- A one-time code that was pinned and then unpinned burns again.
- Unpinning an old item no longer lets the history limit or auto-delete remove it at once.
- If the history cannot be decrypted with the current key, a banner says so and a copy
  of the database is kept as `zeroclip.db.unreadable.bak`.

### Fixed

- The same text copied first as a file list and later as text was still pasted as files.
- The Quick Actions menu could switch to another item while open.
- The Quick Actions menu works with the keyboard (`↑` `↓` `Tab` `Enter` `Esc`).
- Search, image saving, text actions and pasting no longer do their work on the UI thread.
- The tray menu follows the language setting without a restart.
- Copying an item again within the same second moves it to the top.
- The database file shrinks after clearing the history.
- The burn countdown never starts from a stale time.
- The list scrolls to the selected item after pin / unpin.
- The shortcut box no longer traps `Tab` and `Esc`.
- A failed history load shows the error and a retry button instead of an empty window.
- Year-like one-time codes (1900–2100) are detected when the wording names them directly.
- Base64 decode accepts line-wrapped, URL-safe and unpadded input.
- "Fix Persian" joins `می` only when the next word ends like a verb (a heuristic).
- "Fix keyboard layout" handles Caps Lock.
- English shows "1 file", not "1 files".
- A release is published as a pre-release and promoted only after both x64 and x86 are
  verified, so users never get a half-published update.

## [1.6.0] - 2026-12-23

> 47 unit tests. Anything that needs a real desktop (tray, focus, pasting, Windows
> clipboard history) is covered by §14 of [`docs/TESTING.md`](./docs/TESTING.md).
>
> Re-published on 2026-12-23 after the first publish: its `latest.json` download
> URLs pointed at `api.github.com` asset endpoints (a `tauri-action` v1 change)
> instead of the public download URLs. The release workflow now pins
> `tauri-action` v0.6.2 and verifies the feed URLs and signature key ids; there
> are no app-code changes between the two publishes.

### Fixed
- Text containing 16 digits that pass Luhn was stored as a bank card and pasting it
  dropped everything but the digits. Only a bare card / Sheba number counts now;
  database schema 3 re-classifies the affected items.
- OTP detection matched `pin` in `shopping` and `کد` in `کدام`, deleting ordinary text.
  Wording must be a whole word within 40 characters of the number, in a text of at
  most 300 characters that is not code.
- Opening from the tray reused a stale paste target. The monitor now tracks the last
  application window; `Ctrl+V` is only sent after that window has the focus.
- Tray "Clear history" deleted everything, pinned items included, without asking.
- `Enter` in the panic-wipe dialog pasted the selected item; `Esc` hid the window and
  left the dialog open.
- Text actions overwrote the original item. They now add a new one (a burn timer is
  inherited).
- JSON prettify / minify rounded large numbers and sorted keys.
- "Fix Persian" joined words across line breaks.
- Search did not match Arabic vs Persian letters or digits.
- The list was capped at 1000 items although `max_history` allows more.
- `Ctrl+V`, `Shift+V` and similar could be registered as the global shortcut.
- The Persian comma did not separate excluded apps.
- Double-clicking a card button also pasted.
- Using an item did not refresh its age, so it could be pruned.
- Two image saves within one second overwrote each other.
- Clicking the tray icon could not close the window (focus was lost before the click,
  and left click also opened the menu).

### Changed
- Text larger than 2 MB is not recorded.
- OTP / card values written by ZeroClip are excluded from Windows clipboard history
  and cloud sync.

## [1.5.0] - 2026-12-06

> CI builds the app on Windows and runs the 34 unit tests. Anything that needs a real
> desktop - the tray, the installer pages, pasting into other apps - is covered by the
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

- **Uninstaller no longer asks twice and can no longer hang.** The Tauri template
  already draws a `Delete app data` checkbox on the uninstall confirmation page and
  removes `%APPDATA%\<id>` and `%LOCALAPPDATA%\<id>` when it is ticked. The extra
  `MessageBox` it drew had no `/SD` and no silent-mode check, so a silent or passive
  uninstall could block forever; it also appeared during a *manual* upgrade,
  because the reinstall page runs `uninstall.exe` without `/UPDATE` (reinstall.nsh
  appends it only when `$UpdateMode = 1`). The hook now does nothing.
- **The "delete the master key" line could never work.** `keyring` stores a **generic
  Credential Manager entry**, not a registry value; for
  `Entry::new("com.kourosh242.zeroclip", "master_key")` the target name is
  `master_key.com.kourosh242.zeroclip` (keyring-rs `src/windows.rs`). The
  `DeleteRegValue …\Credentials\…` line removed nothing. It is gone, and the comment
  now explains where the entry really lives. (A stale key is harmless: the database it
  protected is gone.)
- **Settings could reset themselves.** `AppSettings` is read with
  `from_str(..).unwrap_or_default()`, so a single missing field reset *every* setting
  (language, shortcut, excluded apps). It now has `#[serde(default)]`, so fields fall
  back one by one.
- **Years and amounts were burned as OTPs.** Any 4–8 digit text became `sensitive_otp`
  and was deleted after 60 s: `2026`, `1404`, `125000`. Now a bare 6–8 digit number (not
  a 1900–2100 year, not a rounded amount) is still an OTP; 4–5 digit numbers only count
  next to OTP wording, and numbers inside prose are never burned.
- **Panic wipe reported success on failure.** `panicWipe` swallowed the error with
  `catch {}` and the UI always showed "all history wiped". The error is now shown and
  the success toast only appears after the backend confirmed the wipe.
- **Excluded apps were silently ignored for elevated processes.** The owner name was read
  with `OpenProcess(PROCESS_VM_READ)`, which is refused for elevated/protected processes
  (e.g. a password manager started as Administrator), so the app disappeared from the
  exclusion match. It now uses `PROCESS_QUERY_LIMITED_INFORMATION` +
  `QueryFullProcessImageNameW`.
- **A crash during the v1.3 migration could lose data.** `user_version` was written
  *after* `COMMIT` and neither result was checked; quitting in between deleted image
  rows and double-encrypted metadata on the next start. The marker is now written
  inside the same transaction and a failure rolls back.
- **A failed download left the update button permanently broken.** The pending update
  was consumed by the failed attempt; the dialog now re-checks the feed right after a
  failure so the next click works.
- **Persian ↔ English layout fix corrupted ASCII punctuation.** `[` was rewritten to `P`
  and `]` to `O`, so `سلام [۱] دنیا` became `sghl P۱O nkdh`. Punctuation that exists on
  both layouts is now passed through untouched.
- **Prose was classified as code.** A single substring hit (`let `, `class `, `return `)
  was enough, so "wallet", "classic" and ordinary e-mails became `code`. Markers must now
  sit on a token boundary and at least two distinct markers must be present.
- **The tray menu stayed English on a Persian install.** It now follows
  `settings.language`.
- **Update URLs were compared case-sensitively.** A `Kourosh242` vs `kourosh242`
  difference would reject every genuine update. The owner and repository are compared
  case-insensitively (the host and path are still exact).
- **Items past the 200th were unreachable.** The list had a hard `limit: 200` while
  `max_history` allows 5000; the page size now follows `max_history`.
- **Transparent images showed as black squares in the list.** The JPEG thumbnail dropped
  the alpha channel with `to_rgb8()`; the thumbnail is now composited onto white first.
- **The search held the SQLite lock while decrypting the whole history.** Rows are read
  in one short pass and decrypted without the lock, and image rows are skipped before
  decryption when a text query is present.
- **Large clipboard images were copied up to four times.** An oversized image now stops
  the retry loop instead of being re-read; normal retries are down from 3 to 1.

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
