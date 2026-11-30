use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, CreditInfo, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, home_join, iso_from_unix_secs, read_json_file, ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "codex",
    name: "OpenAI Codex / ChatGPT",
    short_name: "Codex",
    category: ProviderCategory::Subscription,
    accent_color: "#10b981",
    setup_hint_tr: "Codex CLI ile giriş yapın (`codex login`) — `~/.codex/auth.json` otomatik algılanır. İsterseniz manuel OAuth erişim jetonu da girebilirsiniz.",
    setup_hint_en: "Sign in with Codex CLI (`codex login`) — `~/.codex/auth.json` is detected automatically, or paste a manual OAuth access token.",
    docs_url: "https://chatgpt.com/codex/settings/usage",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![
        AuthFieldDef {
            key: "api_key".into(),
            label_tr: "OAuth Erişim Jetonu (İsteğe Bağlı)".into(),
            label_en: "OAuth Access Token (Optional)".into(),
            placeholder_tr: "Otomatik algılamayı geçersiz kılmak için yapıştırın".into(),
            placeholder_en: "Paste to override auto-detection".into(),
            secret: true,
            required: false,
            options: vec![],
        },
        AuthFieldDef {
            key: "secondary_value".into(),
            label_tr: "ChatGPT Account ID (İsteğe Bağlı)".into(),
            label_en: "ChatGPT Account ID (Optional)".into(),
            placeholder_tr: "Hesap kimliği (Workspace/Team için)".into(),
            placeholder_en: "Account ID (for Workspace/Team plans)".into(),
            secret: false,
            required: false,
            options: vec![],
        },
    ]
}

fn resolve_token(saved: Option<&ProviderSecretConfig>) -> Option<(String, Option<String>, &'static str, String)> {
    if let Some(cfg) = saved {
        if let Some(k) = cfg.api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let acc = cfg.secondary_value.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
            return Some((k.to_string(), acc, "manual", "Manual Token".to_string()));
        }
    }
    let path = std::env::var("CODEX_HOME")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|dir| std::path::PathBuf::from(dir).join("auth.json"))
        .filter(|p| p.exists())
        .or_else(|| home_join(".codex/auth.json"))?;
    let source_label = if std::env::var("CODEX_HOME").ok().filter(|s| !s.trim().is_empty()).is_some()
        && path.starts_with(std::env::var("CODEX_HOME").unwrap_or_default().trim())
    {
        "$CODEX_HOME/auth.json"
    } else {
        "~/.codex/auth.json"
    };
    let json = read_json_file(&path)?;
    let tokens = json.get("tokens")?;
    let access = tokens.get("access_token")?.as_str()?.trim();
    if access.is_empty() {
        return None;
    }
    let account_id = tokens
        .get("account_id")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Some((access.to_string(), account_id, "auto", source_label.to_string()))
}

fn capitalize_plan(raw: &str) -> String {
    let mut c = raw.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some((token, account_id, source, source_detail)) = resolve_token(saved) else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    let mut req = client
        .get("https://chatgpt.com/backend-api/wham/usage")
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "application/json");
    if let Some(acc) = account_id {
        req = req.header("ChatGPT-Account-Id", acc);
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            snap.status = ProviderStatus::Error;
            snap.error = Some(format_reqwest_error(&e));
            return snap;
        }
    };

    let code = resp.status();
    if code.as_u16() == 401 || code.as_u16() == 403 {
        snap.status = ProviderStatus::AuthExpired;
        snap.error = Some("Session expired — run `codex login` to refresh credentials".into());
        return snap;
    }
    if !code.is_success() {
        snap.status = ProviderStatus::Error;
        snap.error = Some(format!("HTTP {}", code.as_u16()));
        return snap;
    }

    let body: Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => {
            snap.status = ProviderStatus::Error;
            snap.error = Some(format!("Invalid response: {e}"));
            return snap;
        }
    };

    if let Some(plan) = body.get("plan_type").and_then(|v| v.as_str()) {
        snap.plan = Some(format!("ChatGPT {}", capitalize_plan(plan)));
    }

    let mut windows = Vec::new();
    if let Some(rl) = body.get("rate_limit") {
        if let Some(pw) = rl.get("primary_window").filter(|v| v.is_object()) {
            if let Some(used) = pw.get("used_percent").and_then(|v| v.as_f64()) {
                let reset_at = pw.get("reset_at").and_then(|v| v.as_i64()).and_then(iso_from_unix_secs);
                let reset_after = pw.get("reset_after_seconds").and_then(|v| v.as_i64());
                let win_secs = pw.get("limit_window_seconds").and_then(|v| v.as_i64());
                let label = match win_secs {
                    Some(s) if s >= 14400 && s <= 21600 => "5-Hour Session",
                    Some(s) if s >= 86400 => "Daily / Multi-Day",
                    _ => "Primary Window",
                };
                windows.push(QuotaWindow::from_used(
                    "primary",
                    label,
                    used,
                    reset_at,
                    reset_after,
                    win_secs,
                    None,
                    "Codex kısa dönem (5 saatlik) kullanım penceresi yüzdesi.",
                    "Codex short-term (5-hour rolling) usage window percentage.",
                ));
            }
        }
        if let Some(sw) = rl.get("secondary_window").filter(|v| v.is_object()) {
            if let Some(used) = sw.get("used_percent").and_then(|v| v.as_f64()) {
                let reset_at = sw.get("reset_at").and_then(|v| v.as_i64()).and_then(iso_from_unix_secs);
                let reset_after = sw.get("reset_after_seconds").and_then(|v| v.as_i64());
                let win_secs = sw.get("limit_window_seconds").and_then(|v| v.as_i64());
                windows.push(QuotaWindow::from_used(
                    "secondary",
                    "Weekly Limit",
                    used,
                    reset_at,
                    reset_after,
                    win_secs,
                    None,
                    "Codex haftalık toplam kota kullanım oranı.",
                    "Codex 7-day rolling quota utilization.",
                ));
            }
        }
    }

    if let Some(cr) = body.get("code_review_rate_limit").and_then(|v| v.get("primary_window")).filter(|v| v.is_object()) {
        if let Some(used) = cr.get("used_percent").and_then(|v| v.as_f64()) {
            let reset_at = cr.get("reset_at").and_then(|v| v.as_i64()).and_then(iso_from_unix_secs);
            let reset_after = cr.get("reset_after_seconds").and_then(|v| v.as_i64());
            let win_secs = cr.get("limit_window_seconds").and_then(|v| v.as_i64());
            windows.push(QuotaWindow::from_used(
                "code_review",
                "Code Review",
                used,
                reset_at,
                reset_after,
                win_secs,
                None,
                "Codex otomatik kod inceleme (PR review) haftalık kullanım kotası.",
                "Codex automated code review weekly usage quota.",
            ));
        }
    }

    if let Some(cred) = body.get("credits") {
        let has = cred.get("has_credits").and_then(|v| v.as_bool()).unwrap_or(false);
        let unlimited = cred.get("unlimited").and_then(|v| v.as_bool()).unwrap_or(false);
        let bal = cred.get("balance")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()));
        if has || unlimited || bal.unwrap_or(0.0) > 0.0 {
            snap.credits = Some(CreditInfo {
                currency: "USD".into(),
                balance: bal,
                used: None,
                limit: None,
                note: if unlimited { Some("Unlimited".into()) } else { None },
            });
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
