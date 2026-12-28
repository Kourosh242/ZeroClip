//! In-app updater built on `tauri-plugin-updater`.
//!
//! The plugin downloads the installer from the release feed (`latest.json`) and
//! **verifies its minisign signature against the public key in `tauri.conf.json`
//! before the installer is executed**. A mismatch aborts the update. On top of that
//! we refuse non-HTTPS / non-GitHub download URLs and any "update" that is not
//! strictly newer than the running version.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES_PAGE: &str = "https://github.com/Kourosh242/ZeroClip/releases";

#[derive(Default)]
pub struct PendingUpdate(pub Mutex<Option<Update>>);

#[derive(Debug, Serialize, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub asset_ready: bool,
    pub arch: String,
    pub asset_name: Option<String>,
    pub release_notes: Option<String>,
    pub html_url: String,
}

#[derive(Debug, Serialize, Clone)]
struct DownloadProgress {
    downloaded: u64,
    total: u64,
    percent: f64,
}

fn arch_label() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "unknown"
    }
}

/// Lenient SemVer parse: tolerates a leading `v` and missing minor/patch ("1.4" -> 1.4.0).
pub fn parse_semver_lenient(raw: &str) -> Option<semver::Version> {
    let s = raw.trim().trim_start_matches(['v', 'V']);
    if let Ok(v) = semver::Version::parse(s) {
        return Some(v);
    }
    let core = s.split(['-', '+']).next().unwrap_or(s);
    let mut nums = core.split('.').map(|p| p.parse::<u64>());
    let major = nums.next()?.ok()?;
    let minor = nums.next().unwrap_or(Ok(0)).ok()?;
    let patch = nums.next().unwrap_or(Ok(0)).ok()?;
    Some(semver::Version::new(major, minor, patch))
}

