pub mod classifier;
pub mod clipboard;
pub mod crypto;
pub mod db;
pub mod models;
pub mod persian;
pub mod updater;

use arboard::Clipboard;
use crypto::sha256_hex;
use db::Database;
use models::{AppSettings, ClipboardItem};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

static LAST_SHORTCUT_TRIGGER_MS: AtomicU64 = AtomicU64::new(0);

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct AppState {
    pub db: Arc<Database>,
    pub incognito: Arc<AtomicBool>,
    pub last_internal_hash: Arc<Mutex<String>>,
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.center();
        let _ = win.show();
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        let _ = win.set_always_on_top(false);
        let _ = win.set_focus();
        let _ = app.emit("window-shown", ());
    }
}

fn toggle_spotlight_window(app: &AppHandle) {
    let now = current_epoch_ms();
    let last = LAST_SHORTCUT_TRIGGER_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 300 {
        return;
    }
    LAST_SHORTCUT_TRIGGER_MS.store(now, Ordering::Relaxed);

    if let Some(win) = app.get_webview_window("main") {
        let is_visible = win.is_visible().unwrap_or(false);
        let is_minimized = win.is_minimized().unwrap_or(false);
        let is_focused = win.is_focused().unwrap_or(false);

        if !is_visible || is_minimized || !is_focused {
            show_main_window(app);
        } else {
            let _ = win.hide();
        }
    }
}

#[cfg(windows)]
fn start_win32_hotkey_fallback(app: AppHandle) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
    };

    std::thread::spawn(move || {
        let mut was_pressed = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(50));
            unsafe {
                let alt_down = (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
                let v_down = (GetAsyncKeyState(0x56) as u16 & 0x8000) != 0;
                let ctrl_down = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
                let shift_down = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;

                let is_pressed = alt_down && v_down && !ctrl_down && !shift_down;
                if is_pressed && !was_pressed {
                    toggle_spotlight_window(&app);
                }
                was_pressed = is_pressed;
            }
        }
    });
}

#[cfg(not(windows))]
fn start_win32_hotkey_fallback(_app: AppHandle) {}

#[cfg(windows)]
fn simulate_ctrl_v() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL, VK_V,
    };

    std::thread::sleep(std::time::Duration::from_millis(80));
    unsafe {
        let make_key = |vk: u16, flags: u32| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let inputs = [
            make_key(VK_CONTROL, 0),
            make_key(VK_V, 0),
            make_key(VK_V, KEYEVENTF_KEYUP),
            make_key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

#[cfg(not(windows))]
fn simulate_ctrl_v() {}

#[tauri::command]
fn get_items(state: State<'_, AppState>, limit: Option<i64>) -> Result<Vec<ClipboardItem>, String> {
    state.db.get_items(limit.unwrap_or(200))
}

#[tauri::command]
fn toggle_pin(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    state.db.toggle_pin(id)
}

#[tauri::command]
fn delete_item(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    state.db.delete_item(id)
}

#[tauri::command]
fn clear_all(state: State<'_, AppState>) -> Result<(), String> {
    state.db.clear_all()
}

#[tauri::command]
fn panic_wipe(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.db.clear_all()?;
    if let Ok(mut cb) = Clipboard::new() {
        let _ = cb.clear();
    }
    let _ = app.emit("clipboard-updated", ());
    Ok(())
}

#[tauri::command]
fn paste_item(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
    auto_paste: Option<bool>,
) -> Result<(), String> {
    let hash = sha256_hex(&content);
    {
        let mut internal = state
            .last_internal_hash
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *internal = hash;
    }

    let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(content).map_err(|e| e.to_string())?;

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }

    if auto_paste.unwrap_or(true) {
        std::thread::spawn(|| {
            simulate_ctrl_v();
        });
    }
    Ok(())
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn close_main_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.db.get_settings()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    state.db.save_settings(&settings)
}

#[tauri::command]
fn update_shortcut(app: AppHandle, old_shortcut: String, new_shortcut: String) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister(old_shortcut.as_str());
    gs.register(new_shortcut.as_str())
        .map_err(|e| format!("Failed to register shortcut '{}': {}", new_shortcut, e))
}

#[tauri::command]
fn toggle_incognito(app: AppHandle, state: State<'_, AppState>) -> bool {
    let prev = state.incognito.fetch_xor(true, Ordering::Relaxed);
    let next = !prev;
    let _ = app.emit("incognito-changed", next);
    next
}

