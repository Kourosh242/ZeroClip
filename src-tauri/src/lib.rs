pub mod backup;
pub mod classifier;
pub mod clipboard;
pub mod crypto;
pub mod db;
pub mod images;
pub mod models;
pub mod persian;
pub mod rules;
pub mod textops;
pub mod updater;
#[cfg(windows)]
pub mod winclip;
#[cfg(windows)]
mod webview_ctl;
#[cfg(windows)]
mod winshell;

use arboard::{Clipboard, ImageData};
use db::Database;
use models::{AppSettings, ClipboardItem, ContentCategory};
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

static LAST_SHORTCUT_TRIGGER_MS: AtomicU64 = AtomicU64::new(0);
static LAST_BLUR_MS: AtomicU64 = AtomicU64::new(0);
/// Error text the UI turns into a confirmation dialog.
const DANGEROUS_COMMAND: &str = "dangerous-command";

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct AppState {
    pub db: Arc<Database>,
    pub incognito: Arc<AtomicBool>,
    /// Clipboard sequence number produced by ZeroClip's own writes (never re-captured).
    pub skip_seq: Arc<AtomicU32>,
    /// Set when the global shortcut could not be registered (e.g. taken by another app).
    pub shortcut_error: Mutex<Option<String>>,
    /// Window that had focus before ZeroClip was shown: the paste target.
    pub paste_target: Arc<AtomicIsize>,
}

/// Tray menu entries, kept so their labels can follow the language setting.
struct TrayItems {
    show: MenuItem<tauri::Wry>,
    incognito: CheckMenuItem<tauri::Wry>,
    clear: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

/// Labels for: show, ghost mode, clear history, quit.
fn tray_labels(language: &str) -> [&'static str; 4] {
    if language == "fa" {
        [
            "نمایش ZeroClip",
            "حالت روح",
            "پاک‌کردن تاریخچه",
            "خروج از ZeroClip",
        ]
    } else {
        [
            "Show ZeroClip",
            "Ghost Mode",
            "Clear History",
            "Quit ZeroClip",
        ]
    }
}

const TRAY_ID: &str = "main-tray";

/// Grey, half-transparent copy of the app icon: what the tray shows in ghost mode.
fn ghost_icon(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4)
        .flat_map(|p| {
            let grey =
                ((u32::from(p[0]) * 30 + u32::from(p[1]) * 59 + u32::from(p[2]) * 11) / 100) as u8;
            [grey, grey, grey, (u16::from(p[3]) * 3 / 5) as u8]
        })
        .collect()
}

/// Keeps the tray's check mark, icon and tooltip in step with ghost mode.
fn show_ghost_state(app: &AppHandle, on: bool, language: &str) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.incognito.set_checked(on);
    }
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Some(icon) = app.default_window_icon() {
        let icon = if on {
            Image::new_owned(ghost_icon(icon.rgba()), icon.width(), icon.height())
        } else {
            icon.clone().to_owned()
        };
        let _ = tray.set_icon(Some(icon));
    }
    let tooltip = match (on, language) {
        (false, _) => "ZeroClip",
        (true, "fa") => "ZeroClip — حالت روح روشن است",
        (true, _) => "ZeroClip — Ghost Mode is on",
    };
    let _ = tray.set_tooltip(Some(tooltip));
}

// ------------------------------------------------------------------ platform shims

#[cfg(windows)]
fn clipboard_seq() -> u32 {
    winclip::sequence_number()
}
#[cfg(not(windows))]
fn clipboard_seq() -> u32 {
    0
}

/// Remembers the window that should receive Ctrl+V after an item is picked.
/// The clipboard monitor calls the same function four times a second, so opening
/// ZeroClip from the tray still knows which app was in use just before.
#[cfg(windows)]
fn remember_paste_target(slot: &AtomicIsize) {
    winclip::track_paste_target(slot);
}
#[cfg(not(windows))]
fn remember_paste_target(_slot: &AtomicIsize) {}

