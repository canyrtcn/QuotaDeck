use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, CreditInfo, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, home_join, read_json_file, seconds_until_iso, ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "command_code",
    name: "Command Code",
    short_name: "Command Code",
    category: ProviderCategory::CodingPlan,
    accent_color: "#14b8a6",
    setup_hint_tr: "Command Code oturum jetonunuzu / API anahtarınızı girin. `~/.commandcode/config.json` veya `COMMAND_CODE_API_KEY` varsa otomatik algılanır.",
    setup_hint_en: "Enter your Command Code API key / session token. Auto-detects `~/.commandcode/config.json` or `COMMAND_CODE_API_KEY`.",
    docs_url: "https://commandcode.ai",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "Command Code API Anahtarı / Jetonu".into(),
        label_en: "Command Code API Key / Token".into(),
        placeholder_tr: "Command Code erişim jetonu".into(),
        placeholder_en: "Command Code access token".into(),
        secret: true,
        required: true,
        options: vec![],
    }]
}

fn resolve_key(saved: Option<&ProviderSecretConfig>) -> Option<(String, &'static str, String)> {
    if let Some(k) = saved.and_then(|s| s.api_key.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
        return Some((k.to_string(), "manual", "Manual Token".into()));
    }
    for rel in [".commandcode/config.json", ".config/commandcode/config.json", ".commandcode/auth.json"] {
        if let Some(p) = home_join(rel) {
            if let Some(json) = read_json_file(&p) {
                if let Some(k) = json.get("token")
                    .or_else(|| json.get("access_token"))
                    .or_else(|| json.get("apiKey"))
                    .or_else(|| json.get("api_key"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return Some((k.to_string(), "auto", format!("~/{rel}")));
                }
            }
        }
    }
    if let Ok(v) = std::env::var("COMMAND_CODE_API_KEY") {
        if !v.trim().is_empty() {
            return Some((v.trim().to_string(), "env", "ENV:COMMAND_CODE_API_KEY".into()));
        }
    }
    None
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some((token, source, source_detail)) = resolve_key(saved) else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    let mut last_err: Option<String> = None;
    for url in [
        "https://api.commandcode.ai/internal/usage",
        "https://api.commandcode.ai/v1/billing/credits",
    ] {
        let resp = match client
            .get(url)
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/json")
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                last_err = Some(format_reqwest_error(&e));
                continue;
            }
        };

        let code = resp.status();
        if code.as_u16() == 401 || code.as_u16() == 403 {
            snap.status = ProviderStatus::AuthExpired;
            snap.error = Some("Invalid or expired Command Code token".into());
            return snap;
        }
        if !code.is_success() {
            last_err = Some(format!("HTTP {}", code.as_u16()));
            continue;
        }

        if let Ok(body) = resp.json::<Value>().await {
            let mut windows = Vec::new();
            if let Some(plan) = body.get("plan").or_else(|| body.get("tier")).and_then(|v| v.as_str()) {
                snap.plan = Some(plan.to_string());
            }
            let used = body.get("used").or_else(|| body.get("credits_used")).and_then(|v| v.as_f64());
            let limit = body.get("limit").or_else(|| body.get("credits_limit")).and_then(|v| v.as_f64());
            let balance = body.get("balance").or_else(|| body.get("remaining")).and_then(|v| v.as_f64());
            let reset_at = body.get("reset_at").or_else(|| body.get("resetsAt")).and_then(|v| v.as_str()).map(String::from);
            let reset_after = reset_at.as_deref().and_then(seconds_until_iso);

            if let (Some(u), Some(l)) = (used, limit) {
                if l > 0.0 {
                    windows.push(QuotaWindow::from_used(
                        "usage",
                        "Plan Usage",
                        (u / l) * 100.0,
                        reset_at.clone(),
                        reset_after,
                        None,
                        Some(format!("{u:.2} / {l:.2}")),
                        "Command Code abonelik / kredi kullanım oranı.",
                        "Command Code subscription / credit usage ratio.",
                    ));
                }
            }
            if balance.is_some() || used.is_some() {
                snap.credits = Some(CreditInfo {
                    currency: "USD".into(),
                    balance,
                    used,
                    limit,
                    note: None,
                });
            }
            snap.status = if windows.is_empty() {
                ProviderStatus::Ok
            } else {
                ProviderSnapshot::compute_status_from_windows(&windows)
            };
            snap.windows = windows;
            return snap;
        }
    }

    snap.status = ProviderStatus::Error;
    snap.error = last_err.or_else(|| Some("Could not query Command Code usage API".into()));
    snap
}
