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
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    html_url: String,
    assets: Vec<GithubAsset>,
}

pub fn is_newer_version(current_str: &str, remote_str: &str) -> Result<bool, String> {
    let current = Version::parse(current_str.trim_start_matches(['v', 'V']))
        .map_err(|e| format!("Invalid current version '{}': {}", current_str, e))?;
    let remote = Version::parse(remote_str.trim_start_matches(['v', 'V']))
        .map_err(|e| format!("Invalid remote version '{}': {}", remote_str, e))?;
    Ok(remote > current)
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
        .get("https://api.github.com/repos/Kourosh242/ZeroClip/releases")
        .send()
        .await
        .map_err(|e| format!("Network error checking GitHub releases: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned status: {}", resp.status()));
    }

    let releases: Vec<GithubRelease> = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub releases JSON: {}", e))?;

    let mut highest: Option<(Version, GithubRelease)> = None;
    for rel in releases {
        if rel.draft || rel.prerelease {
            continue;
        }
        let clean_tag = rel.tag_name.trim_start_matches(['v', 'V']);
        if let Ok(ver) = Version::parse(clean_tag) {
            if highest.as_ref().map_or(true, |(h_ver, _)| ver > *h_ver) {
                highest = Some((ver, rel));
            }
        }
    }

    let (latest_ver, release) = highest.ok_or_else(|| "No valid releases found on GitHub".to_string())?;
    let has_update = latest_ver > current_ver;
    let matched_asset = if has_update {
        match_asset_for_arch(&release.assets)
    } else {
        None
    };

    Ok(UpdateCheckResult {
        current_version: current_ver_str.to_string(),
        latest_version: latest_ver.to_string(),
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
    let mut magic_checked = false;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Stream error: {}", e))?
    {
        if !magic_checked && chunk.len() >= 2 {
            if &chunk[0..2] != b"MZ" {
                return Err("Downloaded file is not a valid Windows PE executable".to_string());
            }
            magic_checked = true;
        }
        file.write_all(&chunk)
            .map_err(|e| format!("Write error: {}", e))?;
        downloaded += chunk.len() as u64;
        if total_size > 0 {
            let pct = ((downloaded as f64 / total_size as f64) * 100.0).min(100.0) as u32;
            let _ = app.emit("update-download-progress", pct);
        }
    }

    if downloaded < 500_000 {
        return Err("Downloaded installer is incomplete or corrupted (< 500 KB)".to_string());
    }

    drop(file);
    let _ = app.emit("update-download-progress", 100u32);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd.exe")
            .args(["/C", "start", "", &temp_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {}", e))?;
    }

    #[cfg(not(windows))]
    {
        std::process::Command::new(&temp_path)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {}", e))?;
    }

    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn test_semver_comparison() {
        assert_eq!(is_newer_version("1.1.0", "1.0.0").unwrap(), false);
        assert_eq!(is_newer_version("1.2.0", "1.0.0").unwrap(), false);
        assert_eq!(is_newer_version("1.2.0", "1.1.0").unwrap(), false);
        assert_eq!(is_newer_version("1.2.0", "1.2.0").unwrap(), false);
        assert_eq!(is_newer_version("1.2.0", "v1.2.0").unwrap(), false);
        assert_eq!(is_newer_version("1.2.0", "1.2.1").unwrap(), true);
        assert_eq!(is_newer_version("1.2.0", "v1.3.0").unwrap(), true);
    }
}