#[cfg(windows)]
fn restore_focus_and_wait(hwnd: isize, timeout_ms: u64) -> bool {
    if hwnd == 0 {
        return false;
    }
    let _ = winclip::focus_window(hwnd);
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    while std::time::Instant::now() < deadline {
        if winclip::is_foreground(hwnd) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    winclip::is_foreground(hwnd)
}
#[cfg(not(windows))]
fn restore_focus_and_wait(_hwnd: isize, _timeout_ms: u64) -> bool {
    false
}

/// Hands the foreground back to `hwnd` right before ZeroClip hides.
#[cfg(windows)]
fn hand_focus_back(hwnd: isize) -> bool {
    winclip::focus_window(hwnd)
}
#[cfg(not(windows))]
fn hand_focus_back(_hwnd: isize) -> bool {
    false
}

#[cfg(windows)]
fn set_files(paths: &[String]) -> Result<(), String> {
    winclip::set_file_list(paths)
}
#[cfg(not(windows))]
fn set_files(_paths: &[String]) -> Result<(), String> {
    Err("Pasting files is only supported on Windows".to_string())
}

#[cfg(windows)]
fn set_webview_background(app: &AppHandle, background: bool) {
    webview_ctl::set_background(app, background);
}
#[cfg(not(windows))]
fn set_webview_background(_app: &AppHandle, _background: bool) {}

fn trim_memory_soon() {
    #[cfg(windows)]
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(600));
        winclip::trim_process_tree();
    });
}

#[cfg(windows)]
fn fatal_error_box(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text: Vec<u16> = format!("ZeroClip could not start:\n\n{}", msg)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = "ZeroClip".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}
#[cfg(not(windows))]
fn fatal_error_box(_msg: &str) {}

// ------------------------------------------------------------------ window handling

fn show_main_window(app: &AppHandle) {
    // Remember who had focus: after the user picks an item, Ctrl+V must go there,
    // not to whatever Windows happens to activate.
    if let Some(state) = app.try_state::<AppState>() {
        remember_paste_target(&state.paste_target);
    }
    if let Some(win) = app.get_webview_window("main") {
        // The WebView must be visible/active again BEFORE the window is shown.
        set_webview_background(app, false);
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

/// Single place that hides the window: tells React to drop heavy UI state, puts the
/// WebView into its low-memory mode and trims the working set of ZeroClip + WebView2.
fn hide_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    let _ = app.emit("window-hidden", ());
    set_webview_background(app, true);
    trim_memory_soon();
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
            hide_main_window(app);
        }
    }
}

/// Tray icon click: clicking it blurs the window first, so this cannot use the
/// same "is it focused?" test as the hotkey.
fn toggle_from_tray(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let hide = rules::should_hide_on_tray_click(
        win.is_visible().unwrap_or(false),
        win.is_minimized().unwrap_or(false),
        win.is_focused().unwrap_or(false),
        current_epoch_ms().saturating_sub(LAST_BLUR_MS.load(Ordering::Relaxed)),
    );
    if hide {
        hide_main_window(app);
    } else {
        show_main_window(app);
    }
}

