use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, CreditInfo, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{base_snapshot, read_opencode_auth_key, ProviderMeta};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "openrouter",
    name: "OpenRouter",
    short_name: "OpenRouter",
    category: ProviderCategory::ApiCredits,
    accent_color: "#0ea5e9",
    setup_hint_tr: "OpenRouter API anahtarınızı girin (`sk-or-...`). `OPENROUTER_API_KEY` veya OpenCode yapılandırması varsa otomatik algılanır.",
    setup_hint_en: "Enter your OpenRouter API key (`sk-or-...`). Auto-detects `OPENROUTER_API_KEY` or OpenCode auth.",
    docs_url: "https://openrouter.ai/settings/credits",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "OpenRouter API Anahtarı".into(),
        label_en: "OpenRouter API Key".into(),
        placeholder_tr: "sk-or-v1-...".into(),
        placeholder_en: "sk-or-v1-...".into(),
        secret: true,
        required: true,
        options: vec![],
    }]
}

fn resolve_key(saved: Option<&ProviderSecretConfig>) -> Option<(String, &'static str, String)> {
    if let Some(k) = saved.and_then(|s| s.api_key.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
        return Some((k.to_string(), "manual", "Manual API Key".into()));
    }
    if let Ok(v) = std::env::var("OPENROUTER_API_KEY") {
        if !v.trim().is_empty() {
            return Some((v.trim().to_string(), "env", "ENV:OPENROUTER_API_KEY".into()));
        }
    }
    if let Some((k, src)) = read_opencode_auth_key("openrouter") {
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

    let auth_header = format!("Bearer {api_key}");
    let credits_fut = client
        .get("https://openrouter.ai/api/v1/credits")
        .header("Authorization", &auth_header)
        .header("Accept", "application/json")
        .send();
    let key_fut = client
        .get("https://openrouter.ai/api/v1/key")
        .header("Authorization", &auth_header)
        .header("Accept", "application/json")
        .send();

    let (credits_res, key_res) = tokio::join!(credits_fut, key_fut);

    let credits_resp = match credits_res {
        Ok(r) => r,
        Err(e) => {
            snap.status = ProviderStatus::Error;
            snap.error = Some(format_reqwest_error(&e));
            return snap;
        }
    };

    let code = credits_resp.status();
    if code.as_u16() == 401 || code.as_u16() == 403 {
        snap.status = ProviderStatus::AuthExpired;
        snap.error = Some("Invalid OpenRouter API key".into());
        return snap;
    }
    if !code.is_success() {
        snap.status = ProviderStatus::Error;
        snap.error = Some(format!("HTTP {}", code.as_u16()));
        return snap;
    }

    let credits_body: Value = match credits_resp.json().await {
        Ok(v) => v,
        Err(e) => {
            snap.status = ProviderStatus::Error;
            snap.error = Some(format!("Invalid response: {e}"));
            return snap;
        }
    };

    let cdata = credits_body.get("data").unwrap_or(&credits_body);
    let total_credits = cdata.get("total_credits").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let total_usage = cdata.get("total_usage").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let remaining = (total_credits - total_usage).max(0.0);

    let key_data: Option<Value> = match key_res {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };
    let kd = key_data.as_ref().and_then(|v| v.get("data"));
    let is_free = kd.and_then(|d| d.get("is_free_tier")).and_then(|v| v.as_bool()).unwrap_or(total_credits <= 0.0);
    let key_limit = kd.and_then(|d| d.get("limit")).and_then(|v| v.as_f64());
    let usage_daily = kd.and_then(|d| d.get("usage_daily")).and_then(|v| v.as_f64());
    let usage_monthly = kd.and_then(|d| d.get("usage_monthly")).and_then(|v| v.as_f64());

    snap.plan = Some(if is_free { "Free Tier".into() } else { "Pay-as-you-go".into() });

    let mut note_parts = Vec::new();
    if let Some(d) = usage_daily {
        note_parts.push(format!("Today ${d:.3}"));
    }
    if let Some(m) = usage_monthly {
        note_parts.push(format!("Month ${m:.3}"));
    }
    let note = if note_parts.is_empty() { None } else { Some(note_parts.join(" · ")) };

    snap.credits = Some(CreditInfo {
        currency: "USD".into(),
        balance: Some(remaining),
        used: Some(total_usage),
        limit: key_limit.or(if total_credits > 0.0 { Some(total_credits) } else { None }),
        note,
    });

    let mut windows = Vec::new();
    if total_credits > 0.0 {
        let used_pct = (total_usage / total_credits) * 100.0;
        windows.push(QuotaWindow::from_used(
            "credits",
            "Credit Balance",
            used_pct,
            None,
            None,
            None,
            Some(format!("${remaining:.2} left of ${total_credits:.2}")),
            "OpenRouter toplam yüklenen krediye göre harcanan oran.",
            "Ratio of spent OpenRouter credits against total deposited credits.",
        ));
    } else if let Some(lim) = key_limit {
        if lim > 0.0 {
            let key_usage = kd.and_then(|d| d.get("usage")).and_then(|v| v.as_f64()).unwrap_or(total_usage);
            windows.push(QuotaWindow::from_used(
                "key_limit",
                "API Key Limit",
                (key_usage / lim) * 100.0,
                None,
                None,
                None,
                Some(format!("${key_usage:.3} / ${lim:.2}")),
                "Bu OpenRouter API anahtarına atanmış harcama limiti.",
                "Configured spending cap on this OpenRouter API key.",
            ));
        }
    }

    snap.status = if !windows.is_empty() {
        ProviderSnapshot::compute_status_from_windows(&windows)
    } else {
        ProviderStatus::Ok
    };
    snap.windows = windows;
    snap
}
