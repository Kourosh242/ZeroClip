use semver::Version;
use serde::{Deserialize, Serialize};
use std::io::Write;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub arch: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub release_notes: Option<String>,
    pub html_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    assets: Vec<GithubAsset>,
}

fn detected_arch_label() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "64-bit (x64)"
    } else {
        "32-bit (x86)"
    }
}

fn match_asset_for_arch(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let is_x64 = cfg!(target_arch = "x86_64");
    assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        if is_x64 {
            lower.contains("x64") && (lower.ends_with(".exe") || lower.ends_with(".msi"))
        } else {
            lower.contains("x86") && (lower.ends_with(".exe") || lower.ends_with(".msi"))
        }
    })
}

#[tauri::command]
pub async fn check_for_updates_smart() -> Result<UpdateCheckResult, String> {
    let current_ver_str = env!("CARGO_PKG_VERSION");
    let current_ver = Version::parse(current_ver_str)
        .map_err(|e| format!("Invalid current version: {}", e))?;

    let client = reqwest::Client::builder()
        .user_agent(format!("ZeroClip-Updater/{}", current_ver_str))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let resp = client
        .get("https://api.github.com/repos/Kourosh242/ZeroClip/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Network error checking GitHub releases: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned status: {}", resp.status()));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub release JSON: {}", e))?;

    let clean_tag = release.tag_name.trim_start_matches('v');
    let latest_ver = Version::parse(clean_tag)
        .map_err(|e| format!("Invalid release tag '{}': {}", release.tag_name, e))?;

    let has_update = latest_ver > current_ver;
    let matched_asset = match_asset_for_arch(&release.assets);

    Ok(UpdateCheckResult {
        current_version: current_ver_str.to_string(),
        latest_version: clean_tag.to_string(),
        has_update,
        arch: detected_arch_label().to_string(),
        asset_name: matched_asset.map(|a| a.name.clone()),
        download_url: matched_asset.map(|a| a.browser_download_url.clone()),
        release_notes: release.body,
        html_url: release.html_url,
    })
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    download_url: String,
    asset_name: String,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("ZeroClip-Updater/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let mut resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Download returned status: {}", resp.status()));
    }

    let total_size = resp.content_length().unwrap_or(0);
    let temp_path = std::env::temp_dir().join(&asset_name);
    let mut file = std::fs::File::create(&temp_path)
        .map_err(|e| format!("Failed to create temp installer file: {}", e))?;

    let mut downloaded: u64 = 0;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Stream error: {}", e))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("Write error: {}", e))?;
        downloaded += chunk.len() as u64;
        if total_size > 0 {
            let pct = ((downloaded as f64 / total_size as f64) * 100.0).min(100.0) as u32;
            let _ = app.emit("update-download-progress", pct);
        }
    }

    if downloaded == 0 {
        return Err("Downloaded installer is empty".to_string());
    }

    let _ = app.emit("update-download-progress", 100u32);

    std::process::Command::new(&temp_path)
        .spawn()
        .map_err(|e| format!("Failed to launch installer: {}", e))?;

    app.exit(0);
    Ok(())
}
