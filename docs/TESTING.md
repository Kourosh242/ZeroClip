# ZeroClip v1.7.0 — Manual Windows test checklist

**Who this is for:** the maintainer, on a real Windows 10/11 machine.
**Why:** CI on GitHub only proves that the code *compiles*, that the unit tests pass and
that the app/installers build. Nothing below can be checked without a desktop session,
a real clipboard and real Telegram / Word / Explorer / password managers. Every item
is manual. Do not mark the release "tested" until you have walked through it.

Record the result of each item as `PASS` / `FAIL` / `N/A` and keep this file updated.

- Build under test: `ZeroClip_1.7.0_x64-setup.exe` (and `_x86` if you have a 32-bit VM).
- Suggested hardware: one normal machine **and**, if possible, a copy of the real
  1.5.0 profile (see §14.10) before installing 1.7.0 over it.

---

## 1. Start-up, key persistence, no blank window

| # | Steps | Expected |
| :-- | :-- | :-- |
| 1.1 | Install 1.7.0, start it, press `Alt+V`, copy something, close with `✕`. | Window shows, item appears. |
| 1.2 | Quit from the tray ("Quit ZeroClip"), start again, press `Alt+V`. | History is still there (same master key). |
| 1.3 | Repeat quit/start 5×. | Never a blank/white window. |
| 1.4 | Show → `Esc` → show → `Esc` … 20×. | Window renders every time; no webview "white flash" and no dead window. |
| 1.5 | Bring the window up, press `Alt+F4`. | Window hides to tray (app keeps running), clipboard capture still works while hidden. |
| 1.6 | Show, copy text in Notepad, `Alt+V`, `Enter`. | Text is pasted into Notepad. |
| 1.7 | After 1.4–1.6, quit + start. | Works: the webview was not left in the invisible/low-memory state. |

If Windows Credential Manager is locked or unavailable the app must show a **message
box** and exit **without touching the history** — it must never silently create a new key
(that would make the old history unreadable).

## 2. Keyboard / WebView2 lock-down (both layouts)

Run this section once with the **English** layout and once with the **Persian (FA)**
layout active in Windows.

| # | Steps | Expected |
| :-- | :-- | :-- |
| 2.1 | `Ctrl+P` with an item selected (Persian layout too). | Item is pinned/unpinned. **No** print dialog. |
| 2.2 | `Ctrl+S` | Nothing (no "save page" dialog). |
| 2.3 | `Ctrl+U`, `Ctrl+R`, `F5` | Nothing (no view-source / reload / blank page). |
| 2.4 | `F12`, `Ctrl+Shift+I` | Nothing in the release build (devtools disabled). |
| 2.5 | `Ctrl+F` | Focus moves to ZeroClip's own search box. |
| 2.6 | `Ctrl+P` inside Settings, inside Quick Actions, inside the panic-wipe dialog. | Pin toggles *or* does nothing, but never opens print, and the dialog stays open. |
| 2.7 | Right-click on a card and in the empty area. | **ZeroClip's own menu** (Paste/Pin/Save Image/More/Delete) on a card; nothing in the empty area. No browser menu, no "Save as", no "Inspect". |
| 2.8 | Drag a file from Explorer onto the window, and drop one. | Nothing happens: the window must not navigate to `file:///…`. |
| 2.9 | `Ctrl` + mouse wheel, `Ctrl` +/-, `Ctrl+0`. | Window zoom does not change. |
| 2.10 | `F3`, `F7`, `F11`, `Alt+←/→`, `Backspace` on an empty search. | Nothing that looks like browser navigation. |

## 3. Images

