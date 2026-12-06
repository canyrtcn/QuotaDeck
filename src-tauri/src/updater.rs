use crate::http::{build_client, format_reqwest_error};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tauri::Emitter;

pub const DEFAULT_UPDATE_REPO: &str = "canyrtcn/QuotaDeck";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub status: String,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: String,
    pub published_at: Option<String>,
    pub asset: Option<ReleaseAsset>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgressEvent {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn update_repo() -> String {
    std::env::var("QUOTADECK_UPDATE_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.contains('/'))
        .unwrap_or_else(|| DEFAULT_UPDATE_REPO.to_string())
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split(['-', '+'])
        .next()?
        .trim();
    let mut parts = cleaned.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn matches_arch(lower_name: &str, arch: &str) -> bool {
    match arch {
        "aarch64" => {
            lower_name.contains("aarch64")
                || lower_name.contains("arm64")
                || lower_name.contains("universal")
        }
        "x86_64" => {
            lower_name.contains("x64")
                || lower_name.contains("x86_64")
                || lower_name.contains("amd64")
                || lower_name.contains("universal")
                || (!lower_name.contains("arm64") && !lower_name.contains("aarch64"))
        }
        _ => true,
    }
}

pub fn select_release_asset(assets: &[ReleaseAsset], os: &str, arch: &str) -> Option<ReleaseAsset> {
    let score = |a: &ReleaseAsset| -> Option<i32> {
        let n = a.name.to_lowercase();
        if n.ends_with(".sig") || n.ends_with(".sha256") || n.ends_with(".txt") || n.ends_with(".json") {
            return None;
        }
        let arch_bonus = if matches_arch(&n, arch) { 10 } else { -50 };
        match os {
            "windows" => {
                if n.ends_with("-setup.exe") || n.ends_with("_x64-setup.exe") || n.ends_with("_arm64-setup.exe") {
                    Some(100 + arch_bonus)
                } else if n.ends_with(".msi") {
                    Some(90 + arch_bonus)
                } else if n.ends_with(".exe") {
                    Some(75 + arch_bonus)
                } else {
                    None
                }
            }
            "macos" => {
                if n.ends_with(".dmg") {
                    Some(100 + arch_bonus)
                } else if n.ends_with(".app.tar.gz") {
                    Some(80 + arch_bonus)
                } else {
                    None
                }
            }
            "linux" => {
                if n.ends_with(".appimage") {
                    Some(100 + arch_bonus)
                } else if n.ends_with(".deb") {
                    Some(85 + arch_bonus)
                } else if n.ends_with(".rpm") {
                    Some(70 + arch_bonus)
                } else {
                    None
                }
            }
            _ => None,
        }
    };

    assets
        .iter()
        .filter_map(|a| score(a).filter(|&s| s > 0).map(|s| (s, a)))
        .max_by_key(|(s, _)| *s)
        .map(|(_, a)| a.clone())
}

pub fn is_trusted_download_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_l = host.to_lowercase();
    host_l == "github.com"
        || host_l == "api.github.com"
        || host_l == "objects.githubusercontent.com"
        || host_l == "release-assets.githubusercontent.com"
        || host_l.ends_with(".githubusercontent.com")
}

fn sanitize_filename(name: &str) -> Result<String, String> {
    let leaf = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains(".."))
        .ok_or_else(|| "Invalid release asset filename".to_string())?;
    Ok(leaf.to_string())
}

pub async fn check_for_updates(allow_insecure_tls: bool) -> Result<UpdateCheckResult, String> {
    let repo = update_repo();
    let releases_page = format!("https://github.com/{repo}/releases");
    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let cur = current_version().to_string();

    let client = build_client(allow_insecure_tls)?;
    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|e| format_reqwest_error(&e))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(UpdateCheckResult {
            current_version: cur,
            latest_version: None,
            update_available: false,
            status: "no_releases".into(),
            release_name: None,
            release_notes: None,
            release_url: releases_page,
            published_at: None,
            asset: None,
        });
    }
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err("GitHub API rate limit reached; try again shortly".into());
    }
    if !status.is_success() {
        return Err(format!("GitHub Releases API returned HTTP {}", status.as_u16()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;

    let tag = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let latest_clean = tag.trim_start_matches('v').trim_start_matches('V').to_string();
    let release_name = body
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let release_notes = body
        .get("body")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(1200).collect::<String>());
    let release_url = body
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("https://"))
        .map(String::from)
        .unwrap_or(releases_page);
    let published_at = body
        .get("published_at")
        .and_then(|v| v.as_str())
        .map(String::from);

    let assets: Vec<ReleaseAsset> = body
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let name = item.get("name")?.as_str()?.to_string();
                    let url = item.get("browser_download_url")?.as_str()?.to_string();
                    if !is_trusted_download_url(&url) {
                        return None;
                    }
                    let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                    Some(ReleaseAsset {
                        name,
                        download_url: url,
                        size,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let matched_asset = select_release_asset(&assets, std::env::consts::OS, std::env::consts::ARCH);
    let update_available = !latest_clean.is_empty() && is_newer_version(&cur, &latest_clean);

    Ok(UpdateCheckResult {
        current_version: cur,
        latest_version: if latest_clean.is_empty() { None } else { Some(latest_clean) },
        update_available,
        status: if update_available { "update_available".into() } else { "up_to_date".into() },
        release_name,
        release_notes,
        release_url,
        published_at,
        asset: matched_asset,
    })
}

pub async fn download_and_install_update(
    app: &tauri::AppHandle,
    asset_url: &str,
    asset_name: &str,
    allow_insecure_tls: bool,
) -> Result<String, String> {
    if !is_trusted_download_url(asset_url) {
        return Err("Refused download from untrusted host".into());
    }
    let safe_name = sanitize_filename(asset_name)?;

    let mut builder = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .connect_timeout(std::time::Duration::from_secs(12))
        .user_agent(concat!("QuotaDeck/", env!("CARGO_PKG_VERSION")));
    if allow_insecure_tls {
        builder = builder.danger_accept_invalid_certs(true);
    }
    let client = builder
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut resp = client
        .get(asset_url)
        .send()
        .await
        .map_err(|e| format_reqwest_error(&e))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status().as_u16()));
    }
    if !is_trusted_download_url(resp.url().as_str()) {
        return Err("Redirected to untrusted download host".into());
    }

    let total = resp.content_length();
    let updates_dir = std::env::temp_dir().join("quotadeck-updates");
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create update staging directory: {e}"))?;
    // Reclaim disk space from previous installers or aborted downloads
    if let Ok(entries) = std::fs::read_dir(&updates_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    let target_path: PathBuf = updates_dir.join(&safe_name);
    let part_path = updates_dir.join(format!("{safe_name}.part"));

    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("Failed to create update file: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut last_pct: Option<u8> = None;

    let stream_res: Result<(), String> = async {
        while let Some(chunk) = resp.chunk().await.map_err(|e| format_reqwest_error(&e))? {
            tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
                .await
                .map_err(|e| format!("Failed to write update chunk: {e}"))?;
            downloaded += chunk.len() as u64;
            let pct = total.and_then(|t| {
                if t > 0 {
                    Some(((downloaded * 100) / t).min(100) as u8)
                } else {
                    None
                }
            });
            if pct != last_pct || total.is_none() {
                last_pct = pct;
                let _ = app.emit(
                    "update-download-progress",
                    UpdateProgressEvent {
                        downloaded,
                        total,
                        percent: pct,
                    },
                );
            }
        }
        tokio::io::AsyncWriteExt::flush(&mut file)
            .await
            .map_err(|e| format!("Failed to flush update file: {e}"))?;
        Ok(())
    }
    .await;

    drop(file);

    if let Err(err) = stream_res {
        let _ = std::fs::remove_file(&part_path);
        return Err(err);
    }

    if downloaded == 0 {
        let _ = std::fs::remove_file(&part_path);
        return Err("Downloaded update file was empty".into());
    }
    if let Some(expected) = total {
        if expected > 0 && downloaded != expected {
            let _ = std::fs::remove_file(&part_path);
            return Err(format!(
                "Incomplete update download ({downloaded} of {expected} bytes)"
            ));
        }
    }

    std::fs::rename(&part_path, &target_path)
        .or_else(|_| {
            let _ = std::fs::remove_file(&target_path);
            std::fs::rename(&part_path, &target_path)
        })
        .map_err(|e| format!("Failed to finalize update file: {e}"))?;

    launch_downloaded_update(app, &target_path, &safe_name)
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn schedule_app_exit(app: &tauri::AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        handle.exit(0);
    });
}

