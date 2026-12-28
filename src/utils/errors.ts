import i18n from "../i18n";

/** The raw text of anything a command can throw. */
export function errText(err: unknown): string {
  return typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
}

/** Back-end messages (English) and their Persian form. */
const FA: Record<string, string> = {
  "This is not a ZeroClip backup file": "این فایل، پشتیبان ZeroClip نیست",
  "The backup file is damaged": "فایل پشتیبان آسیب دیده است",
  "This backup was made by a newer ZeroClip": "این پشتیبان با نسخهٔ جدیدتر ZeroClip ساخته شده است",
  "Wrong password, or the backup file is damaged": "رمز اشتباه است یا فایل پشتیبان آسیب دیده",
  "The backup file is too large": "فایل پشتیبان بیش از حد بزرگ است",
  "The backup would be too large to restore. Try exporting pinned items only":
    "پشتیبان آن‌قدر بزرگ می‌شود که قابل بازیابی نیست؛ فقط موارد سنجاق‌شده را امتحان کنید",
  "The password needs at least 8 characters": "رمز باید حداقل ۸ نویسه باشد",
  "There is nothing to export": "چیزی برای خروجی گرفتن وجود ندارد",
  "Backups are only supported on Windows": "پشتیبان‌گیری فقط در ویندوز پشتیبانی می‌شود",
  "Cannot write the file": "نوشتن فایل ممکن نشد",
  "Cannot read the file": "خواندن فایل ممکن نشد",
  "Cannot open the file dialog": "پنجرهٔ انتخاب فایل باز نشد",
  "The file dialog closed unexpectedly": "پنجرهٔ انتخاب فایل ناگهان بسته شد",
  "The file dialog failed": "پنجرهٔ انتخاب فایل با خطا روبه‌رو شد",
  "Key derivation failed": "ساخت کلید رمزنگاری ناموفق بود",
  "Pasting files is only supported on Windows": "چسباندن فایل فقط در ویندوز پشتیبانی می‌شود",
  "No files to paste": "فایلی برای چسباندن نیست",
  "GlobalAlloc failed": "حافظهٔ کافی برای کلیپ‌بورد گرفته نشد",
  "GlobalLock failed": "دسترسی به حافظهٔ کلیپ‌بورد ممکن نشد",
  "Could not open the clipboard": "کلیپ‌بورد باز نشد",
  "SetClipboardData(CF_HDROP) failed": "قرار دادن فایل‌ها در کلیپ‌بورد ناموفق بود",
  "Clipboard error": "خطای کلیپ‌بورد",
  "Cannot clear the clipboard": "پاک کردن کلیپ‌بورد ممکن نشد",
  "Failed to set text": "قرار دادن متن در کلیپ‌بورد ناموفق بود",
  "Failed to set image": "قرار دادن تصویر در کلیپ‌بورد ناموفق بود",
  "Cannot return to the previous window": "بازگشت به پنجرهٔ قبلی ممکن نشد",
  "Images and files cannot be edited": "تصویر و فایل قابل ویرایش نیستند",
  "The text is empty": "متن خالی است",
  "The text is too large": "متن بیش از حد بزرگ است",
  "Opening links is only supported on Windows": "باز کردن پیوند فقط در ویندوز پشتیبانی می‌شود",
  "Only http and https links can be opened": "فقط پیوندهای http و https باز می‌شوند",
  "Unknown link": "پیوند ناشناخته",
  "Windows could not open the link": "ویندوز نتوانست پیوند را باز کند",
  "This item is not an image": "این مورد تصویر نیست",
  "No Pictures/Downloads folder": "پوشهٔ Pictures یا Downloads پیدا نشد",
  "Cannot create folder": "ساخت پوشه ممکن نشد",
  "Cannot save image": "ذخیرهٔ تصویر ممکن نشد",
  "Cannot register": "ثبت میانبر ممکن نشد",
  "Unknown transform action": "عملیات متنی ناشناخته",
  "Text actions are not available for images and files":
    "عملیات متنی برای تصویر و فایل در دسترس نیست",
  "The result is too large": "نتیجه بیش از حد بزرگ است",
  "The result is empty": "نتیجه خالی است",
  "This text is not a whole number": "این متن یک عدد صحیح نیست",
  "The number is too large": "عدد بیش از حد بزرگ است",
  "Invalid number": "عدد نامعتبر",
  "Invalid JSON": "JSON نامعتبر",
  "JSON is nested too deeply": "تودرتویی JSON بیش از حد است",
  "Invalid JWT format": "قالب JWT نامعتبر است",
  "Base64 decode error": "رمزگشایی Base64 ناموفق بود",
  "UTF-8 error": "نتیجه متن معتبر نیست",
  "Updater unavailable": "به‌روزرسان در دسترس نیست",
  "Update check failed": "بررسی به‌روزرسانی ناموفق بود",
  "Update rejected: download URL is not an official release URL":
    "به‌روزرسانی رد شد: نشانی دانلود رسمی نیست",
  "No newer version is available": "نسخهٔ جدیدتری موجود نیست",
  "Update aborted (download or signature verification failed)":
    "به‌روزرسانی متوقف شد (دانلود یا تأیید امضا ناموفق بود)",
  "Migration failed and was rolled back": "مهاجرت داده ناموفق بود و برگردانده شد",
  "An update is already being downloaded": "یک به‌روزرسانی هم‌اکنون در حال دانلود است",
  "The history cannot hold that many items, nothing was imported":
    "تاریخچه گنجایش این تعداد را ندارد و چیزی وارد نشد",
  "Cannot delete the history backup": "حذف نسخهٔ پشتیبان تاریخچه ممکن نشد",
  "Item not found": "مورد پیدا نشد",
  "Image data not found": "دادهٔ تصویر پیدا نشد",
  "Decryption error": "رمزگشایی ناموفق بود",
  "Encryption error": "رمزنگاری ناموفق بود",
  "Upsert error": "ذخیره در تاریخچه ناموفق بود",
};

// Longest first, so "Cannot open the file dialog" wins over a shorter prefix.
const KEYS = Object.keys(FA).sort((a, b) => b.length - a.length);

/** What the user is shown: translated in Persian, with any technical detail kept. */
export function errorMessage(err: unknown): string {
  const text = errText(err);
  if (i18n.language !== "fa") return text;
  const key = KEYS.find((k) => text === k || text.startsWith(k + ":") || text.startsWith(k + " "));
  if (key) return FA[key] + text.slice(key.length);
  // Database, image or OS errors: a Persian lead, the detail for the bug report.
  return `خطای داخلی (${text})`;
}
