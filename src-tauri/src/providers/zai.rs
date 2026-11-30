use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, AuthFieldOption, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, iso_from_unix_ms, read_opencode_auth_key, seconds_until_iso, ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "zai",
    name: "Z.AI / GLM Coding Plan",
    short_name: "GLM / Z.AI",
    category: ProviderCategory::CodingPlan,
    accent_color: "#06b6d4",
    setup_hint_tr: "Z.AI (z.ai) veya BigModel (bigmodel.cn) Coding Plan API anahtarınızı girin veya `ZAI_API_KEY` ortam değişkeni tanımlayın.",
    setup_hint_en: "Enter your Z.AI (z.ai) or BigModel (bigmodel.cn) Coding Plan API key, or set the `ZAI_API_KEY` environment variable.",
    docs_url: "https://z.ai/manage-apikey/subscription",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![
        AuthFieldDef {
            key: "api_key".into(),
            label_tr: "Z.AI / BigModel API Anahtarı".into(),
            label_en: "Z.AI / BigModel API Key".into(),
            placeholder_tr: "GLM Coding Plan API anahtarınız".into(),
            placeholder_en: "Your GLM Coding Plan API key".into(),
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
                    label_tr: "Global (api.z.ai)".into(),
                    label_en: "Global (api.z.ai)".into(),
                },
                AuthFieldOption {
                    value: "cn".into(),
                    label_tr: "Çin (open.bigmodel.cn)".into(),
                    label_en: "China (open.bigmodel.cn)".into(),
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
    for env_name in ["ZAI_API_KEY", "ZHIPU_API_KEY", "BIGMODEL_API_KEY"] {
        if let Ok(v) = std::env::var(env_name) {
            if !v.trim().is_empty() {
                return Some((v.trim().to_string(), region, "env", format!("ENV:{env_name}")));
            }
        }
    }
    for oc_key in ["zai", "zhipu", "glm"] {
        if let Some((k, src)) = read_opencode_auth_key(oc_key) {
            return Some((k, region, "auto", src));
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
    let Some((api_key, region, source, source_detail)) = resolve_key(saved) else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    let url = if region == "cn" {
        "https://open.bigmodel.cn/api/monitor/usage/quota/limit"
    } else {
        "https://api.z.ai/api/monitor/usage/quota/limit"
    };

    let resp = match client
        .get(url)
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
        snap.error = Some("Invalid or unauthorized Z.AI / GLM API key".into());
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

    let data = body.get("data").unwrap_or(&body);
    if let Some(level) = data.get("level").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
        snap.plan = Some(format!("GLM Coding ({level})"));
    } else {
        snap.plan = Some("GLM Coding Plan".into());
    }

    let mut windows = Vec::new();
    if let Some(limits) = data.get("limits").and_then(|v| v.as_array()) {
        for (i, item) in limits.iter().enumerate() {
            let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("LIMIT");
            let unit = item.get("unit").and_then(|v| v.as_i64()).unwrap_or(0);
            let number = item.get("number").and_then(|v| v.as_i64()).unwrap_or(0);
            let pct = item
                .get("percentage")
                .and_then(|v| v.as_f64())
                .or_else(|| {
                    let cur = item.get("currentValue").and_then(|v| v.as_f64())?;
                    let tot = item.get("usage").and_then(|v| v.as_f64())?;
                    if tot > 0.0 { Some((cur / tot) * 100.0) } else { None }
                })
                .unwrap_or(0.0);

            let reset_at = item
                .get("nextResetTime")
                .and_then(|v| v.as_i64())
                .and_then(iso_from_unix_ms);
            let reset_after = reset_at.as_deref().and_then(seconds_until_iso);

            let (label, win_secs, tip_tr, tip_en) = if kind == "TOKENS_LIMIT" {
                if unit == 3 && number > 0 {
                    (
                        format!("{number}-Hour Tokens"),
                        Some(number * 3600),
                        "Z.AI / GLM Coding Plan kısa dönem token kotası.",
                        "Z.AI / GLM Coding Plan rolling short-term token quota.",
                    )
                } else if unit == 6 || number == 7 {
                    (
                        "Weekly Tokens".into(),
                        Some(604_800),
                        "Z.AI / GLM Coding Plan haftalık token kotası.",
                        "Z.AI / GLM Coding Plan weekly token quota.",
                    )
                } else {
                    (
                        "Token Quota".into(),
                        Some(18_000),
                        "Z.AI / GLM Coding Plan token kullanım kotası.",
                        "Z.AI / GLM Coding Plan token usage quota.",
                    )
                }
            } else if kind == "TIME_LIMIT" {
                (
                    "Monthly MCP / Tools".into(),
                    Some(2_592_000),
                    "Z.AI aylık Web Search / Reader / MCP araç kullanım kotası.",
                    "Z.AI monthly Web Search / Reader / MCP tool quota.",
                )
            } else {
                (
                    kind.to_string(),
                    None,
                    "Z.AI plan kullanım kotası.",
                    "Z.AI plan usage quota.",
                )
            };

            let detail = match (
                item.get("currentValue").and_then(|v| v.as_i64()),
                item.get("usage").and_then(|v| v.as_i64()),
            ) {
                (Some(cur), Some(tot)) if tot > 0 => Some(format!("{cur} / {tot}")),
                _ => None,
            };

            windows.push(QuotaWindow::from_used(
                format!("zai_{i}"),
                label,
                pct,
                reset_at,
                reset_after,
                win_secs,
                detail,
                tip_tr,
                tip_en,
            ));
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
