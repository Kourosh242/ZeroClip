//! Clipboard monitor.
//!
//! Change detection uses `GetClipboardSequenceNumber()` (a cheap integer) instead of
//! reading and re-encoding the clipboard every 250 ms. Before any content is read the
//! clipboard is checked for the "do not record" formats used by password managers, and
//! the *owner* of the clipboard (the app that copied) is checked against the
//! user-editable exclusion list. Skipped content is never read into memory.

use crate::db::Database;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::AppHandle;

static OWN_WRITE: Mutex<()> = Mutex::new(());

/// Held by ZeroClip while it writes the clipboard and records the sequence number
/// to skip. The monitor waits for it, so it never sees a half-recorded write.
pub fn own_write_lock() -> MutexGuard<'static, ()> {
    OWN_WRITE.lock().unwrap_or_else(|e| e.into_inner())
}

static CAPTURE: Mutex<()> = Mutex::new(());

/// Held by the monitor from the moment it looks at a new clipboard until the item
/// is stored. A wipe takes it too, so a copy that is still being processed cannot
/// reappear in the history afterwards. Take it before `own_write_lock`, and never
/// on the UI thread: a large image keeps it busy for a while.
pub fn capture_lock() -> MutexGuard<'static, ()> {
    CAPTURE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(windows)]
pub fn start_clipboard_listener(
    app: AppHandle,
    db: Arc<Database>,
    incognito: Arc<AtomicBool>,
    skip_seq: Arc<AtomicU32>,
    paste_target: Arc<AtomicIsize>,
) {
    std::thread::spawn(move || run(app, db, incognito, skip_seq, paste_target));
}

#[cfg(not(windows))]
pub fn start_clipboard_listener(
    _app: AppHandle,
    _db: Arc<Database>,
    _incognito: Arc<AtomicBool>,
    _skip_seq: Arc<AtomicU32>,
    _paste_target: Arc<AtomicIsize>,
) {
}

#[cfg(windows)]
enum Captured {
    Stored,
    Nothing,
    /// The clipboard holds data that is too large to process: do not re-read it.
    TooLarge,
    /// The clipboard changed while it was read; the next round checks it again.
    Superseded,
}

#[cfg(windows)]
fn run(
    app: AppHandle,
    db: Arc<Database>,
    incognito: Arc<AtomicBool>,
    skip_seq: Arc<AtomicU32>,
    paste_target: Arc<AtomicIsize>,
) {
    use crate::winclip;
    use arboard::Clipboard;
    use std::sync::atomic::Ordering;
    use std::time::Duration;
    use tauri::{Emitter, Manager};

    let mut clipboard: Option<Clipboard> = None;
    // Whatever is on the clipboard when ZeroClip starts is not recorded.
    let mut last_seq = winclip::sequence_number();
    let mut retry_seq = 0u32;
    let mut retries = 0u8;

    loop {
        std::thread::sleep(Duration::from_millis(250));
        winclip::track_paste_target(&paste_target);

        if winclip::sequence_number() == last_seq {
            continue;
        }
        let _capture = capture_lock();
        // Wait for a write of our own to finish. The number and the one to skip
        // are read under the same lock, so our own write is never half seen.
        let (seq, own_write) = {
            let _own = own_write_lock();
            let seq = winclip::sequence_number();
            (seq, seq == skip_seq.load(Ordering::Relaxed))
        };
        // Advance first: content that is skipped (Ghost mode, excluded app, password
        // manager, our own paste) must never be picked up later.
        last_seq = seq;

        if own_write {
            continue;
        }
        if incognito.load(Ordering::Relaxed) {
            continue;
        }
        if winclip::clipboard_excluded_by_format() {
            continue;
        }
        let settings = db.get_settings();
        if let Some(owner) = winclip::clipboard_owner_process_name() {
            if crate::rules::is_excluded_app(&owner, &settings.excluded_apps) {
                continue;
            }
        }

        if clipboard.is_none() {
            clipboard = Clipboard::new().ok();
        }
        let cb = match clipboard.as_mut() {
            Some(c) => c,
            None => continue,
        };

        match capture(cb, &db, &settings, seq) {
            Captured::Stored => {
                retries = 0;
                let visible = app
                    .get_webview_window("main")
                    .and_then(|w| w.is_visible().ok())
                    .unwrap_or(false);
                if visible {
                    let _ = app.emit("clipboard-updated", ());
                }
            }
            Captured::Superseded => {}
            Captured::TooLarge => {
                // The data is there, it is simply too big to process. Re-reading it
                // (up to three more times, which is what a generic retry would do)
                // would copy the same tens of megabytes again for nothing.
                retries = 1;
            }
            Captured::Nothing => {
                // The source app may still be filling the clipboard: retry once.
                // Every retry copies the clipboard again, and a 96 MB bitmap is the
                // worst case on a low-RAM machine, so this is kept small.
                if seq != retry_seq {
                    retry_seq = seq;
                    retries = 0;
                }
                if retries < 1 {
                    retries += 1;
                    last_seq = seq.wrapping_sub(1);
                }
            }
        }
    }
}

