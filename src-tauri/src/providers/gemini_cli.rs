use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, ProviderCategory, ProviderSecretConfig, ProviderSnapshot, ProviderStatus,
    QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, home_join, read_json_file, seconds_until_iso, ProviderMeta,
};
use reqwest::Client;
use serde_json::{json, Value};

pub const META: ProviderMeta = ProviderMeta {
    id: "gemini_cli",
    name: "Google Gemini CLI",
    short_name: "Gemini CLI",
    category: ProviderCategory::Subscription,
    accent_color: "#4285f4",
    setup_hint_tr: "Gemini CLI ile giriş yapın (`gemini`) — `~/.gemini/oauth_creds.json` otomatik algılanır.",
    setup_hint_en: "Sign in with Gemini CLI (`gemini`) — `~/.gemini/oauth_creds.json` is detected automatically.",
    docs_url: "https://github.com/google-gemini/gemini-cli",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "OAuth Erişim Jetonu (İsteğe Bağlı)".into(),
        label_en: "OAuth Access Token (Optional)".into(),
        placeholder_tr: "Otomatik algılamayı geçersiz kılmak için yapıştırın".into(),
        placeholder_en: "Paste to override auto-detection".into(),
        secret: true,
        required: false,
        options: vec![],
    }]
}

fn resolve_token(saved: Option<&ProviderSecretConfig>) -> Option<(String, Option<i64>, &'static str, String)> {
    if let Some(k) = saved.and_then(|s| s.api_key.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
        return Some((k.to_string(), None, "manual", "Manual Token".into()));
    }
    let path = home_join(".gemini/oauth_creds.json")?;
    let json = read_json_file(&path)?;
    let tok = json.get("access_token")?.as_str()?.trim();
    if tok.is_empty() {
        return None;
    }
    let exp = json.get("expiry_date").and_then(|v| v.as_i64());
    Some((tok.to_string(), exp, "auto", "~/.gemini/oauth_creds.json".into()))
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some((token, expiry_ms, source, source_detail)) = resolve_token(saved) else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    if let Some(exp) = expiry_ms {
        if exp > 0 && exp < chrono::Utc::now().timestamp_millis() {
            snap.status = ProviderStatus::AuthExpired;
            snap.error = Some("Gemini CLI OAuth token expired — run `gemini` once to renew".into());
            return snap;
        }
    }

    // Step 1: Discover Cloud Code Assist project & tier
    let load_resp = match client
        .post("https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist")
        .header("Authorization", format!("Bearer {token}"))
        .json(&json!({ "metadata": { "ideType": "CLI" } }))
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

    if load_resp.status().as_u16() == 401 || load_resp.status().as_u16() == 403 {
        snap.status = ProviderStatus::AuthExpired;
        snap.error = Some("Gemini CLI session expired — run `gemini` to re-authenticate".into());
        return snap;
    }

    let load_json: Value = load_resp.json().await.unwrap_or(Value::Null);
    let project = load_json.get("cloudaicompanionProject").and_then(|v| v.as_str()).map(String::from);
    if let Some(tier) = load_json.get("currentTier").and_then(|t| t.get("name")).and_then(|v| v.as_str()) {
        snap.plan = Some(tier.to_string());
    }

    let quota_body = match project {
        Some(p) => json!({ "project": p }),
        None => json!({}),
    };

    let q_resp = match client
        .post("https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuota")
        .header("Authorization", format!("Bearer {token}"))
        .json(&quota_body)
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

    if !q_resp.status().is_success() {
        snap.status = ProviderStatus::Error;
        snap.error = Some(format!("HTTP {}", q_resp.status().as_u16()));
        return snap;
    }

    let body: Value = match q_resp.json().await {
        Ok(v) => v,
        Err(e) => {
            snap.status = ProviderStatus::Error;
            snap.error = Some(format!("Invalid response: {e}"));
            return snap;
        }
    };

    let mut windows = Vec::new();
    if let Some(buckets) = body.get("buckets").and_then(|v| v.as_array()) {
        for (i, b) in buckets.iter().take(4).enumerate() {
            let model_id = b.get("modelId").and_then(|v| v.as_str()).unwrap_or("Gemini");
            let rem_frac = b.get("remainingFraction").and_then(|v| v.as_f64()).unwrap_or(1.0);
            let reset_at = b.get("resetTime").and_then(|v| v.as_str()).map(String::from);
            let reset_after = reset_at.as_deref().and_then(seconds_until_iso);
            windows.push(QuotaWindow::from_remaining(
                format!("gem_{i}"),
                model_id,
                rem_frac * 100.0,
                reset_at,
                reset_after,
                Some(86_400),
                None,
                format!("{model_id} günlük kalan kota oranı."),
                format!("{model_id} daily remaining quota percentage."),
            ));
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
