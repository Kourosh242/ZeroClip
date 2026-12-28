# 🔒 Security Policy / سیاست امنیتی ZeroClip

## 🇮🇷 فارسی
- **رمزنگاری در حالت سکون:** محتوا، متادیتا (از جمله اطلاعات کارت بانکی)، بندانگشتی و تصویر کامل با **AES-256-GCM** و Nonce تصادفی ۹۶ بیتی (از CSPRNG سیستم‌عامل، برای هر رمزنگاری جدید) رمز می‌شوند.
- **کلید:** کلید ۲۵۶ بیتی با CSPRNG ساخته و فقط در **Windows Credential Manager** نگهداری می‌شود؛ فقط وقتی وجود نداشته باشد ساخته می‌شود و در خطاهای موقت هرگز بازنویسی نمی‌شود.
- **هش محتوا:** برای حذف تکراری‌ها از HMAC-SHA256 با زیرکلید مشتق‌شده استفاده می‌شود (نه SHA-256 ساده).
- **مدیرهای رمز:** قالب‌های `ExcludeClipboardContentFromMonitorProcessing`، `Clipboard Viewer Ignore` و `CanIncludeInClipboardHistory=0` پیش از خواندن محتوا بررسی می‌شوند.
- **تاریخچهٔ ویندوز:** مقدارهای OTP و کارتی که ZeroClip روی کلیپ‌بورد می‌گذارد از تاریخچهٔ `Win+V` و همگام‌سازی ابری مستثنی می‌شوند.
- **پاکسازی اضطراری:** آیتم‌های پین‌شده را نگه می‌دارد؛ بقیه، کلیپ‌بورد سیستم، تاریخچهٔ `Win+V` و پشتیبان دیتابیس پاک می‌شوند. چیز حساسی را که باید با 🔥 پاک شود پین نکنید.
- **کلید گم‌شده:** اگر تاریخچه رمزگشایی نشود هشدار داده می‌شود و نسخهٔ `zeroclip.db.unreadable.bak` ساخته می‌شود.
- **بروزرسانی:** امضای minisign نصاب پیش از اجرا بررسی می‌شود.
- **محدودیت‌ها (صادقانه):** کلید اصلی و بافرهای رمزگشایی‌شده در طول استفاده در حافظه وجود دارند و همه‌ی کپی‌های موقت متن پاک (zeroize) **نمی‌شوند**. ZeroClip در برابر بدافزار هم‌سطح کاربر (همان حساب ویندوز) محافظت **نمی‌کند**.
- **آمادگی برای بازیابی:** کلید خصوصی امضای بروزرسانی (minisign) در دو Secret مخزن و یک پشتیبان آفلاین است؛ گم شدنش به معنی عدم امکان امضای بروزرسانی‌های آینده است (نه افشا).
- **وضعیت راستی‌آزمایی ۱.۷.۰:** کد توسط CI ویندوزی کامپایل و تست واحد می‌شود؛ اما رفتار زمان اجرا (کلیپ‌بورد، هوت‌کی، نصب‌کننده، بروزرسان) باید طبق [`docs/TESTING.md`](./docs/TESTING.md) دستی بررسی شود.
- **گزارش آسیب‌پذیری:** لطفاً به‌صورت خصوصی از طریق GitHub Security Advisories گزارش دهید.

## 🌐 English
- **Encryption at rest:** content, metadata (including bank-card data), thumbnails and full-size images are encrypted with **AES-256-GCM**, a fresh random 96-bit nonce per encryption from the OS CSPRNG, stored with the ciphertext.
- **Key management:** the 256-bit master key comes from the CSPRNG and lives only in **Windows Credential Manager** (`com.kourosh242.zeroclip`). It is created only if the credential does not exist and is never overwritten on transient errors. The key struct is zeroized on drop.
- **Content hashes:** de-duplication uses HMAC-SHA256 with a key derived from the master key (not a plain SHA-256 that could be brute-forced for short secrets).
- **Password managers:** `ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore` and `CanIncludeInClipboardHistory = 0` are honoured before any content is read; the exclusion list is matched against the clipboard owner.
- **Windows clipboard history:** OTP and card values written by ZeroClip are excluded from `Win+V` history and cloud sync.
- **Panic Wipe:** keeps pinned items; removes everything else, the system clipboard, the `Win+V` history and any database backup. Do not pin a secret that the wipe must remove.
- **Lost key:** if the history cannot be decrypted a warning is shown and a `zeroclip.db.unreadable.bak` copy is made.
- **Updates:** minisign signature verified against the embedded public key before the installer is executed; HTTPS GitHub release URLs only.
- **Secure deletion:** `PRAGMA secure_delete`, WAL checkpoint and `VACUUM` on wipe.
- **Known limitations:** the key and decrypted data exist in process memory while the app is running, and not every temporary copy of decrypted text is zeroized. ZeroClip does **not** defend against malware running as the same Windows user.
- **Update-signing key:** the minisign private key lives only in two repository secrets plus one offline backup. Losing it blocks signing future updates (it is not a disclosure).
- **Backups:** `.zcbackup` files use Argon2id and AES-256-GCM; their strength depends on the password. One-time codes are never exported.
- **v1.8.0 verification status:** CI on Windows compiles and unit-tests the code, but runtime behaviour (clipboard, hotkey, installer, updater) must be checked manually with [`docs/TESTING.md`](./docs/TESTING.md).
- **Reporting Vulnerabilities:** please report security issues privately via GitHub Security Advisories.
