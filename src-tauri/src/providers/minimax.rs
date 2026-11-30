use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, AuthFieldOption, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, iso_from_unix_ms, read_opencode_auth_key, ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "minimax",
    name: "MiniMax Coding Plan",
    short_name: "MiniMax",
    category: ProviderCategory::CodingPlan,
    accent_color: "#f59e0b",
    setup_hint_tr: "MiniMax Coding Plan API anahtarınızı (`sk-cp-...`) girin veya `MINIMAX_API_KEY` ortam değişkenini ayarlayın.",
    setup_hint_en: "Enter your MiniMax Coding Plan API key (`sk-cp-...`) or set the `MINIMAX_API_KEY` environment variable.",
    docs_url: "https://platform.minimax.io/user-center/payment/coding-plan",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![
        AuthFieldDef {
            key: "api_key".into(),
            label_tr: "MiniMax Coding Plan API Anahtarı".into(),
            label_en: "MiniMax Coding Plan API Key".into(),
            placeholder_tr: "sk-cp-...".into(),
            placeholder_en: "sk-cp-...".into(),
            secret: true,
            required: true,
            options: vec![],
        },
        AuthFieldDef {
            key: "secondary_value".into(),
            label_tr: "Bölge / Uç Nokta".into(),
            label_en: "Region / Endpoint".into(),
            placeholder_tr: "global".into(),
            placeholder_en: "global".into(),
            secret: false,
            required: false,
            options: vec![
                AuthFieldOption {
                    value: "global".into(),
                    label_tr: "Global (api.minimax.io)".into(),
                    label_en: "Global (api.minimax.io)".into(),
                },
                AuthFieldOption {
                    value: "cn".into(),
                    label_tr: "Çin (api.minimaxi.com)".into(),
                    label_en: "China (api.minimaxi.com)".into(),
                },
            ],
        },
    ]
}

fn resolve_key(saved: Option<&ProviderSecretConfig>) -> Option<(String, String, &'static str, String)> {
    let region = saved
        .and_then(|s| s.secondary_value.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("global")
        .to_string();
    if let Some(k) = saved.and_then(|s| s.api_key.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
        return Some((k.to_string(), region, "manual", "Manual API Key".into()));
    }
    if let Ok(v) = std::env::var("MINIMAX_API_KEY") {
        if !v.trim().is_empty() {
            return Some((v.trim().to_string(), region, "env", "ENV:MINIMAX_API_KEY".into()));
        }
    }
    if let Some((k, src)) = read_opencode_auth_key("minimax") {
        return Some((k, region, "auto", src));
    }
    None
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some((api_key, region, source, source_detail)) = resolve_key(saved) else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    let url = if region == "cn" {
        "https://api.minimaxi.com/v1/api/openplatform/coding_plan/remains"
    } else {
        "https://api.minimax.io/v1/api/openplatform/coding_plan/remains"
    };

    let resp = match client
        .get(url)
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Content-Type", "application/json")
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
        snap.error = Some("Invalid MiniMax API key".into());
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

    if let Some(base_resp) = body.get("base_resp") {
        let sc = base_resp.get("status_code").and_then(|v| v.as_i64()).unwrap_or(0);
        if sc != 0 {
            let sm = base_resp.get("status_msg").and_then(|v| v.as_str()).unwrap_or("MiniMax API error");
            snap.status = ProviderStatus::Error;
            snap.error = Some(format!("{sm} (code {sc})"));
            return snap;
        }
    }

    snap.plan = Some("Coding Plan".into());
    let mut windows = Vec::new();

    if let Some(arr) = body.get("model_remains").and_then(|v| v.as_array()) {
        if let Some(first) = arr.first() {
            let total = first.get("current_interval_total_count").and_then(|v| v.as_f64()).unwrap_or(0.0);
            // Note: MiniMax API field `current_interval_usage_count` actually reports REMAINING count in some versions;
            // calculate carefully using total & remaining heuristics.
            let raw_val = first.get("current_interval_usage_count").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if total > 0.0 {
                // MiniMax's documented quirk: current_interval_usage_count is remaining prompts in interval
                let rem_pct = (raw_val / total) * 100.0;
                let used_cnt = (total - raw_val).max(0.0);
                let end_ms = first.get("end_time").and_then(|v| v.as_i64());
                let rem_secs = first.get("remains_time").and_then(|v| v.as_i64()).map(|ms| if ms > 100_000 { ms / 1000 } else { ms });
                windows.push(QuotaWindow::from_remaining(
                    "interval_5h",
                    "5-Hour Window",
                    rem_pct,
                    end_ms.and_then(iso_from_unix_ms),
                    rem_secs,
                    Some(18_000),
                    Some(format!("{:.0} / {:.0} used", used_cnt, total)),
                    "MiniMax Coding Plan 5 saatlik pencere prompt kotası.",
                    "MiniMax Coding Plan 5-hour rolling prompt quota.",
                ));
            }

            let wk_total = first.get("current_weekly_total_count").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let wk_val = first.get("current_weekly_usage_count").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if wk_total > 0.0 {
                let rem_pct = (wk_val / wk_total) * 100.0;
                let used_cnt = (wk_total - wk_val).max(0.0);
                let wk_end_ms = first.get("weekly_end_time").and_then(|v| v.as_i64());
                let wk_rem_secs = first.get("weekly_remains_time").and_then(|v| v.as_i64()).map(|ms| if ms > 100_000 { ms / 1000 } else { ms });
                windows.push(QuotaWindow::from_remaining(
                    "weekly",
                    "Weekly Limit",
                    rem_pct,
                    wk_end_ms.and_then(iso_from_unix_ms),
                    wk_rem_secs,
                    Some(604_800),
                    Some(format!("{:.0} / {:.0} used", used_cnt, wk_total)),
                    "MiniMax Coding Plan haftalık toplam prompt kotası.",
                    "MiniMax Coding Plan weekly overall prompt quota.",
                ));
            }
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
