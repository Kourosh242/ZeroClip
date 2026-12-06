<div align="center">
  <img src="./app-icon.svg" alt="ZeroClip Logo" width="110" height="110" />
  <h1>⚡ ZeroClip (v1.4.0)</h1>
  <p><strong>Ultra-fast, zero-bloat, AES-256 encrypted Clipboard Manager for Windows 10 & 11</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-1.4.0-10B981?style=flat-square" alt="Version" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64%20%26%20x86)-06B6D4?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%26%20Tauri%20v2-orange?style=flat-square" alt="Tauri" />
    <img src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" alt="License" />
  </p>

  <p>
    🇮🇷 <a href="./README.md"><strong>مطالعه به زبان فارسی (Persian)</strong></a> | 🌐 <a href="./README.en.md"><strong>English</strong></a>
  </p>
</div>

<!-- TODO: replace with a real screen recording: ./docs/demo.gif -->
> 🎞️ **Demo GIF:** _placeholder – `docs/demo.gif` (Alt+V → search → Enter → paste an image)._

---

## 🚀 Why ZeroClip?
Built with **Rust** and **Tauri v2** instead of Electron:
- Native Rust core; the UI is rendered by the system WebView2 runtime (no bundled Chromium).
- Instant Spotlight popup via `Alt + V`.
- **AES-256-GCM** encryption at rest with the key stored in **Windows Credential Manager**.

### 📏 Memory usage
Measured values will be published here after benchmarking on a real machine. **Do not trust a single Task Manager number**: ZeroClip runs a small Rust process *plus* child `msedgewebview2.exe` processes.

| State | Total private working set (ZeroClip + `msedgewebview2.exe`) |
| :--- | :--- |
| Idle in tray (window hidden) | __ MB |
| Window open | __ MB |

<details>
<summary>How to measure it correctly</summary>

1. Open **Task Manager → Details** (not "Processes") and add the column **Memory (private working set)**.
2. Note `ZeroClip.exe` **and every `msedgewebview2.exe` that is a child of it** (in Process Explorer: View → Show Process Tree; in Task Manager the children are grouped under ZeroClip on the Processes tab).
3. Sum them. Do it once with the window **hidden** (wait ~10 s after pressing `Esc`) and once with the window **open**.
4. PowerShell alternative:
   ```powershell
   $root = (Get-Process ZeroClip).Id
   $all  = Get-CimInstance Win32_Process
   function Kids($p){ $all | ? ParentProcessId -eq $p | % { $_.ProcessId; Kids $_.ProcessId } }
   $ids  = @($root) + @(Kids $root)
   (Get-Process -Id $ids | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB
   ```
</details>

## ✨ Key Features
- 🖼️ **Images, screenshots and files:** `Win+Shift+S` screenshots and copied images are pasted back as **real images** (`CF_DIB`) into Telegram, Word, Paint, browsers…; files copied in Explorer (`CF_HDROP`) are captured and restored too. Every image card has a **Save Image** button (PNG in `Pictures\ZeroClip`).
- 💳 **Smart Iranian Bank Card & Sheba (IBAN) Detector:** Luhn validation, 24+ Iranian Bank BINs with brand badges, and gateway-ready raw digit copy on `Enter`.
- 🇮🇷 **Persian Quick Fix Engine (`Tab`):** Convert digits (`۱۲۳` ↔ `123`), fix Arabic `ي`/`ك` & ZWNJ, and fix mistyped keyboard layouts (`sghl` ➔ `سلام`).
- 👨‍💻 **Built-in DevTools:** JSON Prettify/Minify, JWT Decoder, Base64 Encode/Decode, and `SHA-256` / `MD5` hash generator.
- 🛡️ **Privacy & Security:** Ghost Mode, OTP Auto-Burn (enforced by a timer), password-manager aware capture (see below), and Panic Wipe.

