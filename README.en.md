<div align="center">
  <img src="./app-icon.svg" alt="ZeroClip Logo" width="110" height="110" />
  <h1>⚡ ZeroClip (v1.2.0)</h1>
  <p><strong>Ultra-fast, zero-bloat, AES-256 encrypted Clipboard Manager for Windows 10 & 11</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-1.2.0-10B981?style=flat-square" alt="Version" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64%20%26%20x86)-06B6D4?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%26%20Tauri%20v2-orange?style=flat-square" alt="Tauri" />
    <img src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" alt="License" />
  </p>

  <p>
    🇮🇷 <a href="./README.md"><strong>مطالعه به زبان فارسی (Persian)</strong></a> | 🌐 <a href="./README.en.md"><strong>English</strong></a>
  </p>
</div>

---

## 🚀 Why ZeroClip?
Unlike Electron-based clipboard managers that consume 150–300 MB of RAM, **ZeroClip** is built with **Rust** and **Tauri v2**:
- **< 20 MB RAM** footprint in the background.
- Instant Spotlight popup via `Alt + V`.
- **AES-256-GCM** encryption at rest with **Windows Credential Manager** key storage.

## ✨ Key Features
- 💳 **Smart Iranian Bank Card & Sheba (IBAN) Detector:** Luhn validation, 24+ Iranian Bank BINs with brand badges, and gateway-ready raw digit copy on `Enter`.
- 🇮🇷 **Persian Quick Fix Engine (`Tab`):** Convert digits (`۱۲۳` ↔ `123`), fix Arabic `ي`/`ك` & ZWNJ, and fix mistyped keyboard layouts (`sghl` ➔ `سلام`).
- 👨‍💻 **Built-in DevTools:** JSON Prettify/Minify, JWT Decoder, Base64 Encode/Decode, and `SHA-256` / `MD5` hash generator.
- 🛡️ **Privacy & Security:** Ghost Mode, OTP/Password Auto-Burn (60s), Excluded Apps filter, and Panic Wipe.

## 📥 Download & Install
Download the latest Windows installer (x64 & x86) from [Releases](https://github.com/Kourosh242/ZeroClip/releases/latest):
- `ZeroClip_1.3.0_x64-setup.exe` (Windows 10/11 64-bit)
- `ZeroClip_1.3.0_x86-setup.exe` (Windows 10/11 32-bit)

## 🚀 What's New in v1.3.0
- **Bulletproof `Alt+V` Global Shortcut:** Dual-layer hotkey registration (Tauri `global-shortcut` + Win32 `GetAsyncKeyState` fallback with 300ms debounce) and smart visibility/focus check (`!is_visible || is_minimized || !is_focused` -> bring to front).
- **Fixed `Always-on-Top` Window Behavior:** Set `alwaysOnTop: false` and `skipTaskbar: false` so ZeroClip naturally goes behind other windows when you switch to another app.
- **Smart Updater Engine v2:** Checks both `/releases` and `/tags` with lenient SemVer parsing (`1.3` -> `1.3.0`), `asset_ready` status, `x64`/`x86` asset matching, and unit tests.

## 🚀 What's New in v1.2.0
- **SemVer Smart Updater:** Queries all GitHub releases, strictly checks `remote > current`, detects `x64`/`x86` architecture, validates PE magic bytes (`MZ`), and launches the installer cleanly without UAC `Error 740`.
- **Rock-Solid Window Stability:** Removed `WindowEvent::Focused(false)` auto-hide and replaced native `window.confirm()` with an in-app React confirmation modal for Panic Wipe (`🔥`) and Magic Wand (`Tab`).
- **Streamlined Header Controls:** Removed redundant Minimize (`─`) button, keeping only Close (`✕`) to System Tray.
- **NSIS Installer Directory Selection:** Enabled `currentUser` install mode so users can freely choose their installation folder/drive.

## ⌨️ Keyboard Shortcuts
| Shortcut | Action |
| :--- | :--- |
| `Alt + V` | Toggle Spotlight window |
| `↑` / `↓` | Navigate items |
| `Enter` | Copy & auto-paste into active window |
| `Shift + Enter` | Copy without auto-paste |
| `Tab` | Open Quick Actions menu |
| `Ctrl + P` | Pin / Unpin item |
| `Delete` | Delete item |
| `Esc` | Hide window |

## 🛠️ Build from Source
```bash
git clone https://github.com/Kourosh242/ZeroClip.git
cd ZeroClip
npm install
npm run tauri build
```
