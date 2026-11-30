use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, CreditInfo, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus,
};
use crate::providers::helpers::{base_snapshot, read_opencode_auth_key, ProviderMeta};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "deepseek",
    name: "DeepSeek API",
    short_name: "DeepSeek",
    category: ProviderCategory::ApiCredits,
    accent_color: "#2563eb",
    setup_hint_tr: "DeepSeek API anahtarınızı girin (`sk-...`) veya `DEEPSEEK_API_KEY` ortam değişkeni tanımlayın.",
    setup_hint_en: "Enter your DeepSeek API key (`sk-...`) or set the `DEEPSEEK_API_KEY` environment variable.",
    docs_url: "https://platform.deepseek.com/usage",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "DeepSeek API Anahtarı".into(),
        label_en: "DeepSeek API Key".into(),
        placeholder_tr: "sk-...".into(),
        placeholder_en: "sk-...".into(),
        secret: true,
        required: true,
        options: vec![],
    }]
}

fn resolve_key(saved: Option<&ProviderSecretConfig>) -> Option<(String, &'static str, String)> {
    if let Some(k) = saved.and_then(|s| s.api_key.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
        return Some((k.to_string(), "manual", "Manual API Key".into()));
    }
    if let Ok(v) = std::env::var("DEEPSEEK_API_KEY") {
        if !v.trim().is_empty() {
            return Some((v.trim().to_string(), "env", "ENV:DEEPSEEK_API_KEY".into()));
        }
    }
    if let Some((k, src)) = read_opencode_auth_key("deepseek") {
        return Some((k, "auto", src));
    }
    None
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some((api_key, source, source_detail)) = resolve_key(saved) else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    let resp = match client
        .get("https://api.deepseek.com/user/balance")
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Accept", "application/json")
        .send()
        .await
    {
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
        snap.error = Some("Invalid DeepSeek API key".into());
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

    let available = body.get("is_available").and_then(|v| v.as_bool()).unwrap_or(true);
    let info = body.get("balance_infos").and_then(|v| v.as_array()).and_then(|a| a.first());
    let currency = info
        .and_then(|i| i.get("currency"))
        .and_then(|v| v.as_str())
        .unwrap_or("USD")
        .to_string();
    let parse_f = |k: &str| {
        info.and_then(|i| i.get(k))
            .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
    };
    let total = parse_f("total_balance");
    let granted = parse_f("granted_balance");
    let topped = parse_f("topped_up_balance");

    snap.plan = Some("API Balance".into());
    let note = match (topped, granted) {
        (Some(t), Some(g)) if g > 0.0 => Some(format!("Topped {t:.2} + Granted {g:.2} {currency}")),
        _ => None,
    };
    snap.credits = Some(CreditInfo {
        currency,
        balance: total,
        used: None,
        limit: None,
        note,
    });
    snap.status = if !available || total.unwrap_or(1.0) <= 0.0 {
        ProviderStatus::Critical
    } else if total.unwrap_or(10.0) < 2.0 {
        ProviderStatus::Warning
    } else {
        ProviderStatus::Ok
    };
    snap
}