## 📥 Download & Install
Download the latest Windows installer (x64 & x86) from [Releases](https://github.com/Kourosh242/ZeroClip/releases/latest):
- `ZeroClip_1.4.0_x64-setup.exe` (Windows 10/11 64-bit)
- `ZeroClip_1.4.0_x86-setup.exe` (Windows 10/11 32-bit)

## 🔒 Security model
**ZeroClip protects:**
- your clipboard history **at rest** (encrypted database, key in Windows Credential Manager, keyed hashes so values cannot be brute-forced from the database file);
- your history **from other Windows users** and from anyone who only gets a copy of the database file;
- against **tampered updates** (signature verified before install).

**ZeroClip does _not_ protect against:**
- **malware or any process running as the same Windows user** – it can read the clipboard itself, read the key from Credential Manager, or inject keystrokes. Treat ZeroClip like any other app in your session;
- an attacker with administrator rights / a live memory dump while the app is unlocked;
- secrets while they sit in the *system* clipboard (OTP auto-burn only removes ZeroClip's copy).

**Password managers:** before any clipboard content is read, ZeroClip checks the Windows opt-out formats `ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore` and `CanIncludeInClipboardHistory` (= 0). If any is present the change is skipped entirely (nothing is read, stored or logged). The user-editable list of excluded executables (checked against the **clipboard owner**, i.e. the app that copied) is a secondary filter.

## 🔄 Updates
In-app updates use the official Tauri updater. The installer is downloaded from this repository's GitHub Releases over HTTPS and its **minisign signature is verified against the public key embedded in the app before the installer is run**; a mismatch aborts the update. Both `x64` and `x86` builds are published in the signed `latest.json` feed.

<details>
<summary>Maintainers: one-time signing setup</summary>

```bash
npx tauri signer generate -w ~/.tauri/zeroclip.key   # keep this file private, never commit it
```
1. Put the printed **public key** into `src-tauri/tauri.conf.json → plugins.updater.pubkey`.
2. Add repository secrets `TAURI_SIGNING_PRIVATE_KEY` (file content) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. Tag a release (`git tag v1.4.0 && git push --tags`). The workflow builds, signs and publishes both architectures and verifies that `latest.json` contains both.
</details>

## 🚀 What's New in v1.4.0
- **Native image & file paste:** images are written to the clipboard as bitmaps (not as base64 text) and files as `CF_HDROP`; **Save Image** button; right-click menu.
- **Lower memory:** the UI only receives a ≤320 px thumbnail; the full image is an encrypted blob that never passes through the WebView. Clipboard changes are detected with `GetClipboardSequenceNumber` (no more re-encoding every 250 ms), the WebView2 is put into low-memory mode and the working set is trimmed whenever the window is hidden.
- **WebView2 lock-down:** no browser context menu / "Save as", no downloads, no print dialog, no devtools in release, `Ctrl+P` pins the item on any keyboard layout.
- **Security fixes:** master key is never overwritten on a transient keyring error, bank-card metadata is encrypted, content hashes are keyed (HMAC), password-manager formats are honoured, Ghost Mode no longer leaks, signed updates.
- **Hotkey** now uses the OS `RegisterHotKey` only (no key polling); if the combination is taken you are told and can pick another one in Settings.

See [CHANGELOG.md](./CHANGELOG.md) for the complete list.

## ⌨️ Keyboard Shortcuts
| Shortcut | Action |
| :--- | :--- |
| `Alt + V` | Toggle Spotlight window (configurable) |
| `↑` / `↓` | Navigate items |
| `Enter` | Paste into the active window (image / files / text) |
| `Shift + Enter` | Copy without auto-paste |
| `Tab` | Open Quick Actions menu |
| `Ctrl + P` | Pin / Unpin item |
| `Ctrl + F` | Focus search |
| `Delete` | Delete item (when the search box is empty) |
| `Esc` | Hide window |

## 🛠️ Build from Source
```bash
git clone https://github.com/Kourosh242/ZeroClip.git
cd ZeroClip
npm install
npm run tauri build   # needs TAURI_SIGNING_PRIVATE_KEY because updater artifacts are enabled
```
