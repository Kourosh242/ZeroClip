## ZeroClip 1.7.0

A data-safety and reliability release: the findings of a code review of 1.6.0 are fixed.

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