/// True only when `latest` is strictly newer than `current` (never downgrades).
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver_lenient(current), parse_semver_lenient(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Installers may only come from the project's GitHub releases over HTTPS.
///
/// The host, owner and repository are compared case-insensitively: GitHub treats
/// them that way, and a `Kourosh242` vs `kourosh242` mismatch would otherwise
/// reject every genuine update. The rest of the path (which decides *what* is
/// downloaded) must still match exactly, so this stays a host-and-repository
/// check and not a loose "contains".
pub fn is_trusted_download_url(url: &str) -> bool {
    const PREFIX: &str = "https://github.com/";
    let Some(rest) = url.strip_prefix(PREFIX) else {
        return false;
    };
    let mut parts = rest.splitn(3, '/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    let tail = parts.next().unwrap_or("");
    owner.eq_ignore_ascii_case("kourosh242")
        && repo.eq_ignore_ascii_case("zeroclip")
        && (tail.is_empty() || tail.starts_with("releases/"))
}

/// Asks the feed, then applies every safety rule (strictly newer, official URL).
/// Returns `None` when there is nothing to install.
async fn fetch_valid_update(app: &AppHandle) -> Result<Option<Update>, String> {
    let updater = app
        .updater()
        .map_err(|e| format!("Updater unavailable: {}", e))?;
    let found = updater
        .check()
        .await
        .map_err(|e| format!("Update check failed: {}", e))?;

    let update = match found {
        Some(u) => u,
        None => return Ok(None),
    };
    if !is_newer_version(&update.current_version, &update.version) {
        return Ok(None);
    }
    if !is_trusted_download_url(update.download_url.as_str()) {
        return Err("Update rejected: download URL is not an official release URL".to_string());
    }
    Ok(Some(update))
}

#[tauri::command]
pub async fn check_for_updates_smart(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let none = |latest: String| UpdateCheckResult {
        current_version: current.clone(),
        latest_version: latest,
        has_update: false,
        asset_ready: false,
        arch: arch_label().to_string(),
        asset_name: None,
        release_notes: None,
        html_url: RELEASES_PAGE.to_string(),
    };

    {
        let mut g = pending.0.lock().unwrap_or_else(|e| e.into_inner());
        *g = None;
    }

    let update = match fetch_valid_update(&app).await? {
        Some(u) => u,
        None => return Ok(none(current.clone())),
    };

    let result = UpdateCheckResult {
        current_version: current,
        latest_version: update.version.clone(),
        has_update: true,
        asset_ready: true,
        arch: arch_label().to_string(),
        asset_name: update
            .download_url
            .path_segments()
            .and_then(|s| s.last())
            .map(|s| s.to_string()),
        release_notes: update.body.clone(),
        html_url: RELEASES_PAGE.to_string(),
    };

    let mut g = pending.0.lock().unwrap_or_else(|e| e.into_inner());
    *g = Some(update);
    Ok(result)
}

static DOWNLOADING: AtomicBool = AtomicBool::new(false);

/// Frees the download slot however the download ends.
struct DownloadSlot;

impl DownloadSlot {
    fn take() -> Option<Self> {
        (!DOWNLOADING.swap(true, Ordering::SeqCst)).then_some(Self)
    }
}

impl Drop for DownloadSlot {
    fn drop(&mut self) {
        DOWNLOADING.store(false, Ordering::SeqCst);
    }
}

/// Downloads, **verifies the signature**, then runs the installer (the app exits).
///
/// If the in-memory pending update is gone (the WebView was reloaded, the app was
/// restarted, or a previous attempt consumed it) the feed is checked again instead of
/// failing with "No update has been checked yet": the user pressed "Download and
/// install" and that is the intent that matters. Every safety check runs either way.
#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<(), String> {
    // Closing Settings hides the progress, not the download.
    let Some(_slot) = DownloadSlot::take() else {
        return Err("An update is already being downloaded".to_string());
    };
    let update = {
        let mut g = pending.0.lock().unwrap_or_else(|e| e.into_inner());
        g.take()
    };
    let update = match update {
        Some(u) => u,
        None => {
            let fetched = fetch_valid_update(&app).await?;
            fetched.ok_or_else(|| "No newer version is available".to_string())?
        }
    };

    let mut downloaded: u64 = 0;
    let app_for_progress = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let total = total.unwrap_or(0);
                let percent = if total > 0 {
                    (downloaded as f64 / total as f64) * 100.0
                } else {
                    0.0
                };
                let _ = app_for_progress.emit(
                    "update-download-progress",
                    DownloadProgress {
                        downloaded,
                        total,
                        percent,
                    },
                );
            },
            || {},
        )
        .await
        .map_err(|e| format!("Update aborted (download or signature verification failed): {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison() {
        assert!(is_newer_version("1.3.0", "1.4.0"));
        assert!(is_newer_version("1.3.0", "v1.3.1"));
        assert!(is_newer_version("1.9.0", "1.10.0"));
        assert!(!is_newer_version("1.4.0", "1.4.0"));
        assert!(!is_newer_version("1.4.0", "1.3.9"));
        assert!(!is_newer_version("1.3.0", "garbage"));
    }

    #[test]
    fn lenient_parse() {
        assert_eq!(parse_semver_lenient("v1.4").unwrap(), semver::Version::new(1, 4, 0));
        assert_eq!(parse_semver_lenient("2").unwrap(), semver::Version::new(2, 0, 0));
        assert!(parse_semver_lenient("x.y").is_none());
    }

    #[test]
    fn pre_release_is_not_newer_than_release() {
        assert!(!is_newer_version("1.4.0", "1.4.0-beta.1"));
    }

    #[test]
    fn untrusted_update_urls_are_rejected() {
        assert!(is_trusted_download_url(
            "https://github.com/Kourosh242/ZeroClip/releases/download/v1.4.0/ZeroClip_1.4.0_x64-setup.exe"
        ));
        assert!(!is_trusted_download_url("http://github.com/Kourosh242/ZeroClip/releases/download/v1/x.exe"));
        assert!(!is_trusted_download_url("https://evil.example/Kourosh242/ZeroClip/releases/x.exe"));
        assert!(!is_trusted_download_url("https://github.com@evil.example/Kourosh242/ZeroClip/releases/x.exe"));
        assert!(!is_trusted_download_url("https://github.com/Someone/Else/releases/download/v1/x.exe"));
    }

    #[test]
    fn trusted_update_urls_ignore_user_and_repo_case() {
        assert!(is_trusted_download_url("https://github.com/Kourosh242/ZeroClip/releases/download/v1/a.exe"));
        assert!(is_trusted_download_url("https://github.com/kourosh242/zeroclip/releases/download/v1/a.exe"));
        assert!(is_trusted_download_url("https://github.com/KOUROSH242/ZEROCLIP/releases/"));
        // Anything else is refused.
        assert!(!is_trusted_download_url("https://github.com/Kourosh242/ZeroClip.evil/releases/"));
        assert!(!is_trusted_download_url("https://github.com/evil/ZeroClip/releases/"));
        assert!(!is_trusted_download_url("http://github.com/Kourosh242/ZeroClip/releases/"));
        assert!(!is_trusted_download_url("https://github.com/Kourosh242/ZeroClip-mirror/releases/"));
    }
}