| # | Steps | Expected |
| :-- | :-- | :-- |
| 3.1 | `Win+Shift+S`, select an area, press `Alt+V`, `Enter`, paste into **Telegram**. | Image is sent as a picture (not a path/base64 text). |
| 3.2 | Same screenshot → paste into **Word**. | Picture appears. |
| 3.3 | Same screenshot → paste into **Paint**. | Paste succeeds (it may ask to enlarge the canvas). |
| 3.4 | Same screenshot → paste into a browser text box (e.g. WhatsApp Web). | Image attaches/preview appears. |
| 3.5 | Copy a PNG **with transparency** from a browser (right-click → Copy image), paste into Paint / an editor. | Transparency is preserved (not a black background). |
| 3.6 | Image card → **Save Image**. | PNG written to `%USERPROFILE%\Pictures\ZeroClip\ZeroClip_<date>.png`, toast shows the path, the file opens and looks correct. |
| 3.7 | Copy a link to an image file in Explorer (select the `.png` file, `Ctrl+C`). | Per v1.4.0 design **the image wins**: an image card appears (not a files card). |
| 3.8 | Copy a very large screenshot (multi-monitor, ~8K). | Either captured with a small thumbnail, or ignored — but never freezes or grows RAM by hundreds of MB. |

## 4. Files (Explorer)

| # | Steps | Expected |
| :-- | :-- | :-- |
| 4.1 | Select 2–3 **non-image** files in Explorer (`Ctrl+C`), `Alt+V`, `Enter`, paste into Explorer. | The same files are pasted. |
| 4.2 | Copy one PDF in Explorer, `Alt+V`, `Enter`, paste into an e-mail client. | The file is attached. |
| 4.3 | Copy a folder in Explorer. | Behaviour recorded here (folder copy is `CF_HDROP` too); paste should recreate the paste of the folder path — note whatever happens. |
| 4.4 | Files card in the UI. | Shows up to 3 names and `N files`; Enter pastes files, not the text of paths. |

## 5. Password managers and exclusions

| # | Steps | Expected |
| :-- | :-- | :-- |
| 5.1 | Copy a password in **KeePassXC**. | Nothing is added to ZeroClip. |
| 5.2 | Copy a password in **Bitwarden** (desktop app). | Nothing is added. |
| 5.3 | Copy from **1Password** (if installed). | Nothing is added. |
| 5.4 | Settings → Excluded apps: add `notepad.exe`; copy text from Notepad. | Nothing is added. Remove it again. |
| 5.5 | Check the DB directly (see §8 for a DB viewer): `zeroclip.db` must not contain the test password in plaintext. | Not found. |
| 5.6 | Ghost Mode ON: copy 3 things; Ghost OFF. | Nothing copied during Ghost is stored afterwards. |

## 6. Hotkey

| # | Steps | Expected |
| :-- | :-- | :-- |
| 6.1 | `Alt+V` | Window toggles; press twice quickly → no double toggle/ghost window. |
| 6.2 | Register `Alt+V` in another app first (or use a known-taken combo), start ZeroClip. | Banner "shortcut … is used by another app" appears; clicking it opens Settings. |
| 6.3 | Settings → Shortcut → press `Ctrl+Shift+V` → Save. | New combo opens the window; the old one no longer does; after restart the new combo is used. |
| 6.4 | Try to set a combo that is already taken. | Toast "cannot be registered"; the **old** shortcut keeps working. |

## 7. Search / selection / delete / tray

| # | Steps | Expected |
| :-- | :-- | :-- |
| 7.1 | Type a query, then `Delete`. | Deletes text in the search box, **not** a history item. |
| 7.2 | Empty search, item selected, `Delete`. | The item is deleted; selection moves to a neighbour (not to the top). |
| 7.3 | Pin an item, copy 20 more things. | Pinned item stays at top and is never auto-deleted. |
| 7.4 | Pin an OTP item with a running burn timer. | Pinning stops the burn (timer disappears, item stays). |
| 7.5 | Arrow up/down through 60+ items. | Selected card scrolls into view; more pages load when scrolling. |
| 7.6 | `✕`, tray icon click, tray menu (Show / Ghost / Clear history / Quit). | Each does what it says; there is no Minimize button in the header. |
| 7.7 | Settings → change theme dark/light, language fa/en, save, restart. | Both persist; direction RTL/LTR correct; all texts translated. |
| 7.8 | Panic Wipe (🔥) → in-app confirmation. | No native `confirm()` dialog; unpinned history and system clipboard are cleared; pinned items stay. |

## 8. Upgrade from a real v1.3.0 profile (data migration)