#[cfg(windows)]
fn capture(
    cb: &mut arboard::Clipboard,
    db: &Database,
    settings: &crate::models::AppSettings,
    seq: u32,
) -> Captured {
    use crate::classifier::classify_text;
    use crate::images;
    use crate::models::ContentCategory;
    use crate::winclip;
    use chrono::Utc;

    // The privacy checks were made for clipboard number `seq`. Whatever was read
    // after it changed may be a password that must not be recorded.
    let changed = || winclip::sequence_number() != seq;

    // 1. Files copied in Explorer (CF_HDROP). Windows also puts a thumbnail and
    //    the file name on the clipboard for an image file; the user chose "image
    //    wins", so the file list is only captured when there is no bitmap.
    let file_list = winclip::read_file_list();

    // 2. Text. The size is checked in place first, so an enormous clipboard is
    //    never copied into this process.
    if winclip::text_too_large(crate::rules::MAX_TEXT_BYTES) {
        return Captured::TooLarge;
    }
    if let Ok(text) = cb.get_text() {
        if changed() {
            return Captured::Superseded;
        }
        if text.len() > crate::rules::MAX_TEXT_BYTES {
            return Captured::TooLarge;
        }
        if !text.trim().is_empty() {
            let (category, metadata) = classify_text(&text);
            let expires_at = if settings.auto_burn_enabled && category == ContentCategory::SensitiveOtp {
                Some(Utc::now().timestamp() + settings.auto_burn_seconds)
            } else {
                None
            };
            return match db.upsert_item(
                &text,
                &category,
                metadata.as_deref(),
                expires_at,
                settings.max_history,
            ) {
                Ok(()) => Captured::Stored,
                Err(_) => Captured::Nothing,
            };
        }
    }

    // 3. Image: hash the raw pixels first, only encode when the image is new.
    if winclip::image_too_large(images::MAX_RAW_BYTES) {
        return Captured::TooLarge;
    }
    if let Ok(img) = cb.get_image() {
        if changed() {
            return Captured::Superseded;
        }
        let (w, h) = (img.width as u32, img.height as u32);
        let mut raw = img.bytes.into_owned();
        if raw.len() > images::MAX_RAW_BYTES {
            return Captured::TooLarge;
        }
        images::fix_zero_alpha(&mut raw);
        let hash = db.image_hash(w, h, &raw);
        if db.touch_hash(&hash) {
            return Captured::Stored;
        }
        let result = match images::process_rgba(w, h, raw) {
            Ok(p) => {
                let meta = serde_json::json!({ "width": w, "height": h }).to_string();
                match db.insert_image(&hash, &p.thumb_data_uri, &meta, &p.png, settings.max_history) {
                    Ok(()) => Captured::Stored,
                    Err(_) => Captured::Nothing,
                }
            }
            Err(_) => Captured::Nothing,
        };
        // All pixel buffers are dropped here; give the pages back to Windows.
        winclip::trim_working_set();
        return result;
    }

    // 4. Files (only reached when the clipboard holds no readable bitmap).
    if let Some(files) = file_list {
        if changed() {
            return Captured::Superseded;
        }
        let joined = files.join("\n");
        let meta = serde_json::json!({ "count": files.len() }).to_string();
        return match db.upsert_item(
            &joined,
            &ContentCategory::Files,
            Some(&meta),
            None,
            settings.max_history,
        ) {
            Ok(()) => Captured::Stored,
            Err(_) => Captured::Nothing,
        };
    }

    Captured::Nothing
}
