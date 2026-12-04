# 🔒 Security Policy / سیاست امنیتی ZeroClip

## 🇮🇷 فارسی
امنیت داده‌های کلیپ‌بورد شما در **ZeroClip** اولویت اول ماست:
- **رمزنگاری در حالت سکون (Encryption at Rest):** تمام آیتم‌های ذخیره‌شده در دیتابیس SQLite با الگوریتم **AES-256-GCM** و Nonce تصادفی ۹۶ بیتی رمزنگاری می‌شوند.
- **مدیریت کلید سخت‌افزاری/سیستمی:** کلید اصلی ۲۵۶ بیتی با CSPRNG تولید شده و در **Windows Credential Manager** ذخیره می‌شود.
- **پاکسازی حافظه:** کلیدها و رشته‌های حساس بلافاصله پس از استفاده با `zeroize` از حافظه رم پاک می‌شوند.
- **گزارش آسیب‌پذیری:** لطفاً آسیب‌پذیری‌های امنیتی را به‌صورت خصوصی از طریق GitHub Security Advisories گزارش دهید.

## 🌐 English
ZeroClip treats your clipboard data with vault-grade security:
- **Encryption at Rest:** All clipboard items in SQLite are encrypted using **AES-256-GCM** with random 96-bit nonces.
- **Key Management:** The 256-bit master key is generated via CSPRNG and stored in **Windows Credential Manager** (`com.kourosh242.zeroclip`).
- **Memory Hygiene:** Sensitive keys and decrypted buffers are wiped from RAM using `zeroize`.
- **Reporting Vulnerabilities:** Please report security issues privately via GitHub Security Advisories.