`__` = fill in on your machine.

| # | Steps | Expected |
| :-- | :-- | :-- |
| 8.1 | On a machine with real v1.3.0, copy `%APPDATA%\com.kourosh242.zeroclip\zeroclip.db*` (and `-wal`/`-shm`) to a backup. | Files exist (v1.3.0 stores the DB there). |
| 8.2 | Note a bank-card number you have in the old history. Search for it **as plaintext** in the old DB files (`Select-String`). | v1.3.0 leaves the card number in plaintext metadata — record the finding. |
| 8.3 | Install 1.4.0 over v1.3.0, start it. | Starts; history is visible; old images show as thumbnails. |
| 8.4 | Search the new DB files for the same card number in plaintext. | **Not found** (metadata is encrypted after migration). |
| 8.5 | Rows that cannot be decrypted (if you can simulate them) are removed. | App still starts; no crash. |
| 8.6 | Settings → auto-delete-days after migration. | Reset to 0 (off) on migration, so no surprise deletion. |

> Note: rows are only re-encrypted if their content can be decrypted with the **same**
> master key (Credential Manager entry must survive the upgrade — see §1).

## 9. Updates (needs the published v1.4.0 release)

| # | Steps | Expected |
| :-- | :-- | :-- |
| 12.1 | Install real **v1.3.0** → Settings → Check for updates. | v1.4.0 is offered (the 1.3.0 updater is the old one; the download is unsigned there — note the behaviour). |
| 12.2 | Finish the install; Settings shows the version from `package.json`/`tauri.conf.json`. | `v1.4.0`, architecture label correct (x64/x86). |
| 12.3 | From v1.4.0, check for updates. | "You are running the latest version". |
| 12.4 | **Later signed update:** publish e.g. v1.4.1 (signed) and update from 1.4.0. | Download progress bar, installer runs, app restarts with the new version. |
| 12.5 | **Tampered installer:** host a modified installer and point `latest.json` at it (or edit the signature). | The updater **refuses** to install; error is shown; app keeps running the old version. |
| 12.6 | Update while the window is hidden (in tray). | Update still installs (passive mode, no prompt about deleting history). |

## 10. Memory (copy real numbers into README)

Run once **hidden** (press `Esc`, wait ~10 s) and once **open**:

```powershell
$root = (Get-Process ZeroClip).Id
$all  = Get-CimInstance Win32_Process
function Kids($p){ $all | ? ParentProcessId -eq $p | % { $_.ProcessId; Kids $_.ProcessId } }
$ids  = @($root) + @(Kids $root)
(Get-Process -Id $ids | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB
```

| State | Total (ZeroClip + `msedgewebview2.exe`) |
| :-- | :-- |
| Idle in tray (hidden) | `__ MB` |
| Window open | `__ MB` |

Put the measured values into `README.md` (fa) and `README.en.md` (en). Do not guess them.

## 11. Regression spot-checks from older versions

- `alwaysOnTop: false` — the window does **not** stay above other windows.
- No auto-hide while the Magic Wand (`Tab`), the 🔥 confirmation, or typing in search is open.
- Bank card: Luhn-valid Iranians get the bank badge; `Enter` = raw digits (gateway),
  `Shift+Enter` = copy; formatted variant in the Quick Actions menu.
- Sheba/IBAN (`IR` + 24 digits) detection works.
- Persian fix engine: `sghl` → `سلام`, `ي`/`ك` → `ی`/`ک`, digits conversion both ways.
- JSON / JWT / Base64 / SHA-256 / MD5 transforms add a new item, keep the original, and copy the result.
- Transform to a text that already exists → toast, no crash, no duplicate.
- `12,345.50` through the keyboard fix stays `12,345.50` (digits/punctuation untouched).
- Both installers show English **and** Farsi in the NSIS language selector.

---

When everything is checked, fill in the memory table, add the demo GIF
(`docs/demo.gif`), and update `CHANGELOG.md` if any behaviour had to be adjusted.

## 12. v1.5.0 fixes (new)