#[cfg(windows)]
fn simulate_ctrl_v() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
    };

    std::thread::sleep(std::time::Duration::from_millis(80));
    // A key the user still holds would turn Ctrl+V into another shortcut. If it
    // is not let go in time, the item simply stays on the clipboard.
    let modifier_held = || {
        [VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .into_iter()
            // The high bit (a negative value) means "down now".
            .any(|key| unsafe { GetAsyncKeyState(key.into()) } < 0)
    };
    for _ in 0..100 {
        if !modifier_held() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    if modifier_held() {
        return;
    }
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

// ------------------------------------------------------------------ clipboard writes

/// Puts text on the clipboard. Secrets are kept out of Windows clipboard history
/// (Win+V) and cloud sync.
fn set_clipboard_text(cb: &mut Clipboard, text: String, sensitive: bool) -> Result<(), String> {
    #[cfg(windows)]
    let result = {
        use arboard::SetExtWindows;
        if sensitive {
            cb.set().exclude_from_history().exclude_from_cloud().text(text)
        } else {
            cb.set_text(text)
        }
    };
    #[cfg(not(windows))]
    let result = {
        let _ = sensitive;
        cb.set_text(text)
    };
    result.map_err(|e| format!("Failed to set text: {}", e))
}

fn is_sensitive(category: &ContentCategory) -> bool {
    matches!(
        category,
        ContentCategory::SensitiveOtp | ContentCategory::BankCard
    )
}

/// Also true for text derived from a secret (converted or edited).
fn is_item_sensitive(item: &ClipboardItem) -> bool {
    is_sensitive(&item.category)
        || item.expires_at.is_some()
        || models::metadata_is_sensitive(item.metadata.as_deref())
        || models::metadata_is_jwt(item.metadata.as_deref())
}

/// Writes an item to the Windows clipboard in its *native* format (text, image bitmap,
/// or file list) and remembers the resulting sequence number so the monitor ignores it.
fn write_item_to_clipboard(
    state: &AppState,
    item: &ClipboardItem,
    variant: Option<&str>,
) -> Result<(), String> {
    // Each arm takes the lock only around the write (decoding stays outside it).
    match item.category {
        ContentCategory::Image => {
            let png = state.db.get_image_png(item.id)?;
            let (w, h, rgba) = images::decode_png(&png)?;
            drop(png);
            let _own = clipboard::own_write_lock();
            let mut cb = Clipboard::new().map_err(|e| format!("Clipboard error: {}", e))?;
            cb.set_image(ImageData {
                width: w as usize,
                height: h as usize,
                bytes: Cow::Owned(rgba),
            })
            .map_err(|e| format!("Failed to set image: {}", e))?;
            state.skip_seq.store(clipboard_seq(), Ordering::Relaxed);
        }
        ContentCategory::Files => {
            let paths: Vec<String> = item
                .content
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            let _own = clipboard::own_write_lock();
            set_files(&paths)?;
            state.skip_seq.store(clipboard_seq(), Ordering::Relaxed);
        }
        _ => {
            // Decided from the content itself, not from stored metadata: the short
            // card form is only used when the whole text is a card / Sheba number.
            let text = match classifier::detect_bank_card(&item.content) {
                Some(bank) if item.category == ContentCategory::BankCard => {
                    if variant == Some("formatted_card") {
                        bank.formatted_card
                    } else {
                        bank.raw_card
                    }
                }
                _ => item.content.clone(),
            };
            let _own = clipboard::own_write_lock();
            let mut cb = Clipboard::new().map_err(|e| format!("Clipboard error: {}", e))?;
            set_clipboard_text(&mut cb, text, is_item_sensitive(item))?;
            state.skip_seq.store(clipboard_seq(), Ordering::Relaxed);
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ commands

// `(async)`: decrypting a large history must not freeze the UI thread.
#[tauri::command(async)]
fn get_items(
    state: State<'_, AppState>,
    limit: Option<usize>,
    query: Option<String>,
    filter: Option<String>,
    include_id: Option<i64>,
) -> Result<Vec<ClipboardItem>, String> {
    state.db.get_items_including(
        limit.unwrap_or(200).clamp(1, rules::MAX_LIST_ITEMS),
        query.as_deref(),
        filter.as_deref(),
        include_id,
    )
}

#[tauri::command]
fn toggle_pin(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    state.db.toggle_pin(id)
}

#[tauri::command]
fn delete_item(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    state.db.delete_item(id)
}

/// Brings back the most recently deleted item (within 30 seconds).
#[tauri::command]
fn undo_delete(state: State<'_, AppState>) -> Result<Option<i64>, String> {
    state.db.restore_deleted()
}

#[tauri::command]
fn get_trash_status(state: State<'_, AppState>) -> db::TrashStatus {
    state.db.trash_status()
}

#[tauri::command(async)]
fn clear_unpinned(state: State<'_, AppState>) -> Result<(), String> {
    let _capture = clipboard::capture_lock();
    state.db.clear_unpinned()
}

/// Removes every unpinned item, the system clipboard and the Win+V history.
/// Pinned items are kept.
#[tauri::command(async)]
fn panic_wipe(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let _capture = clipboard::capture_lock();
    // Every step runs even when an earlier one fails: a locked database must not
    // leave the secret on the clipboard.
    let history = state.db.clear_unpinned().map(|_| ());
    let backup = state.db.remove_backup();
    let system = {
        let _own = clipboard::own_write_lock();
        let cleared = Clipboard::new()
            .and_then(|mut cb| cb.clear())
            .map_err(|e| format!("Cannot clear the clipboard: {e}"));
        // The Win+V call belongs on the UI thread, where it has always run.
        #[cfg(windows)]
        let _ = app.run_on_main_thread(|| {
            winclip::clear_history();
        });
        state.skip_seq.store(clipboard_seq(), Ordering::Relaxed);
        cleared
    };
    trim_memory_soon();
    history.and(backup).and(system)
}

/// None when the history is readable. Otherwise it could not be decrypted with
/// the current key, and the value says whether a backup of it was written.
#[tauri::command]
fn get_history_unreadable(state: State<'_, AppState>) -> Option<bool> {
    state
        .db
        .history_unreadable()
        .then(|| state.db.unreadable_backed_up())
}

/// The parts of an item that triggered the dangerous-command confirmation.
#[tauri::command(async)]
fn get_danger_excerpt(state: State<'_, AppState>, id: i64) -> Result<String, String> {
    let item = state.db.get_item_by_id(id)?;
    Ok(textops::dangerous_excerpt(&item.content))
}

/// Pastes by id: Rust reads and decrypts the item itself, so full-size data never
/// travels through the WebView. `variant` selects "raw_card" / "formatted_card" for banks.
#[tauri::command(async)]
fn paste_item_by_id(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    auto_paste: Option<bool>,
    variant: Option<String>,
    confirmed: Option<bool>,
) -> Result<(), String> {
    let item = state.db.get_item_by_id(id)?;
    // Checked here, on the full text, so no path in the UI can skip it.
    if item.is_dangerous && !confirmed.unwrap_or(false) {
        return Err(DANGEROUS_COMMAND.to_string());
    }
    write_item_to_clipboard(&state, &item, variant.as_deref())?;
    drop(item);
    state.db.touch(id);
    let target = state.paste_target.load(Ordering::Relaxed);

    // Reading, decoding and writing the clipboard happened on a worker thread;
    // focus and window changes go back to the UI thread.
    let ui = app.clone();
    app.run_on_main_thread(move || {
        // Order matters: Windows only lets the *current* foreground process hand
        // focus away (SetForegroundWindow rules), so focus is handed back BEFORE
        // ZeroClip is hidden - but without blocking the UI thread while waiting.
        let auto = auto_paste.unwrap_or(true) && target != 0;
        if auto {
            hand_focus_back(target);
        }
        hide_main_window(&ui);

        if auto {
            // Ctrl+V is sent only once the target really owns the foreground. If
            // it never does, the item stays on the clipboard and nothing is typed
            // into some other window.
            std::thread::spawn(move || {
                if restore_focus_and_wait(target, 500) {
                    simulate_ctrl_v();
                }
            });
        }
    })
    .map_err(|e| format!("Cannot return to the previous window: {e}"))
}

/// Full text of an item: the list only carries a preview of long texts.
#[tauri::command(async)]
fn get_item_text(state: State<'_, AppState>, id: i64) -> Result<String, String> {
    let item = state.db.get_item_by_id(id)?;
    if matches!(
        item.category,
        ContentCategory::Image | ContentCategory::Files
    ) {
        return Err("Images and files cannot be edited".to_string());
    }
    Ok(item.content)
}

/// Stores edited text as a new item (the original stays) and returns its id.
#[tauri::command(async)]
fn save_edited_item(state: State<'_, AppState>, id: i64, text: String) -> Result<i64, String> {
    let original = state.db.get_item_by_id(id)?;
    if matches!(
        original.category,
        ContentCategory::Image | ContentCategory::Files
    ) {
        return Err("Images and files cannot be edited".to_string());
    }
    if text.trim().is_empty() {
        return Err("The text is empty".to_string());
    }
    if text.len() > rules::MAX_TEXT_BYTES {
        return Err("The text is too large".to_string());
    }
    let (category, metadata) = classifier::classify_text(&text);
    let (item, _) = state
        .db
        .add_transformed(&original, &text, &category, metadata.as_deref())?;
    Ok(item.id)
}

// ------------------------------------------------------------------ links

const REPOSITORY_URL: &str = "https://github.com/Kourosh242/ZeroClip";
const AUTHOR_URL: &str = "https://github.com/Kourosh242";

#[cfg(windows)]
fn open_in_browser(url: &str) -> Result<(), String> {
    winshell::open_url(url)
}
#[cfg(not(windows))]
fn open_in_browser(_url: &str) -> Result<(), String> {
    Err("Opening links is only supported on Windows".to_string())
}

/// Opens a copied link. Only http(s) is ever launched.
#[tauri::command]
fn open_link(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let item = state.db.get_item_by_id(id)?;
    let url = textops::safe_web_url(&item.content)
        .ok_or_else(|| "Only http and https links can be opened".to_string())?;
    open_in_browser(&url)?;
    hide_main_window(&app);
    Ok(())
}

/// The two fixed links of the About section. The WebView cannot pass its own URL.
#[tauri::command]
fn open_project_link(app: AppHandle, target: String) -> Result<(), String> {
    let url = match target.as_str() {
        "source" => REPOSITORY_URL,
        "author" => AUTHOR_URL,
        _ => return Err("Unknown link".to_string()),
    };
    open_in_browser(url)?;
    hide_main_window(&app);
    Ok(())
}

// ------------------------------------------------------------------ backup

/// Runs the file dialog on the UI thread and waits for it on the worker thread.
#[cfg(windows)]
fn pick_backup_path(app: &AppHandle, save: bool) -> Result<Option<std::path::PathBuf>, String> {
    let owner = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(winshell::backup_file_dialog(owner, save));
    })
    .map_err(|e| format!("Cannot open the file dialog: {e}"))?;
    rx.recv()
        .map_err(|_| "The file dialog closed unexpectedly".to_string())?
}
#[cfg(not(windows))]
fn pick_backup_path(_app: &AppHandle, _save: bool) -> Result<Option<std::path::PathBuf>, String> {
    Err("Backups are only supported on Windows".to_string())
}

#[derive(serde::Serialize)]
pub struct ExportResult {
    /// Codes and passwords, which are never written to a file.
    left_out: i64,
    path: String,
    count: usize,
}

/// Returns None when the dialog was cancelled.
#[tauri::command(async)]
fn export_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
    pinned_only: bool,
) -> Result<Option<ExportResult>, String> {
    let password = zeroize::Zeroizing::new(password);
    backup::check_password(&password)?;
    let Some(path) = pick_backup_path(&app, true)? else {
        return Ok(None);
    };
    let items = state.db.export_items(pinned_only)?;
    let count = items.len();
    if count == 0 {
        return Err("There is nothing to export".to_string());
    }
    let data = backup::seal(&password, items)?;
    backup::write_file(&path, &data).map_err(|e| format!("Cannot write the file: {e}"))?;
    Ok(Some(ExportResult {
        path: path.to_string_lossy().to_string(),
        count,
        left_out: state.db.count_never_exported(pinned_only)?,
    }))
}

/// Returns None when the dialog was cancelled.
#[tauri::command(async)]
fn import_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> Result<Option<db::ImportSummary>, String> {
    let password = zeroize::Zeroizing::new(password);
    let Some(path) = pick_backup_path(&app, false)? else {
        return Ok(None);
    };
    let size = std::fs::metadata(&path)
        .map_err(|e| format!("Cannot read the file: {e}"))?
        .len();
    if size > backup::MAX_FILE_BYTES {
        return Err("The backup file is too large".to_string());
    }
    let data = std::fs::read(&path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let items = backup::open(&password, data)?;
    let summary = state.db.import_items(items)?;
    let _ = app.emit("clipboard-updated", ());
    trim_memory_soon();
    Ok(Some(summary))
}

/// Saves the full-resolution image of an item as PNG in Pictures\ZeroClip.
#[tauri::command(async)]
fn save_image_by_id(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<String, String> {
    let item = state.db.get_item_by_id(id)?;
    if item.category != ContentCategory::Image {
        return Err("This item is not an image".to_string());
    }
    let png = state.db.get_image_png(id)?;
    let base = app
        .path()
        .picture_dir()
        .or_else(|_| app.path().download_dir())
        .map_err(|e| format!("No Pictures/Downloads folder: {}", e))?;
    let dir = base.join("ZeroClip");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create folder: {}", e))?;
    let name = chrono::Local::now()
        .format("ZeroClip_%Y%m%d_%H%M%S")
        .to_string();
    let path = rules::write_unique(&dir, &name, "png", &png)
        .map_err(|e| format!("Cannot save image: {}", e))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    hide_main_window(&app);
}

#[tauri::command]
fn close_main_window(app: AppHandle) {
    hide_main_window(&app);
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.db.get_settings())
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<(), String> {
    state.db.save_settings(&settings)?;
    if let Some(tray) = app.try_state::<TrayItems>() {
        let [show, ghost, clear, quit] = tray_labels(&settings.language);
        let _ = tray.show.set_text(show);
        let _ = tray.incognito.set_text(ghost);
        let _ = tray.clear.set_text(clear);
        let _ = tray.quit.set_text(quit);
    }
    let ghost = state.incognito.load(Ordering::Relaxed);
    show_ghost_state(&app, ghost, &settings.language);
    Ok(())
}

/// Registers `new_shortcut` first and only then releases `old_shortcut`, so a failed
/// change (e.g. the combination is taken by another app) never leaves the user without a hotkey.
#[tauri::command]
fn update_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    old_shortcut: String,
    new_shortcut: String,
) -> Result<(), String> {
    if !rules::is_safe_shortcut(&new_shortcut) {
        return Err(format!(
            "{} would take over normal typing; use Alt, Win or Ctrl+Shift",
            new_shortcut
        ));
    }
    let gs = app.global_shortcut();
    if old_shortcut != new_shortcut || !gs.is_registered(new_shortcut.as_str()) {
        gs.register(new_shortcut.as_str())
            .map_err(|e| format!("Cannot register {}: {}", new_shortcut, e))?;
    }
    if old_shortcut != new_shortcut {
        let _ = gs.unregister(old_shortcut.as_str());
    }
    *state
        .shortcut_error
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}

#[tauri::command]
fn get_shortcut_status(state: State<'_, AppState>) -> Option<String> {
    state
        .shortcut_error
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
fn toggle_incognito(app: AppHandle, state: State<'_, AppState>) -> bool {
    let prev = state.incognito.fetch_xor(true, Ordering::Relaxed);
    let next = !prev;
    show_ghost_state(&app, next, &state.db.get_settings().language);
    let _ = app.emit("incognito-changed", next);
    next
}

#[tauri::command]
fn get_incognito(state: State<'_, AppState>) -> bool {
    state.incognito.load(Ordering::Relaxed)
}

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
        "number_to_words" => textops::number_to_persian_words(&text),
        "cleanup_text" => Ok(textops::cleanup_text(&text)),
        _ => Err(format!("Unknown transform action: {}", action)),
    }
}

#[derive(serde::Serialize)]
pub struct TransformResult {
    item: ClipboardItem,
    /// True when the transformed text already existed in the history.
    duplicate: bool,
    /// False when the result was only saved, not put on the clipboard.
    copied: bool,
}

#[tauri::command(async)]
fn transform_clipboard_item(
    id: i64,
    action: String,
    state: State<'_, AppState>,
) -> Result<TransformResult, String> {
    let original = state.db.get_item_by_id(id)?;
    if matches!(
        original.category,
        ContentCategory::Image | ContentCategory::Files
    ) {
        return Err("Text actions are not available for images and files".to_string());
    }
    let keeps_persian_digits = matches!(action.as_str(), "to_fa_digits" | "digits_to_fa");
    let transformed = transform_text(original.content.clone(), action)?;
    if transformed.len() > rules::MAX_TEXT_BYTES {
        return Err("The result is too large".to_string());
    }
    if transformed.trim().is_empty() {
        return Err("The result is empty".to_string());
    }
    let (mut category, mut metadata) = classifier::classify_text(&transformed);
    // A card item is pasted as plain Latin digits, which would undo this action.
    // Stored as text it stays as converted, and still counts as a secret.
    if keeps_persian_digits && category == ContentCategory::BankCard {
        (category, metadata) = (ContentCategory::Text, None);
    }
    let (mut item, duplicate) =
        state
            .db
            .add_transformed(&original, &transformed, &category, metadata.as_deref())?;

    let sensitive = is_item_sensitive(&original)
        || is_item_sensitive(&item)
        || is_sensitive(&category);
    // A dangerous command (for example decoded from Base64) must go through the
    // paste confirmation, so it is not put on the clipboard here.
    let mut copied = false;
    if !textops::is_dangerous_command(&transformed) {
        let _own = clipboard::own_write_lock();
        if let Ok(mut cb) = Clipboard::new() {
            if set_clipboard_text(&mut cb, transformed, sensitive).is_ok() {
                state.skip_seq.store(clipboard_seq(), Ordering::Relaxed);
                copied = true;
            }
        }
    }

    item.content = db::truncate_preview(item.content);
    Ok(TransformResult {
        item,
        duplicate,
        copied,
    })
}

// ------------------------------------------------------------------ app entry

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            // No CLI flags: the main window is created hidden (`visible: false`), so
            // starting with Windows already means "sit in the tray". The old
            // `--minimized` argument was never read by the app.
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_spotlight_window(app);
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                LAST_BLUR_MS.store(current_epoch_ms(), Ordering::Relaxed);
            }
            // Alt+F4 / taskbar close hides to the tray instead of quitting (clipboard
            // monitoring keeps running). "Quit ZeroClip" in the tray menu exits.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                hide_main_window(window.app_handle());
            }
        })
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app_data_dir: {}", e))?;
            let db = match Database::init(app_data_dir) {
                Ok(d) => Arc::new(d),
                Err(e) => {
                    fatal_error_box(&e);
                    return Err(e.into());
                }
            };
            let incognito = Arc::new(AtomicBool::new(false));
            let skip_seq = Arc::new(AtomicU32::new(0));

            app.manage(updater::PendingUpdate::default());

            // Global shortcut: registered through the OS (RegisterHotKey) - no key polling
            // or hooks. If the combination is taken, the UI tells the user to pick another.
            let settings = db.get_settings();
            let shortcut_error = match app.global_shortcut().register(settings.shortcut.as_str()) {
                Ok(()) => None,
                Err(e) => Some(format!("{}: {}", settings.shortcut, e)),
            };

            #[cfg(windows)]
            {
                webview_ctl::lockdown(app.handle());
                // The window starts hidden: keep the WebView in its low-memory mode.
                webview_ctl::set_background(app.handle(), true);
            }
            trim_memory_soon();

            // Build System Tray. The window follows `settings.language`, so the
            // tray menu does too (and `save_settings` relabels it on change).
            let [t_show, t_ghost, t_clear, t_quit] = tray_labels(&settings.language);
            let show_i = MenuItem::with_id(app, "show", t_show, true, None::<&str>)?;
            let incognito_i =
                CheckMenuItem::with_id(app, "incognito", t_ghost, true, false, None::<&str>)?;
            let clear_i = MenuItem::with_id(app, "clear", t_clear, true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", t_quit, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &incognito_i, &clear_i, &quit_i])?;

            app.manage(TrayItems {
                show: show_i.clone(),
                incognito: incognito_i.clone(),
                clear: clear_i.clone(),
                quit: quit_i.clone(),
            });

            let incog_tray = Arc::clone(&incognito);

            if let Some(tray_icon) = app.default_window_icon() {
                let tray_db = Arc::clone(&db);
                TrayIconBuilder::with_id(TRAY_ID)
                    .icon(tray_icon.clone())
                    .menu(&menu)
                    // Left click toggles the window; the menu is on right click.
                    .show_menu_on_left_click(false)
                    .on_menu_event(move |app, event| match event.id.as_ref() {
                        "show" => show_main_window(app),
                        "incognito" => {
                            let prev = incog_tray.fetch_xor(true, Ordering::Relaxed);
                            show_ghost_state(app, !prev, &tray_db.get_settings().language);
                            let _ = app.emit("incognito-changed", !prev);
                        }
                        "clear" => {
                            // Never delete from the menu directly: ask first.
                            show_main_window(app);
                            let _ = app.emit("confirm-clear", ());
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
                            toggle_from_tray(tray.app_handle());
                        }
                    })
                    .build(app)?;
            }

            let paste_target = Arc::new(AtomicIsize::new(0));
            clipboard::start_clipboard_listener(
                app.handle().clone(),
                Arc::clone(&db),
                Arc::clone(&incognito),
                Arc::clone(&skip_seq),
                Arc::clone(&paste_target),
            );

            // Background maintenance: auto-burn (OTP) and optional retention are enforced
            // by a timer, not only when the window happens to be opened.
            {
                let db_purge = Arc::clone(&db);
                let app_purge = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let days = db_purge.get_settings().auto_delete_days;
                    db_purge.purge_trash();
                    let removed = db_purge.purge_expired(days);
                    if removed > 0 {
                        let visible = app_purge
                            .get_webview_window("main")
                            .and_then(|w| w.is_visible().ok())
                            .unwrap_or(false);
                        if visible {
                            let _ = app_purge.emit("clipboard-updated", ());
                        }
                    }
                });
            }

            app.manage(AppState {
                db,
                incognito,
                skip_seq,
                shortcut_error: Mutex::new(shortcut_error),
                paste_target,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_items,
            toggle_pin,
            delete_item,
            undo_delete,
            get_trash_status,
            get_item_text,
            save_edited_item,
            open_link,
            open_project_link,
            export_backup,
            import_backup,
            clear_unpinned,
            panic_wipe,
            get_history_unreadable,
            get_danger_excerpt,
            paste_item_by_id,
            save_image_by_id,
            hide_window,
            close_main_window,
            get_settings,
            save_settings,
            update_shortcut,
            get_shortcut_status,
            toggle_incognito,
            get_incognito,
            transform_clipboard_item,
            updater::check_for_updates_smart,
            updater::download_and_install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
