use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, CreditInfo, ProviderCategory, ProviderSecretConfig, ProviderSnapshot,
    ProviderStatus, QuotaWindow,
};
use crate::providers::helpers::{base_snapshot, seconds_until_iso, ProviderMeta};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "cursor",
    name: "Cursor",
    short_name: "Cursor",
    category: ProviderCategory::Subscription,
    accent_color: "#a855f7",
    setup_hint_tr: "cursor.com oturum çerezinizi (`WorkosCursorSessionToken`) girin; tarayıcı DevTools → Application → Cookies üzerinden kopyalanabilir.",
    setup_hint_en: "Paste your cursor.com session cookie (`WorkosCursorSessionToken`) from browser DevTools → Application → Cookies.",
    docs_url: "https://cursor.com/dashboard?tab=usage",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "WorkosCursorSessionToken Çerezi".into(),
        label_en: "WorkosCursorSessionToken Cookie".into(),
        placeholder_tr: "user_01...%3A%3AeyJ...".into(),
        placeholder_en: "user_01...%3A%3AeyJ...".into(),
        secret: true,
        required: true,
        options: vec![],
    }]
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some(token) = saved
        .and_then(|s| s.api_key.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return snap;
    };

    snap.configured = true;
    snap.source = "manual".into();
    snap.source_detail = Some("Session Cookie".into());

    let cookie_val = if token.contains("WorkosCursorSessionToken=") {
        token.to_string()
    } else {
        format!("WorkosCursorSessionToken={token}")
    };

    let resp = match client
        .get("https://cursor.com/api/usage-summary")
        .header("Cookie", cookie_val)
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
        snap.error = Some("Cursor session cookie expired — copy a fresh WorkosCursorSessionToken".into());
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

    if let Some(plan) = body.get("membershipType").and_then(|v| v.as_str()) {
        snap.plan = Some(format!("Cursor {plan}"));
    }

    let reset_at = body.get("billingCycleEnd").and_then(|v| v.as_str()).map(String::from);
    let reset_after = reset_at.as_deref().and_then(seconds_until_iso);

    let mut windows = Vec::new();
    if let Some(ind) = body.get("individualUsage") {
        if let Some(plan) = ind.get("plan").filter(|v| v.is_object()) {
            let used_pct = plan
                .get("totalPercentUsed")
                .or_else(|| plan.get("apiPercentUsed"))
                .and_then(|v| v.as_f64())
                .or_else(|| {
                    let u = plan.get("used")?.as_f64()?;
                    let l = plan.get("limit")?.as_f64()?;
                    if l > 0.0 { Some((u / l) * 100.0) } else { None }
                });
            if let Some(pct) = used_pct {
                let detail = match (
                    plan.get("used").and_then(|v| v.as_f64()),
                    plan.get("limit").and_then(|v| v.as_f64()),
                ) {
                    (Some(u), Some(l)) if l > 0.0 => Some(format!("${:.2} / ${:.2}", u / 100.0, l / 100.0)),
                    _ => None,
                };
                windows.push(QuotaWindow::from_used(
                    "plan",
                    "Monthly Plan",
                    pct,
                    reset_at.clone(),
                    reset_after,
                    Some(2_592_000),
                    detail,
                    "Cursor aylık abonelik paketine dahil kullanım kotası.",
                    "Cursor monthly included subscription plan quota.",
                ));
            }
        }

        if let Some(od) = ind.get("onDemand").filter(|v| v.is_object()) {
            if od.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                let used = od.get("used").and_then(|v| v.as_f64()).map(|c| c / 100.0);
                let limit = od.get("limit").and_then(|v| v.as_f64()).map(|c| c / 100.0);
                let rem = od.get("remaining").and_then(|v| v.as_f64()).map(|c| c / 100.0);
                snap.credits = Some(CreditInfo {
                    currency: "USD".into(),
                    balance: rem,
                    used,
                    limit,
                    note: Some("On-Demand".into()),
                });
            }
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