#[tauri::command]
fn get_incognito(state: State<'_, AppState>) -> bool {
    state.incognito.load(Ordering::Relaxed)
}

#[tauri::command]
fn transform_text(text: String, action: String) -> Result<String, String> {
    match action.as_str() {
        "to_en_digits" | "digits_to_en" => Ok(persian::to_english_digits(&text)),
        "to_fa_digits" | "digits_to_fa" => Ok(persian::to_persian_digits(&text)),
        "fix_persian" | "persian_clean" => Ok(persian::fix_persian_text(&text)),
        "fix_keyboard" | "fix_keyboard_layout" => Ok(persian::fix_keyboard_layout(&text)),
        "json_prettify" => persian::json_prettify(&text),
        "json_minify" => persian::json_minify(&text),
        "jwt_decode" => persian::decode_jwt(&text),
        "base64_encode" => Ok(persian::base64_encode(&text)),
        "base64_decode" => persian::base64_decode(&text),
        "sha256" => Ok(persian::hash_sha256(&text)),
        "md5" => Ok(persian::hash_md5(&text)),
        _ => Err(format!("Unknown transform action: {}", action)),
    }
}

#[tauri::command]
fn transform_clipboard_item(
    id: i64,
    action: String,
    state: State<'_, AppState>,
) -> Result<ClipboardItem, String> {
    let item = state.db.get_item_by_id(id)?;
    let transformed = transform_text(item.content, action)?;
    let new_hash = sha256_hex(&transformed);

    // Guard clipboard listener so it never creates a duplicate row
    {
        let mut internal = state
            .last_internal_hash
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *internal = new_hash.clone();
    }

    let updated = state
        .db
        .update_item_in_place(id, &transformed, &new_hash)?;

    if let Ok(mut cb) = Clipboard::new() {
        let _ = cb.set_text(transformed);
    }

    Ok(updated)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_spotlight_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app_data_dir: {}", e))?;
            let db = Arc::new(Database::init(app_data_dir)?);
            let incognito = Arc::new(AtomicBool::new(false));
            let last_internal_hash = Arc::new(Mutex::new(String::new()));

            // Register default global shortcut (Alt+V) + Win32 fallback
            let settings = db.get_settings();
            let _ = app.global_shortcut().register(settings.shortcut.as_str());
            start_win32_hotkey_fallback(app.handle().clone());

            // Build System Tray
            let show_i = MenuItem::with_id(app, "show", "Show ZeroClip (Alt+V)", true, None::<&str>)?;
            let incognito_i = MenuItem::with_id(app, "incognito", "Toggle Ghost Mode", true, None::<&str>)?;
            let clear_i = MenuItem::with_id(app, "clear", "Clear History", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit ZeroClip", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &incognito_i, &clear_i, &quit_i])?;

            let db_tray = Arc::clone(&db);
            let incog_tray = Arc::clone(&incognito);

            if let Some(tray_icon) = app.default_window_icon() {
                TrayIconBuilder::new()
                    .icon(tray_icon.clone())
                    .menu(&menu)
                    .on_menu_event(move |app, event| match event.id.as_ref() {
                        "show" => show_main_window(app),
                        "incognito" => {
                            let prev = incog_tray.fetch_xor(true, Ordering::Relaxed);
                            let _ = app.emit("incognito-changed", !prev);
                        }
                        "clear" => {
                            let _ = db_tray.clear_all();
                            let _ = app.emit("clipboard-updated", ());
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            toggle_spotlight_window(tray.app_handle());
                        }
                    })
                    .build(app)?;
            }

            clipboard::start_clipboard_listener(
                app.handle().clone(),
                Arc::clone(&db),
                Arc::clone(&incognito),
                Arc::clone(&last_internal_hash),
            );

            app.manage(AppState {
                db,
                incognito,
                last_internal_hash,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_items,
            toggle_pin,
            delete_item,
            clear_all,
            panic_wipe,
            paste_item,
            hide_window,
            close_main_window,
            get_settings,
            save_settings,
            update_shortcut,
            toggle_incognito,
            get_incognito,
            transform_text,
            transform_clipboard_item,
            updater::check_for_updates_smart,
            updater::download_and_install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
