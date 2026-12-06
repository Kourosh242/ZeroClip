<div align="center">
  <img src="./app-icon.svg" alt="ZeroClip Logo" width="110" height="110" />
  <h1>⚡ ZeroClip (v1.4.0)</h1>
  <p><strong>مدیریت کلیپ‌بورد فوق‌سریع، سبک و رمزنگاری‌شده با AES-256 برای ویندوز ۱۰ و ۱۱</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-1.4.0-10B981?style=flat-square" alt="Version" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64%20%26%20x86)-06B6D4?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%26%20Tauri%20v2-orange?style=flat-square" alt="Tauri" />
    <img src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" alt="License" />
  </p>

  <p>
    🌐 <a href="./README.en.md"><strong>Read in English (نسخه انگلیسی)</strong></a> | 🇮🇷 <a href="./README.md"><strong>فارسی</strong></a>
  </p>
</div>

<!-- TODO: یک ویدیوی کوتاه واقعی در ./docs/demo.gif قرار دهید -->
> 🎞️ **گیف دمو:** _جایگاه‌نگهدار – فایل `docs/demo.gif` (Alt+V ← جستجو ← Enter ← چسباندن تصویر)._

> ⚠️ **وضعیت راستی‌آزمایی نسخه ۱.۴.۰:** کد کامپایل می‌شود، تست‌های واحد پاس می‌شوند و برنامه و نصب‌کننده‌ها روی ویندوزِ گیت‌هاب (CI) ساخته می‌شوند. اما **رفتار زمان اجرا توسط CI بررسی نشده**؛ لطفاً [`docs/TESTING.md`](./docs/TESTING.md) را روی یک دیسکتاپ واقعی ویندوز اجرا کنید. اعداد حافظه تا زمان اندازه‌گیری، جایگاه‌نگهدار باقی می‌مانند.

---

## 🚀 چرا ZeroClip؟
هسته برنامه با **Rust** و **Tauri v2** نوشته شده (نه Electron):
- هسته بومی Rust؛ رابط کاربری توسط WebView2 خود ویندوز رندر می‌شود (بدون Chromium همراه برنامه).
- باز شدن آنی با کلید میانبر `Alt + V`.
- رمزنگاری **AES-256-GCM** برای داده‌های ذخیره‌شده، با کلید در **Windows Credential Manager**.

### 📏 مصرف حافظه
اعداد واقعی پس از بنچمارک روی یک سیستم واقعی اینجا درج می‌شوند. **به یک عدد Task Manager اکتفا نکنید**: ZeroClip یک پردازش Rust کوچک **به‌علاوه** پردازش‌های فرزند `msedgewebview2.exe` است.

| حالت | مجموع Private Working Set (ZeroClip + `msedgewebview2.exe`) |
| :--- | :--- |
| بیکار در سینی سیستم (پنجره مخفی) | __ مگابایت |
| پنجره باز | __ مگابایت |

<details>
<summary>روش درست اندازه‌گیری</summary>

۱. **Task Manager ← تب Details** را باز کنید و ستون **Memory (private working set)** را اضافه کنید.
۲. هم `ZeroClip.exe` و هم همه‌ی `msedgewebview2.exe`هایی که فرزند آن هستند را یادداشت کنید (در Process Explorer: View ← Show Process Tree).
۳. مجموع را حساب کنید؛ یک‌بار با پنجره **مخفی** (حدود ۱۰ ثانیه بعد از `Esc`) و یک‌بار با پنجره **باز**.
۴. معادل PowerShell:
   ```powershell
   $root = (Get-Process ZeroClip).Id
   $all  = Get-CimInstance Win32_Process
   function Kids($p){ $all | ? ParentProcessId -eq $p | % { $_.ProcessId; Kids $_.ProcessId } }
   $ids  = @($root) + @(Kids $root)
   (Get-Process -Id $ids | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB
   ```
</details>

## ✨ ویژگی‌های کلیدی
- 🖼️ **تصویر، اسکرین‌شات و فایل:** اسکرین‌شات‌های `Win+Shift+S` و تصاویر کپی‌شده به‌صورت **تصویر واقعی** (`CF_DIB`) در تلگرام، Word، Paint و مرورگر چسبانده می‌شوند. فایل‌های کپی‌شده در Explorer (`CF_HDROP`) هم ضبط و بازگردانی می‌شوند. روی هر کارت تصویر دکمه **ذخیره تصویر** (PNG در `Pictures\ZeroClip`) وجود دارد.
- 💳 **تشخیص هوشمند کارت بانکی و شبا:** اعتبارسنجی Luhn، بیش از ۲۴ بانک ایرانی با رنگ برند و کپی بدون فاصله آماده درگاه با `Enter`.
- 🇮🇷 **ویراستار سریع فارسی (`Tab`):** تبدیل ارقام، اصلاح `ي`/`ك` عربی و نیم‌فاصله، و اصلاح تایپ اشتباهی کیبورد (`sghl` ➔ `سلام`).
- 👨‍💻 **ابزارهای برنامه‌نویسی:** JSON، JWT، Base64 و هش `SHA-256` / `MD5`.
- 🛡️ **امنیت و حریم خصوصی:** حالت روح، خودتخریبی OTP (با تایمر واقعی)، احترام به مدیرهای رمز (پایین‌تر)، و پاکسازی اضطراری.

