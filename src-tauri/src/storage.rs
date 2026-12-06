use crate::models::{HistoryPoint, PersistedConfig};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

static STORAGE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn storage_lock() -> &'static Mutex<()> {
    STORAGE_LOCK.get_or_init(|| Mutex::new(()))
}

fn write_file_atomic(target: &Path, data: &str, private_unix: bool) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Invalid target path".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;

    #[cfg(unix)]
    if private_unix {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = private_unix;

    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.json");
    let tmp_path = parent.join(format!("{file_name}.tmp.{}.{seq}", std::process::id()));

    if let Err(e) = fs::write(&tmp_path, data) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to write temp file: {e}"));
    }

    #[cfg(unix)]
    if private_unix {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    let replaced = fs::rename(&tmp_path, target).or_else(|_| {
        let _ = fs::remove_file(target);
        fs::rename(&tmp_path, target)
    });
    if let Err(e) = replaced {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to replace file: {e}"));
    }
    Ok(())
}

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
    let _guard = storage_lock().lock().unwrap_or_else(|e| e.into_inner());
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<PersistedConfig>(&raw) {
            return cfg;
        }
    }
    PersistedConfig::default()
}

pub fn save_config(cfg: &PersistedConfig) -> Result<(), String> {
    let _guard = storage_lock().lock().unwrap_or_else(|e| e.into_inner());
    let path = config_file_path();
    let data = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    write_file_atomic(&path, &data, true)
}

pub type HistoryStore = HashMap<String, Vec<HistoryPoint>>;

pub fn load_history() -> HistoryStore {
    let _guard = storage_lock().lock().unwrap_or_else(|e| e.into_inner());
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
    let _guard = storage_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(data) = serde_json::to_string(store) {
        let target = history_file_path();
        let _ = write_file_atomic(&target, &data, true);
    }
}
