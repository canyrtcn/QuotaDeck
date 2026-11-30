pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod command_code;
pub mod copilot;
pub mod cursor;
pub mod deepseek;
pub mod gemini_cli;
pub mod helpers;
pub mod kimi;
pub mod minimax;
pub mod opencode;
pub mod openrouter;
pub mod qwen_code;
pub mod zai;

use crate::http::build_client;
use crate::models::{PersistedConfig, ProviderSnapshot, ProviderStatus};
use crate::storage::{load_history, record_history, save_history};

fn is_enabled(cfg: &PersistedConfig, id: &str) -> bool {
    *cfg.settings.enabled_providers.get(id).unwrap_or(&true)
}

pub async fn fetch_single(cfg: &PersistedConfig, provider_id: &str) -> Result<ProviderSnapshot, String> {
    let client = build_client(cfg.settings.allow_insecure_tls)?;
    let en = is_enabled(cfg, provider_id);
    let saved = cfg.credentials.get(provider_id);

    let mut snap = match provider_id {
        "codex" => codex::fetch(&client, en, saved).await,
        "claude" => claude::fetch(&client, en, saved).await,
        "antigravity" => antigravity::fetch(en, saved).await,
        "copilot" => copilot::fetch(&client, en, saved).await,
        "cursor" => cursor::fetch(&client, en, saved).await,
        "zai" => zai::fetch(&client, en, saved).await,
        "kimi" => kimi::fetch(&client, en, saved).await,
        "minimax" => minimax::fetch(&client, en, saved).await,
        "command_code" => command_code::fetch(&client, en, saved).await,
        "gemini_cli" => gemini_cli::fetch(&client, en, saved).await,
        "qwen_code" => qwen_code::fetch(en, saved).await,
        "opencode" => opencode::fetch(&client, en, saved).await,
        "openrouter" => openrouter::fetch(&client, en, saved).await,
        "deepseek" => deepseek::fetch(&client, en, saved).await,
        other => return Err(format!("Unknown provider: {other}")),
    };

    let mut history = load_history();
    if let Some(first) = snap.windows.first() {
        if matches!(snap.status, ProviderStatus::Ok | ProviderStatus::Warning | ProviderStatus::Critical) {
            record_history(&mut history, &snap.id, &snap.updated_at, first.used_percent);
            save_history(&history);
        }
    }
    snap.history = history.get(&snap.id).cloned().unwrap_or_default();
    Ok(snap)
}

pub async fn fetch_all(cfg: &PersistedConfig) -> Result<Vec<ProviderSnapshot>, String> {
    let client = build_client(cfg.settings.allow_insecure_tls)?;

    let (
        s_codex,
        s_claude,
        s_agy,
        s_copilot,
        s_cursor,
        s_zai,
        s_kimi,
        s_minimax,
        s_cmd,
        s_gemini,
        s_qwen,
        s_opencode,
        s_openrouter,
        s_deepseek,
    ) = tokio::join!(
        codex::fetch(&client, is_enabled(cfg, "codex"), cfg.credentials.get("codex")),
        claude::fetch(&client, is_enabled(cfg, "claude"), cfg.credentials.get("claude")),
        antigravity::fetch(is_enabled(cfg, "antigravity"), cfg.credentials.get("antigravity")),
        copilot::fetch(&client, is_enabled(cfg, "copilot"), cfg.credentials.get("copilot")),
        cursor::fetch(&client, is_enabled(cfg, "cursor"), cfg.credentials.get("cursor")),
        zai::fetch(&client, is_enabled(cfg, "zai"), cfg.credentials.get("zai")),
        kimi::fetch(&client, is_enabled(cfg, "kimi"), cfg.credentials.get("kimi")),
        minimax::fetch(&client, is_enabled(cfg, "minimax"), cfg.credentials.get("minimax")),
        command_code::fetch(&client, is_enabled(cfg, "command_code"), cfg.credentials.get("command_code")),
        gemini_cli::fetch(&client, is_enabled(cfg, "gemini_cli"), cfg.credentials.get("gemini_cli")),
        qwen_code::fetch(is_enabled(cfg, "qwen_code"), cfg.credentials.get("qwen_code")),
        opencode::fetch(&client, is_enabled(cfg, "opencode"), cfg.credentials.get("opencode")),
        openrouter::fetch(&client, is_enabled(cfg, "openrouter"), cfg.credentials.get("openrouter")),
        deepseek::fetch(&client, is_enabled(cfg, "deepseek"), cfg.credentials.get("deepseek")),
    );

    let mut list = vec![
        s_codex,
        s_claude,
        s_agy,
        s_copilot,
        s_cursor,
        s_zai,
        s_kimi,
        s_minimax,
        s_cmd,
        s_gemini,
        s_qwen,
        s_opencode,
        s_openrouter,
        s_deepseek,
    ];

    let mut history = load_history();
    let mut history_changed = false;
    for snap in &mut list {
        if let Some(first) = snap.windows.first() {
            if matches!(snap.status, ProviderStatus::Ok | ProviderStatus::Warning | ProviderStatus::Critical) {
                record_history(&mut history, &snap.id, &snap.updated_at, first.used_percent);
                history_changed = true;
            }
        }
        snap.history = history.get(&snap.id).cloned().unwrap_or_default();
    }
    if history_changed {
        save_history(&history);
    }

    Ok(list)
}
