use crate::models::{HistoryPoint, PersistedConfig};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub fn app_config_dir() -> PathBuf {
    let base = dirs::config_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("QuotaDeck")
}

pub fn config_file_path() -> PathBuf {
    app_config_dir().join("config.json")
}

pub fn history_file_path() -> PathBuf {
    app_config_dir().join("history.json")
}

pub fn load_config() -> PersistedConfig {
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<PersistedConfig>(&raw) {
            return cfg;
        }
    }
    PersistedConfig::default()
}

pub fn save_config(cfg: &PersistedConfig) -> Result<(), String> {
    let dir = app_config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let path = config_file_path();
    let tmp_path = dir.join("config.json.tmp");
    let data = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&tmp_path, &data).map_err(|e| format!("Failed to write temp config: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    fs::rename(&tmp_path, &path).or_else(|_| {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp_path, &path)
    }).map_err(|e| format!("Failed to replace config file: {e}"))?;
    Ok(())
}

pub type HistoryStore = HashMap<String, Vec<HistoryPoint>>;

pub fn load_history() -> HistoryStore {
    let path = history_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(store) = serde_json::from_str::<HistoryStore>(&raw) {
            return store;
        }
    }
    HashMap::new()
}

pub fn record_history(store: &mut HistoryStore, provider_id: &str, ts: &str, primary_used: f64) {
    let list = store.entry(provider_id.to_string()).or_default();
    let rounded = (primary_used * 10.0).round() / 10.0;
    // Avoid recording identical points closer than 2 minutes apart
    if let Some(last) = list.last() {
        if (last.primary_used - rounded).abs() < 0.05 {
            if let (Ok(t1), Ok(t2)) = (
                chrono::DateTime::parse_from_rfc3339(&last.ts),
                chrono::DateTime::parse_from_rfc3339(ts),
            ) {
                if (t2 - t1).num_seconds() < 120 {
                    return;
                }
            }
        }
    }
    list.push(HistoryPoint {
        ts: ts.to_string(),
        primary_used: rounded,
    });
    if list.len() > 48 {
        let excess = list.len() - 48;
        list.drain(0..excess);
    }
}

pub fn save_history(store: &HistoryStore) {
    let dir = app_config_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(data) = serde_json::to_string(store) {
        let tmp = dir.join("history.json.tmp");
        if fs::write(&tmp, data).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
            }
            let target = history_file_path();
            let _ = fs::rename(&tmp, &target).or_else(|_| {
                let _ = fs::remove_file(&target);
                fs::rename(&tmp, &target)
            });
        }
    }
}