| # | Steps | Expected |
| :-- | :-- | :-- |
| 12.1 | Open the search box on the history page (FA and EN UI). | No `(Alt+V)` text in the placeholder. |
| 12.2 | Installer: on the folder page **type** `D:\Apps\ZeroClip` (any existing drive/folder you can write to) and continue. | Setup installs there; the folder exists and contains `ZeroClip.exe` + `uninstall.exe`. |
| 12.3 | Installer: type `C:\Program Files\ZeroClip` and press Next. | **Next stays disabled** / setup refuses; it does not install into Program Files. |
| 12.4 | Reinstall 1.5.0 over 12.2's install (run the setup again, keep the folder page untouched). | The remembered folder is pre-filled and setup installs into the same folder. |
| 12.5 | Copy text in Notepad, `Alt+V`, click an item that does **not** need a transform. | The text is pasted into Notepad (focus goes back to Notepad, not to another window). |
| 12.6 | Same, but with the Telegram/Word window behind another window (focus the other window first, then `Alt+V` and pick). | The paste lands in the window that was active when you pressed the hotkey. |
| 12.7 | Create two items with the same text, use a Quick Action (e.g. digits to English) on one of them so the result equals the other. | Toast says an identical item already existed; the card does **not** show the old pre-transform text. |
| 12.8 | Delete single items repeatedly (10–20 cards, some with images), then check the size of `%APPDATA%\com.kourosh242.zeroclip\*.db`. | The file does not keep growing after each delete; it is reclaimed once free pages dominate. |
| 12.9 | Open Settings → check "Download and install" after a restart when the update banner was shown earlier. | The update is downloaded and installed (no "No update has been checked yet"). |

## 13. Second-pass fixes (v1.5.0)

| # | Steps | Expected |
| :-- | :-- | :-- |
| 13.1 | Uninstall from Apps & features, leave the `Delete app data` checkbox **unticked**. | Exactly one confirmation page; **no** second "delete history?" prompt; history survives. |
| 13.2 | Same with the checkbox **ticked**. | History + settings are gone; no extra prompt. |
| 13.3 | Silent uninstall: `uninstall.exe /S`. | Returns quickly; never waits for a message box. |
| 13.4 | Manual upgrade: install 1.5.0 over 1.4.0, choose **"Uninstall before installing"**. | No "delete history?" prompt in the middle; history survives after the upgrade. |
| 13.5 | Copy `2026`, `1404`, `125000` and `500000`, wait 90 s. | All four still exist (not auto-burned). `482915` alone is still deleted as an OTP. |
| 13.6 | Copy `Your verification code: 8351` and `کد یکبار مصرف: ۴۲۸۱`. | Both are treated as OTP and burned after 60 s. |
| 13.7 | Copy a plain English e-mail containing "wallet"/"return". | Category is **Text**, not Code. |
| 13.8 | Copy `سلام [۱] دنیا`, run Persian→English layout fix. | Brackets and parentheses stay `[ ] ( )`; only letters change. |
| 13.9 | Copy a transparent PNG (logo) from a browser. | Card thumbnail has a white background, not black. |
| 13.10 | Set Max History to 5000, create >200 items. | Scrolling reaches items past #200; search also finds them. |
| 13.11 | Change language to Persian, restart. | Tray menu is Persian. |
| 13.12 | Force a failed update download (Disconnect network right after clicking). | Error is shown; clicking "download and install" again works without pressing "check" first. |
| 13.13 | Deny autostart (e.g. group policy off) and toggle "start with Windows", Save. | Settings do **not** close; an error is shown. |
| 13.14 | Rename/corrupt one field in the settings JSON (advanced), restart. | Other settings are kept (defaults only for the broken field). |
| 13.15 | Start a password manager **as Administrator**, copy a secret from it. | The app is still recognised in the excluded list (nothing captured). |

## 14. v1.6.0 fixes

