use crate::models::{
    mask_secret, AuthFieldDef, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus,
};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn capitalize_first(raw: &str) -> String {
    let mut chars = raw.trim().chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

pub fn home_join(rel: &str) -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    Some(home.join(rel))
}

pub fn read_json_file(path: &Path) -> Option<Value> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn read_opencode_auth_key(key_name: &str) -> Option<(String, String)> {
    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    let mut push_unique = |path: PathBuf, label: String| {
        if !candidates.iter().any(|(existing, _)| existing == &path) {
            candidates.push((path, label));
        }
    };

    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg_data.trim();
        if !trimmed.is_empty() {
            push_unique(
                PathBuf::from(trimmed).join("opencode").join("auth.json"),
                "$XDG_DATA_HOME/opencode/auth.json".to_string(),
            );
        }
    }
    if let Some(p) = home_join(".local/share/opencode/auth.json") {
        push_unique(p, "~/.local/share/opencode/auth.json".to_string());
    }
    if let Some(data_dir) = dirs::data_local_dir() {
        let label = if cfg!(target_os = "windows") {
            "%LOCALAPPDATA%/opencode/auth.json"
        } else if cfg!(target_os = "macos") {
            "~/Library/Application Support/opencode/auth.json"
        } else {
            "~/.local/share/opencode/auth.json"
        };
        push_unique(data_dir.join("opencode").join("auth.json"), label.to_string());
    }
    for (path, label) in candidates {
        if let Some(json) = read_json_file(&path) {
            if let Some(entry) = json.get(key_name) {
                if let Some(k) = entry
                    .get("key")
                    .or_else(|| entry.get("access"))
                    .or_else(|| entry.get("access_token"))
                    .and_then(|v| v.as_str())
                {
                    let trimmed = k.trim();
                    if !trimmed.is_empty() {
                        return Some((trimmed.to_string(), label));
                    }
                }
            }
        }
    }
    None
}

pub fn iso_from_unix_secs(secs: i64) -> Option<String> {
    if secs <= 86400 {
        return None;
    }
    Utc.timestamp_opt(secs, 0)
        .single()
        .map(|dt| dt.to_rfc3339())
}

pub fn iso_from_unix_ms(ms: i64) -> Option<String> {
    if ms <= 86_400_000 {
        return None;
    }
    Utc.timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.to_rfc3339())
}

pub fn seconds_until_iso(iso: &str) -> Option<i64> {
    let dt = DateTime::parse_from_rfc3339(iso).ok()?;
    if dt.timestamp() <= 86400 {
        return None;
    }
    let diff = dt.with_timezone(&Utc).signed_duration_since(Utc::now()).num_seconds();
    Some(diff.max(0))
}

pub async fn run_cli_hidden(program: &str, args: &[&str], timeout_secs: u64) -> Result<String, String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.kill_on_drop(true);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    // GUI apps launched from Finder/desktop launchers on macOS & Linux often inherit a minimal PATH.
    #[cfg(unix)]
    {
        let mut paths: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|v| std::env::split_paths(&v).collect())
            .unwrap_or_default();
        let mut extras: Vec<PathBuf> = vec![
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/opt/homebrew/sbin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/home/linuxbrew/.linuxbrew/bin"),
        ];
        if let Some(home) = dirs::home_dir() {
            extras.push(home.join(".local/bin"));
            extras.push(home.join(".cargo/bin"));
            extras.push(home.join(".npm-global/bin"));
            extras.push(home.join(".volta/bin"));
            extras.push(home.join(".bun/bin"));
        }
        for dir in extras {
            if !paths.iter().any(|p| p == &dir) {
                paths.push(dir);
            }
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }

    let fut = cmd.output();
    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), fut)
        .await
        .map_err(|_| format!("{program} timed out after {timeout_secs}s"))?
        .map_err(|e| format!("Could not execute {program}: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() && stdout.trim().is_empty() {
        return Err(if stderr.trim().is_empty() {
            format!("{program} exited with {}", output.status)
        } else {
            stderr.trim().chars().take(240).collect()
        });
    }
    Ok(stdout)
}

pub struct ProviderMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub category: ProviderCategory,
    pub accent_color: &'static str,
    pub setup_hint_tr: &'static str,
    pub setup_hint_en: &'static str,
    pub docs_url: &'static str,
}

pub fn base_snapshot(
    meta: &ProviderMeta,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
    auth_fields: Vec<AuthFieldDef>,
) -> ProviderSnapshot {
    let saved_key = saved
        .and_then(|s| s.api_key.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let saved_secondary = saved
        .and_then(|s| s.secondary_value.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let saved_custom_endpoint = saved
        .and_then(|s| s.custom_endpoint.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    ProviderSnapshot {
        id: meta.id.to_string(),
        name: meta.name.to_string(),
        short_name: meta.short_name.to_string(),
        category: meta.category.clone(),
        accent_color: meta.accent_color.to_string(),
        status: ProviderStatus::NeedsSetup,
        enabled,
        configured: false,
        has_saved_credentials: saved_key.is_some() || saved_custom_endpoint.is_some(),
        masked_key: saved_key.map(mask_secret),
        saved_secondary,
        saved_custom_endpoint,
        source: "none".to_string(),
        source_detail: None,
        plan: None,
        windows: Vec::new(),
        credits: None,
        history: Vec::new(),
        updated_at: now_iso(),
        error: None,
        setup_hint_tr: meta.setup_hint_tr.to_string(),
        setup_hint_en: meta.setup_hint_en.to_string(),
        docs_url: meta.docs_url.to_string(),
        auth_fields,
    }
}
