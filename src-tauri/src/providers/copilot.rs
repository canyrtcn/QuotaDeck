use crate::http::format_reqwest_error;
use crate::models::{
    AuthFieldDef, ProviderCategory, ProviderSecretConfig, ProviderSnapshot, ProviderStatus,
    QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, run_cli_hidden, seconds_until_iso, ProviderMeta,
};
use reqwest::Client;
use serde_json::Value;

pub const META: ProviderMeta = ProviderMeta {
    id: "copilot",
    name: "GitHub Copilot",
    short_name: "Copilot",
    category: ProviderCategory::Subscription,
    accent_color: "#3b82f6",
    setup_hint_tr: "GitHub CLI (`gh auth login`) oturumunuz otomatik algılanır veya kişisel GitHub jetonu girebilirsiniz.",
    setup_hint_en: "Detects GitHub CLI (`gh auth login`) session automatically, or enter a GitHub personal access token.",
    docs_url: "https://github.com/settings/copilot",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "GitHub Token (İsteğe Bağlı)".into(),
        label_en: "GitHub Token (Optional)".into(),
        placeholder_tr: "gho_... veya ghp_... (boşsa gh CLI kullanılır)".into(),
        placeholder_en: "gho_... or ghp_... (uses gh CLI if blank)".into(),
        secret: true,
        required: false,
        options: vec![],
    }]
}

async fn resolve_token(saved: Option<&ProviderSecretConfig>) -> Option<(String, &'static str, String)> {
    if let Some(cfg) = saved {
        if let Some(k) = cfg.api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return Some((k.to_string(), "manual", "Manual Token".into()));
        }
    }
    if let Ok(tok) = run_cli_hidden("gh", &["auth", "token"], 6).await {
        let trimmed = tok.trim();
        if !trimmed.is_empty() && !trimmed.contains(' ') {
            return Some((trimmed.to_string(), "auto", "gh CLI".into()));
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
    let Some((token, source, source_detail)) = resolve_token(saved).await else {
        return snap;
    };

    snap.configured = true;
    snap.source = source.to_string();
    snap.source_detail = Some(source_detail);

    let resp = match client
        .get("https://api.github.com/copilot_internal/user")
        .header("Authorization", format!("token {token}"))
        .header("Accept", "application/json")
        .header("Editor-Version", "vscode/1.96.0")
        .header("Editor-Plugin-Version", "copilot-chat/0.26.7")
        .header("X-GitHub-Api-Version", "2022-11-28")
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
        // User has gh logged in, maybe without Copilot subscription
        if source == "auto" {
            snap.configured = false;
            snap.status = ProviderStatus::NeedsSetup;
            snap.source = "none".into();
            snap.source_detail = None;
            return snap;
        }
        snap.status = ProviderStatus::AuthExpired;
        snap.error = Some("Token unauthorized or Copilot subscription inactive".into());
        return snap;
    }
    if code.as_u16() == 404 {
        if source == "auto" {
            snap.configured = false;
            snap.status = ProviderStatus::NeedsSetup;
            snap.source = "none".into();
            snap.source_detail = None;
            return snap;
        }
        snap.status = ProviderStatus::Error;
        snap.error = Some("No active GitHub Copilot plan found on this account".into());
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

    if let Some(plan) = body.get("copilot_plan").and_then(|v| v.as_str()) {
        snap.plan = Some(format!("Copilot {}", crate::providers::helpers::capitalize_first(plan)));
    }

    let reset_date = body
        .get("quota_reset_date_utc")
        .or_else(|| body.get("quota_reset_date"))
        .and_then(|v| v.as_str())
        .map(|s| if s.contains('T') { s.to_string() } else { format!("{s}T00:00:00Z") });
    let reset_after = reset_date.as_deref().and_then(seconds_until_iso);

    let mut windows = Vec::new();
    if let Some(snaps) = body.get("quota_snapshots").and_then(|v| v.as_object()) {
        for (key, label, tip_tr, tip_en) in [
            (
                "premium_interactions",
                "Premium Requests",
                "Aylık Copilot Premium model istek kotası.",
                "Monthly Copilot Premium model request quota.",
            ),
            (
                "chat",
                "Chat Quota",
                "Aylık Copilot Chat kullanım kotası.",
                "Monthly Copilot Chat usage quota.",
            ),
            (
                "completions",
                "Inline Completions",
                "Aylık satır içi kod tamamlama kotası.",
                "Monthly inline code completion quota.",
            ),
        ] {
            if let Some(q) = snaps.get(key).filter(|v| v.is_object()) {
                let unlimited = q.get("unlimited").and_then(|v| v.as_bool()).unwrap_or(false);
                if unlimited {
                    windows.push(QuotaWindow::from_remaining(
                        key,
                        label,
                        100.0,
                        reset_date.clone(),
                        reset_after,
                        Some(2_592_000),
                        Some("Unlimited".into()),
                        tip_tr,
                        tip_en,
                    ));
                } else if let Some(pct_rem) = q.get("percent_remaining").and_then(|v| v.as_f64()) {
                    let ent = q.get("entitlement").and_then(|v| v.as_i64());
                    let rem = q.get("remaining").and_then(|v| v.as_i64());
                    let detail = match (rem, ent) {
                        (Some(r), Some(e)) if e > 0 => Some(format!("{} / {} left", r, e)),
                        _ => None,
                    };
                    windows.push(QuotaWindow::from_remaining(
                        key,
                        label,
                        pct_rem,
                        reset_date.clone(),
                        reset_after,
                        Some(2_592_000),
                        detail,
                        tip_tr,
                        tip_en,
                    ));
                }
            }
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