| # | Steps | Expected |
| :-- | :-- | :-- |
| 14.1 | Copy `لطفا به کارت 6037-9912-3456-7893 واریز کن`, paste it from ZeroClip. | The whole sentence is pasted; category is Text. |
| 14.2 | Copy a shopping list containing a 4-digit house number, wait 90 s. | Still there. |
| 14.3 | Use Notepad, click the desktop, open ZeroClip, press `Enter`. | Nothing is typed anywhere; the item is on the clipboard. |
| 14.4 | Use Notepad, then left-click the tray icon (also from the overflow flyout), pick an item. | Pasted into Notepad. |
| 14.5 | Tray → Clear history. Press `Enter` immediately; then repeat and confirm. | First: nothing deleted. Second: only unpinned items are deleted. |
| 14.6 | With the window open, left-click the tray icon; click it again. | Hides, then shows. No menu on left click; menu on right click. |
| 14.7 | Settings → shortcut: press `Ctrl+V`, `Shift+V`, `Alt+F4`, then `Ctrl+Shift+V`. | Only the last one is accepted. |
| 14.8 | Paste an OTP and a card from ZeroClip, open `Win+V`. | ZeroClip's writes are not listed. |
| 14.9 | Copy more than 2 MB of text. | Not recorded; the app stays responsive. |
| 14.10 | Upgrade a real 1.5.0 profile that has a message wrongly shown as a bank card. | The item is Text again; auto-delete-days is unchanged. |

## 15. v1.7.0 fixes

| # | Steps | Expected |
| :-- | :-- | :-- |
| 15.1 | Pin an item, copy two others, press 🔥 and confirm. Open `Win+V`. | Only the pinned item remains; unpinned `Win+V` entries are gone. |
| 15.2 | Press `Delete` on a pinned item, cancel; then confirm. | Kept, then deleted. |
| 15.3 | Pin an OTP, wait 90 s, unpin it, wait 90 s. | Present while pinned; burns after unpinning. |
| 15.4 | `Tab`, then `↓`, `Enter`. Copy something in another app while the menu is open. | The action applies to the item the menu was opened for. |
| 15.5 | Paste text, image and files into Notepad, Paint and Explorer (also `Shift+Enter`). | Same behaviour as 1.6.0. |
| 15.6 | Switch language, right-click the tray icon. | Menu labels use the new language. |
| 15.7 | Test profile only: remove the `com.kourosh242.zeroclip` credential, restart. | Warning banner; `zeroclip.db.unreadable.bak` exists; 🔥 removes it. |
| 15.8 | Search and save a large image with 5000 items in history. | The window stays responsive. |
| 15.9 | Push the release tag and watch Actions. | Pre-release until `verify-update-feed` passes, then Latest. |

## 16. v1.8.0 features

| # | Steps | Expected |
| :-- | :-- | :-- |
| 16.1 | Settings → Backup: export all items to a `.zcbackup` file. On a clean profile, import it. | Items merge in (pinned kept); nothing already present is overwritten. |
| 16.2 | Import the same backup with a wrong password. | Rejected with an error; history unchanged. |
| 16.3 | Export a backup, then search the file's bytes for a one-time code that is in your history. | The code's value does not appear in the file. |
| 16.4 | Select a text item, press `Ctrl+E` (also right-click / Quick Actions), edit it, paste into Notepad. | The edited text is pasted; the stored item is unchanged. |
| 16.5 | Quick Actions on `123` (number to Persian words) and on a messy multi-line text (cleanup). | Persian words for the number; cleaned text copied, original item untouched. |
| 16.6 | Delete an item, press `Ctrl+Z` within 30 s. Repeat and quit the app instead. | Undo restores it; after quitting, the deletion is permanent. |
| 16.7 | Clear History, then Panic Wipe. | Neither offers Undo. |
| 16.8 | Copy a dangerous command (e.g. `rm -rf /`), then paste it from ZeroClip. Cancel the confirmation. | A warning badge is shown; cancelling pastes nothing. |
| 16.9 | Enable Screen-share mode; look at card, OTP, JSON/JWT and image items. Turn it off. | Those items are blurred while it is on; fully visible when off. |
| 16.10 | Hover a copied `https://…` text and a `javascript:…` text. | The https item has an open-link button; the other does not. |
| 16.11 | Open the Colors filter, then the JSON/JWT filter. | Each shows only matching items. |