## 📥 دانلود و نصب
آخرین نصب‌کننده (۶۴ و ۳۲ بیتی) را از [Releases](https://github.com/Kourosh242/ZeroClip/releases/latest) دانلود کنید:
- `ZeroClip_1.4.0_x64-setup.exe`
- `ZeroClip_1.4.0_x86-setup.exe`

## 🔒 مدل امنیتی
**ZeroClip از این‌ها محافظت می‌کند:**
- تاریخچه کلیپ‌بورد **در حالت ذخیره‌شده** (دیتابیس رمزنگاری‌شده، کلید در Credential Manager، هش‌های کلیددار تا مقدارها از روی فایل دیتابیس قابل حدس‌زدن نباشند)؛
- تاریخچه شما در برابر **سایر کاربران ویندوز** و کسی که فقط یک کپی از فایل دیتابیس دارد؛
- در برابر **بروزرسانی دستکاری‌شده** (امضا پیش از نصب بررسی می‌شود).

**ZeroClip از این‌ها محافظت _نمی‌کند_:**
- **بدافزار یا هر پردازشی که با همان کاربر ویندوز اجرا شود**: خودش می‌تواند کلیپ‌بورد را بخواند، کلید را از Credential Manager بخواند یا کلید شبیه‌سازی کند؛
- مهاجم با دسترسی ادمین یا دامپ حافظه‌ی زنده؛
- رمزی که در خود کلیپ‌بورد سیستم است (خودتخریبی OTP فقط نسخه‌ی ZeroClip را پاک می‌کند).

**مدیرهای رمز:** پیش از خواندن هر محتوا، قالب‌های `ExcludeClipboardContentFromMonitorProcessing`، `Clipboard Viewer Ignore` و `CanIncludeInClipboardHistory` (= ۰) بررسی می‌شوند. اگر هرکدام وجود داشته باشد آن تغییر کلاً نادیده گرفته می‌شود (چیزی خوانده، ذخیره یا لاگ نمی‌شود). فهرست قابل‌ویرایش برنامه‌های مستثنی (بر اساس **صاحب کلیپ‌بورد**، یعنی برنامه‌ای که کپی کرده) فیلتر ثانویه است.

## 🔄 بروزرسانی
بروزرسانی درون‌برنامه‌ای با updater رسمی Tauri انجام می‌شود. نصاب فقط از GitHub Releases همین مخزن و روی HTTPS دانلود می‌شود و **امضای minisign آن با کلید عمومی داخل برنامه، پیش از اجرای نصاب، بررسی می‌شود**؛ در صورت مغایرت بروزرسانی لغو می‌شود. هر دو معماری `x64` و `x86` در فید امضاشده `latest.json` منتشر می‌شوند.

<details>
<summary>برای نگهدارنده‌ها: راه‌اندازی یک‌بارهٔ امضا</summary>

کلید خصوصی و رمزش **فقط** در دو Secret مخزن و یک نسخهٔ پشتیبان آفلاین نگه‌داری می‌شوند. اگر کلید خصوصی گم شود، هیچ بروزرسانی بعدی امضا نمی‌شود و کاربران باید دستی نصب کنند.

```bash
umask 077; mkdir -p ~/.zeroclip-secrets
npx tauri signer generate --ci -w ~/.zeroclip-secrets/zeroclip.key   # رمز را می‌پرسد
```

۱. **کلید عمومی** (محتوای فایل `zeroclip.key.pub`، یک خط base64) را در `src-tauri/tauri.conf.json ← plugins.updater.pubkey` بگذارید و commit کنید.
۲. GitHub ← مخزن ← **Settings → Secrets and variables → Actions → New repository secret**:
   - `TAURI_SIGNING_PRIVATE_KEY` = **کل محتوای** فایل `~/.zeroclip-secrets/zeroclip.key` (همراه با خط `untrusted comment:`).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = همان رمزی که هنگام ساخت کلید وارد کردید.
   هر دو فقط به‌عنوان «مقدار Secret» وارد می‌شوند و CI آن‌ها را چاپ نمی‌کند (فقط خالی نبودنشان را بررسی می‌کند).
۳. از `zeroclip.key` و رمزش یک **پشتیبان آفلاین** بگیرید (مدیر رمز / فلش رمزنگاری‌شده). هرگز commit نکنید؛ `.gitignore` شامل `.tauri/`، `.secrets/`، `.zeroclip-secrets/` و `*.key` است.
۴. تگ بزنید (`git tag v1.4.0 && git push origin v1.4.0`). workflow هر دو معماری را می‌سازد و امضا می‌کند، نصب‌کننده‌ها + فایل‌های `.sig` + `latest.json` را منتشر می‌کند و `verify-update-feed` اگر یکی از `windows-x86_64` یا `windows-i686` امضا نداشته باشد شکست می‌خورد.
</details>

## 🚀 تغییرات نسخه ۱.۴.۰
- **پیست بومی تصویر و فایل:** تصویر به‌صورت بیت‌مپ (نه متن base64) و فایل‌ها به‌صورت `CF_HDROP` در کلیپ‌بورد نوشته می‌شوند؛ دکمه **ذخیره تصویر**؛ منوی کلیک راست اختصاصی.
- **مصرف رم کمتر:** رابط فقط یک بندانگشتی ≤۳۲۰ پیکسل دریافت می‌کند و تصویر کامل یک blob رمزنگاری‌شده است که هرگز از WebView عبور نمی‌کند. تغییر کلیپ‌بورد با `GetClipboardSequenceNumber` تشخیص داده می‌شود (دیگر هر ۲۵۰ms دوباره انکود نمی‌شود)، WebView2 هنگام مخفی بودن در حالت کم‌مصرف می‌رود و Working Set کم می‌شود.
- **قفل‌کردن WebView2:** منوی راست مرورگر، نوار وضعیت و کنترل زوم غیرفعال می‌شوند؛ کلیدهای میانبر مرورگر و devtools در نسخه نهایی خاموش‌اند؛ `Ctrl+P` در هر زبان کیبورد آیتم را پین می‌کند. منوی راست‌کلیک اختصاصی ZeroClip جای منوی بومی را گرفت. (دیالوگ چاپ و دانلود بومی لزوماً توسط تنظیمات WebView2 مسدود نمی‌شوند؛ فقط میانبرهایی که آن‌ها را باز می‌کنند گرفته می‌شوند.)
- **رفع مشکلات امنیتی:** کلید اصلی با خطای موقت keyring بازنویسی نمی‌شود، متادیتای کارت بانکی رمزنگاری می‌شود، هش محتوا کلیددار (HMAC) است، قالب‌های مدیر رمز رعایت می‌شوند، حالت روح نشت نمی‌کند، بروزرسانی امضاشده.
- **کلید میانبر** فقط با `RegisterHotKey` سیستم‌عامل ثبت می‌شود (بدون polling کلید)؛ اگر ترکیب اشغال باشد اطلاع داده می‌شود و از تنظیمات می‌توانید ترکیب دیگری انتخاب کنید.

فهرست کامل در [CHANGELOG.md](./CHANGELOG.md).

## ⌨️ کلیدهای میانبر
| کلید | عملکرد |
| :--- | :--- |
| `Alt + V` | باز/بسته کردن Spotlight (قابل تغییر) |
| `↑` / `↓` | جابجایی |
| `Enter` | چسباندن در برنامه فعال (تصویر / فایل / متن) |
| `Shift + Enter` | کپی بدون چسباندن |
| `Tab` | منوی عملیات سریع |
| `Ctrl + P` | پین / برداشتن پین |
| `Ctrl + F` | فوکوس روی جستجو |
| `Delete` | حذف آیتم (وقتی کادر جستجو خالی است) |
| `Esc` | بستن پنجره |

## 🛠️ بیلد از سورس
پیش‌نیازها: Node.js 20+، Rust stable با toolchain `x86_64-pc-windows-msvc` (یا `i686-pc-windows-msvc`) و WebView2 (روی ویندوز ۱۱ از قبل نصب است).
```bash
git clone https://github.com/Kourosh242/ZeroClip.git
cd ZeroClip
npm ci
npx tauri build              # چون artifactهای updater فعال‌اند به TAURI_SIGNING_PRIVATE_KEY(_PASSWORD) نیاز دارد
npx tauri build --no-bundle  # فقط برنامه، بدون نصب‌کننده و بدون کلید امضا
```

CI (`.github/workflows/ci.yml`) روی `windows-latest` این‌ها را اجرا می‌کند: `npm ci`، `npm run build`، `cargo check --all-targets --locked`، `cargo clippy --all-targets --locked`، `cargo test --locked` و یک `tauri build --no-bundle` کامل. رفتار زمان اجرا **توسط CI بررسی نمی‌شود** — به [`docs/TESTING.md`](./docs/TESTING.md) نگاه کنید.
