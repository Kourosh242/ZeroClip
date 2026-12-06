//! WebView2 hardening and low-memory ("suspended") mode (Windows only).
//!
//! * `lockdown`: turns off the browser surface that must never be reachable in a native
//!   app (default context menu, status bar, zoom, devtools in release, browser
//!   accelerator keys such as Ctrl+P / Ctrl+S / F5).
//! * `set_background`: while the window is hidden the WebView is marked invisible and
//!   (with the `webview-suspend` feature) put into WebView2's LOW memory-usage target
//!   level, so Chromium discards caches and throttles the renderer. It is restored
//!   *before* the window is shown again.

use tauri::{AppHandle, Manager};

pub fn lockdown(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.with_webview(|wv| unsafe {
            if let Ok(core) = wv.controller().CoreWebView2() {
                if let Ok(settings) = core.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(cfg!(debug_assertions));
                    let _ = settings.SetIsBuiltInErrorPageEnabled(false);
                    #[cfg(feature = "webview-suspend")]
                    extra::disable_accelerator_keys(&settings);
                }
            }
        });
    }
}

pub fn set_background(app: &AppHandle, background: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.with_webview(move |wv| unsafe {
            let controller = wv.controller();
            let _ = controller.SetIsVisible(!background);
            #[cfg(feature = "webview-suspend")]
            extra::memory_level(controller.CoreWebView2(), background);
        });
    }
}

#[cfg(feature = "webview-suspend")]
mod extra {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2Settings, ICoreWebView2Settings3, ICoreWebView2_19,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows::core::Interface;

    pub unsafe fn disable_accelerator_keys(settings: &ICoreWebView2Settings) {
        if let Ok(s3) = settings.cast::<ICoreWebView2Settings3>() {
            let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
        }
    }

    pub unsafe fn memory_level(core: windows::core::Result<ICoreWebView2>, low: bool) {
        if let Ok(core) = core {
            if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                let level = if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = c19.SetMemoryUsageTargetLevel(level);
            }
        }
    }
}
