## ZeroClip 1.6.1

Same fixes as 1.6.0, re-released with a corrected update feed: the 1.6.0
`latest.json` download URLs pointed at `api.github.com` asset endpoints
instead of the public release download URLs. 1.6.1 pins the release action
back to the version that generated the 1.5.0 feed, and the workflow now
verifies the feed's URLs and signature key ids before finishing. There are
no app-code changes from 1.6.0 — your history, pinned items and settings
carry over exactly as they would have from 1.5.0.

---

A reliability and data-safety release: 18 bugs found in a code review of 1.5.0 are
fixed. Updating is recommended for everyone.

### Data safety

- **A card number inside a message no longer replaces the message.** Only a text that
  is nothing but a card or Sheba number is treated as a bank card. Items that 1.5.0
  stored wrongly are repaired on first start.
- **Ordinary text is no longer auto-burned.** One-time-code wording must be a whole
  word, close to the number, in a short message.
- **Paste no longer goes into an old window** after opening ZeroClip from the tray.
  If the target cannot take focus, the item stays on the clipboard and nothing is typed.
- **Tray → Clear history** now asks first and keeps pinned items.
- **Keys no longer reach the list behind a confirmation dialog.**
- **Text actions create a new item**; the original is never overwritten.
- **JSON prettify / minify** keeps large numbers and key order exactly.
- **Fix Persian** never joins two lines.

### Behaviour

- Search treats `ي/ی`, `ك/ک`, Persian and Latin digits, and ZWNJ as the same.
- The whole history is listed (it stopped at 1000 items).
- Shortcuts that would take over typing (`Ctrl+V`, `Shift+V`, `Alt+F4`, …) are refused.
  If one was saved before, it is reset to `Alt+V`.
- Text larger than 2 MB is not recorded.
- OTP and card values that ZeroClip puts on the clipboard are kept out of Windows
  clipboard history (`Win+V`) and cloud sync.
- Excluded apps can be separated with the Persian comma `،`.
- Double-clicking the pin / delete / save button no longer pastes.
- A pasted item moves to the top.
- Saving two images in the same second no longer overwrites the first.
- Left-clicking the tray icon shows / hides the window; the menu is on right click.

### Note

The first copy made by *another* app (for example the SMS or bank app you copied a
code from) can still be in Windows clipboard history; ZeroClip only controls its own
writes.
