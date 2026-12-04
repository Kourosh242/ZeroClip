<div align="center">
  <img src="./app-icon.svg" alt="ZeroClip Logo" width="110" height="110" />
  <h1>⚡ ZeroClip (v1.0.0)</h1>
  <p><strong>مدیریت کلیپ‌بورد فوق‌سریع، بدون مصرف رم اضافه و رمزنگاری‌شده با AES-256 برای ویندوز ۱۰ و ۱۱</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-1.0.0-10B981?style=flat-square" alt="Version" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64%20%26%20x86)-06B6D4?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%26%20Tauri%20v2-orange?style=flat-square" alt="Tauri" />
    <img src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" alt="License" />
  </p>

  <p>
    🌐 <a href="./README.en.md"><strong>Read in English (نسخه انگلیسی)</strong></a> | 🇮🇷 <a href="./README.md"><strong>فارسی</strong></a>
  </p>
</div>

---

## 🚀 چرا ZeroClip؟
بسیاری از برنامه‌های مدیریت کلیپ‌بورد بر پایه Electron ساخته شده‌اند و بین ۱۵۰ تا ۳۰۰ مگابایت رم مصرف می‌کنند. **ZeroClip** با هسته **Rust** و **Tauri v2** ساخته شده است تا:
- در پس‌زمینه **کمتر از ۲۰ مگابایت رم** مصرف کند.
- با کلید میانبر `Alt + V` در کسری از ثانیه باز شود.
- تمام تاریخچه شما را با **AES-256-GCM** رمزنگاری کند.

## ✨ ویژگی‌های کلیدی
- 💳 **تشخیص هوشمند کارت‌های بانکی ایران و شبا:** اعتبارسنجی Luhn، تشخیص خودکار بیش از ۲۴ بانک ایرانی (ملی، ملت، سامان، بلوبانک، پاسارگاد، تجارت و...) با رنگ برند، و کپی بدون فاصله آماده درگاه شاپرک با زدن `Enter`.
- 🇮🇷 **ویراستار سریع فارسی (`Tab`):**
  - تبدیل ارقام فارسی به انگلیسی (`۱۲۳` ➔ `123`) و برعکس.
  - اصلاح خودکار `ي` و `ك` عربی و نیم‌فاصله (`می شود` ➔ `می‌شود`).
  - اصلاح تایپ اشتباهی کیبورد (`sghl` ➔ `سلام`).
- 👨‍💻 **ابزارهای برنامه‌نویسی (DevTools):** زیباسازی و فشرده‌سازی JSON، رمزگشایی JWT، Base64 و تولید هش `SHA-256` / `MD5`.
- 🛡️ **امنیت و حریم خصوصی:**
  - **حالت روح (Ghost Mode):** توقف موقت ضبط کلیپ‌بورد.
  - **خودتخریبی رمزها (Auto-Burn):** حذف خودکار کدهای OTP و رمزها پس از ۶۰ ثانیه.
  - **فیلتر برنامه‌های مستثنی:** نادیده‌گرفتن پسورد منیجرها (`KeePass.exe`, `1Password.exe`, `Bitwarden.exe`).
  - **دکمه پاکسازی اضطراری (Panic Wipe).**

## 📥 دانلود و نصب
آخرین نسخه نصب‌کننده ویندوز (۶۴ بیتی و ۳۲ بیتی) را از بخش [Releases](https://github.com/Kourosh242/ZeroClip/releases/latest) دانلود کنید:
- `ZeroClip_1.0.0_x64-setup.exe` (ویندوز ۱۰/۱۱ ۶۴ بیتی)
- `ZeroClip_1.0.0_x86-setup.exe` (ویندوز ۱۰/۱۱ ۳۲ بیتی)

## ⌨️ کلیدهای میانبر
| کلید میانبر | عملکرد |
| :--- | :--- |
| `Alt + V` | باز و بسته کردن پنجره Spotlight |
| `↑` / `↓` | جابجایی بین آیتم‌ها |
| `Enter` | کپی و چسباندن خودکار در برنامه فعال |
| `Shift + Enter` | کپی بدون چسباندن خودکار |
| `Tab` | باز کردن منوی عملیات سریع (ویراستار فارسی / DevTools) |
| `Ctrl + P` | پین / برداشتن پین آیتم |
| `Delete` | حذف آیتم |
| `Esc` | بستن پنجره |

## 🔒 معماری امنیتی
تمام آیتم‌های کلیپ‌بورد قبل از ذخیره در SQLite با **AES-256-GCM** رمزنگاری می‌شوند. کلید ۲۵۶ بیتی با CSPRNG تولید شده و در **Windows Credential Manager** نگهداری می‌شود.

## 🛠️ بیلد از سورس کد
```bash
git clone https://github.com/Kourosh242/ZeroClip.git
cd ZeroClip
npm install
npm run tauri build
```