fn launch_downloaded_update(
    app: &tauri::AppHandle,
    path: &Path,
    safe_name: &str,
) -> Result<String, String> {
    let lower = safe_name.to_lowercase();

    #[cfg(target_os = "windows")]
    {
        if lower.ends_with(".msi") {
            std::process::Command::new("msiexec")
                .arg("/i")
                .arg(path)
                .spawn()
                .map_err(|e| format!("Failed to launch MSI installer: {e}"))?;
            schedule_app_exit(app);
            return Ok("Installer launched".into());
        }
        if lower.ends_with(".exe") {
            std::process::Command::new(path)
                .spawn()
                .map_err(|e| format!("Failed to launch installer: {e}"))?;
            schedule_app_exit(app);
            return Ok("Installer launched".into());
        }
        let _ = std::process::Command::new("explorer").arg(path.parent().unwrap_or(path)).spawn();
        return Ok(format!("Downloaded to {}", path.display()));
    }

    #[cfg(target_os = "macos")]
    {
        let _ = (app, lower);
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open update package: {e}"))?;
        return Ok(format!("Opened {}", safe_name));
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        if lower.ends_with(".appimage") {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
            if let Ok(current_appimage) = std::env::var("APPIMAGE") {
                let dest = PathBuf::from(&current_appimage);
                if let Some(parent) = dest.parent() {
                    let staged = parent.join(format!(".quotadeck-update-{}.AppImage", std::process::id()));
                    if std::fs::copy(path, &staged).is_ok() {
                        let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
                        if std::fs::rename(&staged, &dest).is_ok() {
                            let _ = std::process::Command::new(&dest).spawn();
                            schedule_app_exit(app);
                            return Ok("AppImage updated and restarting".into());
                        } else {
                            let _ = std::fs::remove_file(&staged);
                        }
                    }
                }
            }
            let _ = std::process::Command::new("xdg-open")
                .arg(path.parent().unwrap_or(path))
                .spawn();
            return Ok(format!("Downloaded to {}", path.display()));
        }
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        return Ok(format!("Downloaded to {}", path.display()));
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = (app, lower);
        Ok(format!("Downloaded to {}", path.display()))
    }
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| "Invalid URL".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Only https:// URLs are allowed".into());
    }
    let safe_url = parsed.as_str();

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", safe_url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(safe_url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(safe_url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        return Ok(());
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = safe_url;
        Err("Unsupported platform".into())
    }
}
