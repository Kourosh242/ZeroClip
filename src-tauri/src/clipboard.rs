use crate::classifier::classify_text;
use crate::crypto::sha256_hex;
use crate::db::Database;
use crate::models::ContentCategory;
use arboard::Clipboard;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::Utc;
use image::{ImageBuffer, Rgba};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
fn get_foreground_process_name() -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::GetModuleBaseNameW;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let len = GetModuleBaseNameW(handle, std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32);
        CloseHandle(handle);
        if len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn get_foreground_process_name() -> Option<String> {
    None
}

pub fn start_clipboard_listener(
    app: AppHandle,
    db: Arc<Database>,
    incognito: Arc<AtomicBool>,
    last_internal_hash: Arc<Mutex<String>>,
) {
    std::thread::spawn(move || {
        let mut clipboard = match Clipboard::new() {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut last_hash = String::new();

        loop {
            std::thread::sleep(Duration::from_millis(250));

            if incognito.load(Ordering::Relaxed) {
                continue;
            }

            let settings = db.get_settings();
            if let Some(proc_name) = get_foreground_process_name() {
                if settings
                    .excluded_apps
                    .iter()
                    .any(|ex| ex.eq_ignore_ascii_case(&proc_name))
                {
                    continue;
                }
            }

            if let Ok(text) = clipboard.get_text() {
                if text.trim().is_empty() {
                    continue;
                }
                let hash = sha256_hex(&text);
                {
                    let mut internal = last_internal_hash.lock().unwrap_or_else(|e| e.into_inner());
                    if *internal == hash {
                        last_hash = hash.clone();
                        *internal = String::new();
                        continue;
                    }
                }
                if hash != last_hash {
                    last_hash = hash.clone();
                    let (category, metadata) = classify_text(&text);
                    let expires_at = if category == ContentCategory::SensitiveOtp && settings.auto_burn_enabled {
                        Some(Utc::now().timestamp() + settings.auto_burn_seconds)
                    } else {
                        None
                    };

                    if db
                        .upsert_item(
                            &text,
                            &hash,
                            &category,
                            metadata.as_deref(),
                            expires_at,
                            settings.max_history,
                        )
                        .is_ok()
                    {
                        let _ = app.emit("clipboard-updated", ());
                    }
                }
            } else if let Ok(img) = clipboard.get_image() {
                let width = img.width as u32;
                let height = img.height as u32;
                if let Some(buffer) =
                    ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, img.bytes.into_owned())
                {
                    let mut png_bytes: Vec<u8> = Vec::new();
                    let mut cursor = Cursor::new(&mut png_bytes);
                    if buffer
                        .write_to(&mut cursor, image::ImageFormat::Png)
                        .is_ok()
                    {
                        let data_uri = format!("data:image/png;base64,{}", BASE64.encode(&png_bytes));
                        let hash = sha256_hex(&data_uri);
                        if hash != last_hash {
                            last_hash = hash.clone();
                            let meta = serde_json::json!({ "width": width, "height": height }).to_string();
                            if db
                                .upsert_item(
                                    &data_uri,
                                    &hash,
                                    &ContentCategory::Image,
                                    Some(&meta),
                                    None,
                                    settings.max_history,
                                )
                                .is_ok()
                            {
                                let _ = app.emit("clipboard-updated", ());
                            }
                        }
                    }
                }
            }
        }
    });
}
