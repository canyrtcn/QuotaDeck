use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, CreditInfo, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, home_join, read_json_file, read_opencode_auth_key, seconds_until_iso,
    ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "kimi",
    name: "Kimi Code / Moonshot",
    short_name: "Kimi",
    category: ProviderCategory::CodingPlan,
    accent_color: "#ec4899",
    setup_hint_tr: "Kimi Code API anahtarınızı (`sk-kimi-...`) veya Moonshot API anahtarınızı girin. `~/.kimi-code/config.json` veya `KIMI_API_KEY` varsa otomatik algılanır.",
    setup_hint_en: "Enter your Kimi Code API key (`sk-kimi-...`) or Moonshot API key. Auto-detects `~/.kimi-code/config.json` or `KIMI_API_KEY`.",
    docs_url: "https://www.kimi.com/code/console",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "Kimi Code / Moonshot API Anahtarı".into(),
        label_en: "Kimi Code / Moonshot API Key".into(),
        placeholder_tr: "sk-kimi-... veya sk-...".into(),
        placeholder_en: "sk-kimi-... or sk-...".into(),
        secret: true,
        required: true,
        options: vec![],
    }]
}

fn resolve_key(saved: Option<&ProviderSecretConfig>) -> Option<(String, &'static str, String)> {
    if let Some(k) = saved.and_then(|s| s.api_key.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
        return Some((k.to_string(), "manual", "Manual API Key".into()));
    }
    if let Some(p) = home_join(".kimi-code/config.json") {
        if let Some(json) = read_json_file(&p) {
            if let Some(k) = json.get("api_key").or_else(|| json.get("apiKey")).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                return Some((k.to_string(), "auto", "~/.kimi-code/config.json".into()));
            }
        }
    }
    for env_name in ["KIMI_API_KEY", "KIMI_CODE_API_KEY", "MOONSHOT_API_KEY"] {
        if let Ok(v) = std::env::var(env_name) {
            if !v.trim().is_empty() {
                return Some((v.trim().to_string(), "env", format!("ENV:{env_name}")));
            }
        }
    }
    for oc_key in ["kimi", "moonshot"] {
        if let Some((k, src)) = read_opencode_auth_key(oc_key) {
            return Some((k, "auto", src));
        }
    }
    None
}

fn parse_kimi_num(v: Option<&Value>) -> Option<f64> {
    let val = v?;
    val.as_f64().or_else(|| val.as_str().and_then(|s| s.parse::<f64>().ok()))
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

    // Try Kimi Code subscription usage endpoint first
    let coding_resp = client
        .get("https://api.kimi.com/coding/v1/usages")
        .header("Authorization", format!("Bearer {api_key}"))
        .header("User-Agent", "KimiCLI/0.77")
        .header("Accept", "application/json")
        .send()
        .await;

    if let Ok(resp) = coding_resp {
        if resp.status().is_success() {
            if let Ok(body) = resp.json::<Value>().await {
                let mut windows = Vec::new();
                if let Some(u) = body.get("usage").filter(|v| v.is_object()) {
                    let lim = parse_kimi_num(u.get("limit")).unwrap_or(0.0);
                    let used = parse_kimi_num(u.get("used")).unwrap_or(0.0);
                    let rem = parse_kimi_num(u.get("remaining"));
                    let pct = if lim > 0.0 {
                        (used / lim) * 100.0
                    } else if let Some(r) = rem {
                        (100.0 - r).max(0.0)
                    } else {
                        0.0
                    };
                    let reset_at = u.get("resetTime").or_else(|| u.get("reset_at")).and_then(|v| v.as_str()).map(String::from);
                    let reset_after = reset_at.as_deref().and_then(seconds_until_iso);
                    let detail = if lim > 0.0 { Some(format!("{:.0} / {:.0}", used, lim)) } else { None };
                    windows.push(QuotaWindow::from_used(
                        "weekly",
                        "Weekly Limit",
                        pct,
                        reset_at,
                        reset_after,
                        Some(604_800),
                        detail,
                        "Kimi Code haftalık toplam kota kullanımı.",
                        "Kimi Code weekly overall quota usage.",
                    ));
                }
                if let Some(limits) = body.get("limits").and_then(|v| v.as_array()) {
                    for (idx, item) in limits.iter().enumerate() {
                        let detail_obj = item.get("detail").unwrap_or(item);
                        let lim = parse_kimi_num(detail_obj.get("limit")).unwrap_or(0.0);
                        let used = parse_kimi_num(detail_obj.get("used")).unwrap_or(0.0);
                        if lim <= 0.0 { continue; }
                        let pct = (used / lim) * 100.0;
                        let dur = item.get("window").and_then(|w| w.get("duration")).and_then(|v| v.as_i64());
                        let label = match dur {
                            Some(d) if d == 300 || d == 5 => "5-Hour Window".to_string(),
                            Some(d) => format!("Window ({d})"),
                            None => format!("Rate Window {}", idx + 1),
                        };
                        let reset_at = detail_obj.get("resetTime").and_then(|v| v.as_str()).map(String::from);
                        let reset_after = reset_at.as_deref().and_then(seconds_until_iso);
                        windows.push(QuotaWindow::from_used(
                            format!("kimi_lim_{idx}"),
                            label,
                            pct,
                            reset_at,
                            reset_after,
                            Some(18_000),
                            Some(format!("{:.0} / {:.0}", used, lim)),
                            "Kimi Code kısa dönem hız limiti penceresi.",
                            "Kimi Code rolling short-term rate window.",
                        ));
                    }
                }
                if !windows.is_empty() {
                    snap.plan = Some("Kimi Code".into());
                    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
                    snap.windows = windows;
                    return snap;
                }
            }
        }
    }

    // Fallback to Moonshot API balance endpoint
    let bal_resp = match client
        .get("https://api.moonshot.ai/v1/users/me/balance")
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

    let code = bal_resp.status();
    if code.as_u16() == 401 || code.as_u16() == 403 {
        snap.status = ProviderStatus::AuthExpired;
        snap.error = Some("Invalid Kimi / Moonshot API key".into());
        return snap;
    }
    if !code.is_success() {
        snap.status = ProviderStatus::Error;
        snap.error = Some(format!("HTTP {}", code.as_u16()));
        return snap;
    }

    if let Ok(body) = bal_resp.json::<Value>().await {
        let data = body.get("data").unwrap_or(&body);
        let avail = parse_kimi_num(data.get("available_balance"));
        let cash = parse_kimi_num(data.get("cash_balance"));
        let voucher = parse_kimi_num(data.get("voucher_balance"));
        snap.plan = Some("Moonshot API".into());
        snap.credits = Some(CreditInfo {
            currency: "USD".into(),
            balance: avail,
            used: None,
            limit: None,
            note: match (cash, voucher) {
                (Some(c), Some(v)) if v > 0.0 => Some(format!("Cash ${c:.2} + Voucher ${v:.2}")),
                _ => None,
            },
        });
        snap.status = if avail.unwrap_or(1.0) <= 0.0 {
            ProviderStatus::Critical
        } else if avail.unwrap_or(10.0) < 2.0 {
            ProviderStatus::Warning
        } else {
            ProviderStatus::Ok
        };
    } else {
        snap.status = ProviderStatus::Error;
        snap.error = Some("Failed to parse Kimi/Moonshot response".into());
    }
    snap
}
