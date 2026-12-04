<div align="center">
  <img src="./app-icon.svg" alt="ZeroClip Logo" width="110" height="110" />
  <h1>⚡ ZeroClip (v1.1.0)</h1>
  <p><strong>Ultra-fast, zero-bloat, AES-256 encrypted Clipboard Manager for Windows 10 & 11</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-1.1.0-10B981?style=flat-square" alt="Version" />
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
- `ZeroClip_1.1.0_x64-setup.exe` (Windows 10/11 64-bit)
- `ZeroClip_1.1.0_x86-setup.exe` (Windows 10/11 32-bit)

## 🆕 What's New in v1.1.0
- Added Close (`✕`) and Minimize (`─`) window buttons in the frameless header.
- Smart GitHub Tag + Architecture-Aware Updater (`x64` / `x86`) with live download progress bar.
- Fixed `Alt+V` global shortcut (`ShortcutState::Pressed` filter) and System Tray click-to-toggle (`MouseButtonState::Up` + 600ms focus grace period).
- Full Light Mode theme support across Settings and all UI modals.
- In-place Magic Wand transformations without closing the window or creating duplicate clipboard items.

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
