use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, ProviderCategory, ProviderSecretConfig, ProviderSnapshot, ProviderStatus,
    QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, read_opencode_auth_key, seconds_until_iso, ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";
const GO_USAGE_URL: &str = "https://opencode.ai/zen/go/v1/usage";

pub const META: ProviderMeta = ProviderMeta {
    id: "opencode",
    name: "OpenCode (Go / Zen)",
    short_name: "OpenCode",
    category: ProviderCategory::CodingPlan,
    accent_color: "#f43f5e",
    setup_hint_tr: "OpenCode Go API anahtarınızı (`sk-...`) girin veya yerel OpenCode oturumunu (`~/.local/share/opencode/auth.json` / `OPENCODE_GO_API_KEY`) kullanın. Canlı 5 saatlik, haftalık ve aylık kullanım yüzdeleri otomatik okunur.",
    setup_hint_en: "Enter your OpenCode Go API key (`sk-...`) or use local OpenCode auth (`~/.local/share/opencode/auth.json` / `OPENCODE_GO_API_KEY`). Reads live 5-hour, weekly, and monthly quota percentages.",
    docs_url: "https://opencode.ai/zen",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "OpenCode Go API Anahtarı".into(),
        label_en: "OpenCode Go API Key".into(),
        placeholder_tr: "sk-...".into(),
        placeholder_en: "sk-...".into(),
        secret: true,
        required: false,
        options: vec![],
    }]
}

pub(crate) fn parse_go_usage_json(body: &Value) -> Vec<QuotaWindow> {
    let Some(usage) = body.get("usage").and_then(|v| v.as_object()) else {
        return Vec::new();
    };

    let specs: [(&str, &str, f64, i64, &str, &str); 3] = [
        (
            "rolling",
            "5-Hour Rolling",
            12.0,
            18_000,
            "OpenCode Go 5 saatlik kayan kota kullanım yüzdesi ($12 limit).",
            "OpenCode Go 5-hour rolling quota utilization ($12 allowance).",
        ),
        (
            "weekly",
            "Weekly Limit",
            30.0,
            604_800,
            "OpenCode Go haftalık kota kullanım yüzdesi ($30 limit).",
            "OpenCode Go weekly rolling quota utilization ($30 allowance).",
        ),
        (
            "monthly",
            "Monthly Limit",
            60.0,
            2_592_000,
            "OpenCode Go aylık kayan kota kullanım yüzdesi ($60 limit).",
            "OpenCode Go monthly rolling quota utilization ($60 allowance).",
        ),
    ];

    let mut windows = Vec::new();
    for (key, label, limit_usd, win_secs, tip_tr, tip_en) in specs {
        let Some(entry) = usage.get(key).and_then(|v| v.as_object()) else {
            continue;
        };
        let Some(used_pct) = entry.get("percent").and_then(|v| v.as_f64()) else {
            continue;
        };
        let reset_at = entry
            .get("resetsAt")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with("1970-"))
            .map(String::from);
        let reset_after = reset_at.as_deref().and_then(seconds_until_iso);
        let spent_est = (used_pct.clamp(0.0, 100.0) * limit_usd) / 100.0;
        let detail = Some(format!("~${spent_est:.2} / ${limit_usd:.0}"));

        windows.push(QuotaWindow::from_used(
            format!("opencode_{key}"),
            label,
            used_pct,
            reset_at,
            reset_after,
            Some(win_secs),
            detail,
            tip_tr,
            tip_en,
        ));
    }
    windows
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());

    let manual_key = saved
        .and_then(|s| s.api_key.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|k| (k.to_string(), "manual", "Manual API Key".to_string()));

    let detected_go = read_opencode_auth_key("opencode-go")
        .map(|(k, src)| (k, "auto", src));
    let detected_zen = read_opencode_auth_key("opencode")
        .map(|(k, src)| (k, "auto", src));

    let env_key = std::env::var("OPENCODE_GO_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|k| (k.trim().to_string(), "env", "ENV:OPENCODE_GO_API_KEY".to_string()))
        .or_else(|| {
            std::env::var("OPENCODE_API_KEY")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|k| (k.trim().to_string(), "env", "ENV:OPENCODE_API_KEY".to_string()))
        });

    let Some((api_key, src, detail)) = manual_key
        .or(detected_go)
        .or(detected_zen)
        .or(env_key)
    else {
        return snap;
    };

    snap.configured = true;
    snap.source = src.to_string();
    snap.source_detail = Some(detail);
    snap.plan = Some("OpenCode Go".into());

    let resp = match client
        .get(GO_USAGE_URL)
        .header("Authorization", format!("Bearer {api_key}"))
        .header("User-Agent", CHROME_UA)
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
        snap.error = Some(
            "OpenCode Go key rejected (401/403) — verify your sk-... Go API key".into(),
        );
        return snap;
    }
    if !code.is_success() {
        snap.status = ProviderStatus::Error;
        snap.error = Some(format!("OpenCode Go usage endpoint returned HTTP {}", code.as_u16()));
        return snap;
    }

    let body: Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => {
            snap.status = ProviderStatus::Error;
            snap.error = Some(format!("Invalid OpenCode usage JSON: {e}"));
            return snap;
        }
    };

    let windows = parse_go_usage_json(&body);
    if windows.is_empty() {
        snap.status = ProviderStatus::Error;
        snap.error = Some("OpenCode Go usage response contained no rolling/weekly/monthly windows".into());
        return snap;
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
