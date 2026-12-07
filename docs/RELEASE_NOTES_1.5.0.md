## ZeroClip 1.5.0

This release fixes the setup screen, makes pasting land where you expect, and
cleans up a handful of behaviour problems that were quietly getting in the way.

### Fixed

- **Choosing where to install.** The setup page now tells you that you can type a
  path directly (for example `D:\Apps\ZeroClip`), including another drive. The
  Browse button is Windows' old folder picker, which has no address bar, so typing
  is the reliable way. The folder you pick is remembered and later updates install
  there too. Folders a per-user setup cannot write to (such as `C:\Program Files`)
  are refused before anything is copied.
- **Pasting into the wrong window.** ZeroClip hid its window and then sent `Ctrl+V`
  after a short delay, without checking where the focus had gone. It now remembers
  the window you came from, hands the focus back to it, and only then pastes.
- **The search box claiming `Alt+V`.** The shortcut is yours to change, so the hint
  was wrong for anyone who had. The text is gone.
- **Years and prices being deleted as one-time codes.** Any 4–8 digit text was
  treated as an OTP and auto-deleted after a minute — `2026`, `1404` and `125000`
  included. A bare code of 6–8 digits is still recognised (rounded amounts and
  1900–2100 years excepted), shorter ones only when the text actually says "code"
  or "رمز", and a number inside a sentence is never burned.
- **Ordinary text showing up as code.** A single word like "wallet" or "classic"
  was enough to label a paragraph as code. It now needs real code markers on word
  boundaries, at least two of them.
- **Panic Wipe saying it worked when it hadn't.** Errors were swallowed; now you
  are told, and the success message only appears after the wipe actually happened.
- **Password managers started as Administrator being ignored.** The exclusion list
  could not read the name of an elevated process. It can now.
- **Transparent images showing as black squares** in the history list. Thumbnails
  are composited onto white instead of dropping transparency.
- **The database file growing without limit.** SQLite does not hand freed pages
  back to disk; the file now compacts itself when free pages pile up.
- **Items past the 200th being unreachable** when Max History was set higher; the
  list now follows your setting.
- **A failed update download breaking the button** until you pressed "check"
  again. It re-checks by itself.
- **The tray menu staying English** on a Persian install. It follows your language.
- **Persian ↔ English layout fix corrupting brackets:** `سلام [۱] دنیا` used to
  come out as `sghl P۱O nkdh`. Punctuation now stays as it is.
- **The uninstaller asking twice about your data**, and being able to hang a silent
  uninstall, and asking in the middle of a manual upgrade. The built-in
  "Delete app data" checkbox is the only question now.
- **Settings resetting themselves** if a single field was missing from the stored
  JSON (this would have bitten on the first version that adds a setting).
- **A crash during the v1.3 migration could delete image rows** and double-encrypt
  metadata. The migration is now all-or-nothing.
- **Update URLs were compared case-sensitively**, so a change in how GitHub writes
  the owner name would have rejected every genuine update.

### Under the hood

- The clipboard list no longer holds the database lock while decrypting history,
  and image rows are skipped before decryption when you search.
- An oversized image on the clipboard is no longer read several times over.
- 34 unit tests cover the classifier, crypto, database, image pipeline and updater
  (four of them new in this release, for the OTP rules, the code heuristic, the
  layout fix and the update URL check).

### Upgrading

Download `ZeroClip_1.5.0_x64-setup.exe` (64-bit) or `ZeroClip_1.5.0_x86-setup.exe`
(32-bit). Installers are signed and in-app updates are verified before they run.

**If you are on 1.3.0 or older**, install this one manually: the signing key was
replaced in 1.4.0, so the old build cannot verify the new update. From 1.5.0
onwards in-app updates work normally.
