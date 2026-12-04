pub mod classifier;
pub mod clipboard;
pub mod crypto;
pub mod db;
pub mod models;
pub mod persian;

use arboard::Clipboard;
use db::Database;
use models::{AppSettings, ClipboardItem};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct AppState {
    pub db: Arc<Database>,
    pub incognito: Arc<AtomicBool>,
}

fn toggle_spotlight_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.center();
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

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
fn paste_item(app: AppHandle, content: String, auto_paste: Option<bool>) -> Result<(), String> {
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
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.db.get_settings()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    state.db.save_settings(&settings)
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
        "to_en_digits" => Ok(persian::to_english_digits(&text)),
        "to_fa_digits" => Ok(persian::to_persian_digits(&text)),
        "fix_persian" => Ok(persian::fix_persian_text(&text)),
        "fix_keyboard" => Ok(persian::fix_keyboard_layout(&text)),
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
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
                    if event.state == ShortcutState::Pressed {
                        toggle_spotlight_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app_data_dir");
            let db = Arc::new(Database::init(app_data_dir).expect("Failed to initialize DB"));
            let incognito = Arc::new(AtomicBool::new(false));

            // Register default global shortcut (Alt+V)
            let settings = db.get_settings();
            let _ = app.global_shortcut().register(settings.shortcut.as_str());

            // Build System Tray
            let show_i = MenuItem::with_id(app, "show", "Show ZeroClip (Alt+V)", true, None::<&str>)?;
            let incognito_i = MenuItem::with_id(app, "incognito", "Toggle Ghost Mode", true, None::<&str>)?;
            let clear_i = MenuItem::with_id(app, "clear", "Clear History", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit ZeroClip", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &incognito_i, &clear_i, &quit_i])?;

            let db_tray = Arc::clone(&db);
            let incog_tray = Arc::clone(&incognito);

            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => toggle_spotlight_window(app),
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
                        ..
                    } = event
                    {
                        toggle_spotlight_window(tray.app_handle());
                    }
                })
                .build(app)?;

            clipboard::start_clipboard_listener(
                app.handle().clone(),
                Arc::clone(&db),
                Arc::clone(&incognito),
            );

            app.manage(AppState { db, incognito });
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
            get_settings,
            save_settings,
            toggle_incognito,
            get_incognito,
            transform_text
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
