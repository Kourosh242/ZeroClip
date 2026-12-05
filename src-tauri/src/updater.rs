use semver::Version;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub asset_ready: bool,
    pub arch: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub release_notes: Option<String>,
    pub html_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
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

#[derive(Debug, Deserialize)]
struct GithubTag {
    name: String,
}

pub fn parse_semver_lenient(raw: &str) -> Result<Version, String> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    if let Ok(v) = Version::parse(cleaned) {
        return Ok(v);
    }
    // Handle 2-part tags like "1.3" -> "1.3.0"
    let parts: Vec<&str> = cleaned.split('.').collect();
    if parts.len() == 2 {
        let padded = format!("{}.{}.0", parts[0], parts[1]);
        if let Ok(v) = Version::parse(&padded) {
            return Ok(v);
        }
    }
    Err(format!("Invalid SemVer '{}'", raw))
}

pub fn is_newer_version(current_str: &str, remote_str: &str) -> Result<bool, String> {
    let current = parse_semver_lenient(current_str)?;
    let remote = parse_semver_lenient(remote_str)?;
    Ok(remote > current)
}

fn detected_arch_label() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "64-bit (x64)"
    } else {
        "32-bit (x86)"
    }
}

pub fn match_asset_for_arch(assets: &[GithubAsset], is_x64: bool) -> Option<&GithubAsset> {
    assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        let is_installer = lower.ends_with(".exe") || lower.ends_with(".msi");
        if !is_installer {
            return false;
        }
        if is_x64 {
            lower.contains("x64") || lower.contains("x86_64") || lower.contains("amd64")
        } else {
            (lower.contains("x86") || lower.contains("i686") || lower.contains("win32"))
                && !lower.contains("x86_64")
        }
    })
}

#[tauri::command]
pub async fn check_for_updates_smart() -> Result<UpdateCheckResult, String> {
    let current_ver_str = env!("CARGO_PKG_VERSION");
    let current_ver = parse_semver_lenient(current_ver_str)?;

    let client = reqwest::Client::builder()
        .user_agent(format!("ZeroClip/{}", current_ver_str))
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let resp = client
        .get("https://api.github.com/repos/Kourosh242/ZeroClip/releases")
        .header("Accept", "application/vnd.github+json")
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
        if let Ok(ver) = parse_semver_lenient(&rel.tag_name) {
            if highest.as_ref().map_or(true, |(h_ver, _)| ver > *h_ver) {
                highest = Some((ver, rel));
            }
        }
    }

    if let Some((latest_ver, release)) = highest {
        let has_update = latest_ver > current_ver;
        let is_x64 = cfg!(target_arch = "x86_64");
        let matched_asset = if has_update {
            match_asset_for_arch(&release.assets, is_x64)
        } else {
            None
        };

        return Ok(UpdateCheckResult {
            current_version: current_ver_str.to_string(),
            latest_version: if has_update {
                latest_ver.to_string()
            } else {
                current_ver_str.to_string()
            },
            has_update,
            asset_ready: matched_asset.is_some(),
            arch: detected_arch_label().to_string(),
            asset_name: matched_asset.map(|a| a.name.clone()),
            download_url: matched_asset.map(|a| a.browser_download_url.clone()),
            release_notes: release.body,
            html_url: release.html_url,
        });
    }

    // Fallback: check /tags if /releases was empty
    let tags_resp = client
        .get("https://api.github.com/repos/Kourosh242/ZeroClip/tags")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Network error checking GitHub tags: {}", e))?;

    if tags_resp.status().is_success() {
        if let Ok(tags) = tags_resp.json::<Vec<GithubTag>>().await {
            let mut highest_tag: Option<Version> = None;
            for t in tags {
                if let Ok(ver) = parse_semver_lenient(&t.name) {
                    if highest_tag.as_ref().map_or(true, |h| ver > *h) {
                        highest_tag = Some(ver);
                    }
                }
            }
            if let Some(latest_ver) = highest_tag {
                let has_update = latest_ver > current_ver;
                return Ok(UpdateCheckResult {
                    current_version: current_ver_str.to_string(),
                    latest_version: if has_update {
                        latest_ver.to_string()
                    } else {
                        current_ver_str.to_string()
                    },
                    has_update,
                    asset_ready: false,
                    arch: detected_arch_label().to_string(),
                    asset_name: None,
                    download_url: None,
                    release_notes: None,
                    html_url: "https://github.com/Kourosh242/ZeroClip/releases".to_string(),
                });
            }
        }
    }

    Ok(UpdateCheckResult {
        current_version: current_ver_str.to_string(),
        latest_version: current_ver_str.to_string(),
        has_update: false,
        asset_ready: false,
        arch: detected_arch_label().to_string(),
        asset_name: None,
        download_url: None,
        release_notes: None,
        html_url: "https://github.com/Kourosh242/ZeroClip/releases".to_string(),
    })
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    download_url: String,
    asset_name: String,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("ZeroClip/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(120))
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

    std::thread::sleep(Duration::from_millis(500));
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_newer_version, match_asset_for_arch, GithubAsset};

    #[test]
    fn test_semver_comparison() {
        assert_eq!(is_newer_version("1.3.0", "1.0.0").unwrap(), false);
        assert_eq!(is_newer_version("1.3.0", "1.1.0").unwrap(), false);
        assert_eq!(is_newer_version("1.3.0", "1.2.0").unwrap(), false);
        assert_eq!(is_newer_version("1.3.0", "1.3.0").unwrap(), false);
        assert_eq!(is_newer_version("1.3.0", "v1.3.0").unwrap(), false);
        assert_eq!(is_newer_version("1.3.0", "1.3").unwrap(), false);
        assert_eq!(is_newer_version("1.3.0", "1.3.1").unwrap(), true);
        assert_eq!(is_newer_version("1.3.0", "v1.4.0").unwrap(), true);
    }

    #[test]
    fn test_asset_matching() {
        let assets = vec![
            GithubAsset {
                name: "ZeroClip_1.3.1_x64-setup.exe".to_string(),
                browser_download_url: "https://example.com/x64.exe".to_string(),
            },
            GithubAsset {
                name: "ZeroClip_1.3.1_x86-setup.exe".to_string(),
                browser_download_url: "https://example.com/x86.exe".to_string(),
            },
        ];
        assert_eq!(
            match_asset_for_arch(&assets, true).unwrap().name,
            "ZeroClip_1.3.1_x64-setup.exe"
        );
        assert_eq!(
            match_asset_for_arch(&assets, false).unwrap().name,
            "ZeroClip_1.3.1_x86-setup.exe"
        );
    }
}
