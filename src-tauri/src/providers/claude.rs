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
    id: "claude",
    name: "Claude Code",
    short_name: "Claude",
    category: ProviderCategory::Subscription,
    accent_color: "#d97757",
    setup_hint_tr: "Claude Code CLI ile giriş yapın (`claude`) — `~/.claude/.credentials.json` (macOS'ta Keychain) otomatik okunur.",
    setup_hint_en: "Sign in with Claude Code CLI (`claude`) — reads `~/.claude/.credentials.json` (or macOS Keychain) automatically.",
    docs_url: "https://claude.ai/settings/usage",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "Claude OAuth Erişim Jetonu (İsteğe Bağlı)".into(),
        label_en: "Claude OAuth Access Token (Optional)".into(),
        placeholder_tr: "Otomatik algılamayı geçersiz kılmak için yapıştırın".into(),
        placeholder_en: "Paste to override auto-detection".into(),
        secret: true,
        required: false,
        options: vec![],
    }]
}

struct ClaudeCred {
    token: String,
    expires_at_ms: Option<i64>,
    plan: Option<String>,
    source: &'static str,
    source_detail: String,
}

async fn resolve_credentials(saved: Option<&ProviderSecretConfig>) -> Option<ClaudeCred> {
    if let Some(cfg) = saved {
        if let Some(k) = cfg.api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return Some(ClaudeCred {
                token: k.to_string(),
                expires_at_ms: None,
                plan: None,
                source: "manual",
                source_detail: "Manual Token".into(),
            });
        }
    }

    let mut cred_candidates: Vec<(std::path::PathBuf, &'static str)> = Vec::new();
    if let Ok(dir) = std::env::var("CLAUDE_CONFIG_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            cred_candidates.push((
                std::path::PathBuf::from(trimmed).join(".credentials.json"),
                "$CLAUDE_CONFIG_DIR/.credentials.json",
            ));
        }
    }
    if let Some(path) = home_join(".claude/.credentials.json") {
        cred_candidates.push((path, "~/.claude/.credentials.json"));
    }

    for (path, label) in cred_candidates {
        if let Some(json) = read_json_file(&path) {
            if let Some(oauth) = json.get("claudeAiOauth") {
                if let Some(tok) = oauth.get("accessToken").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    let exp = oauth.get("expiresAt").and_then(|v| v.as_i64());
                    let plan = oauth.get("subscriptionType").and_then(|v| v.as_str()).map(|s| format!("Claude {}", crate::providers::helpers::capitalize_first(s)));
                    return Some(ClaudeCred {
                        token: tok.to_string(),
                        expires_at_ms: exp,
                        plan,
                        source: "auto",
                        source_detail: label.into(),
                    });
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(raw) = crate::providers::helpers::run_cli_hidden(
            "security",
            &["find-generic-password", "-s", "Claude Code-credentials", "-w"],
            5,
        ).await {
            if let Ok(json) = serde_json::from_str::<Value>(raw.trim()) {
                if let Some(oauth) = json.get("claudeAiOauth") {
                    if let Some(tok) = oauth.get("accessToken").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                        let exp = oauth.get("expiresAt").and_then(|v| v.as_i64());
                        let plan = oauth.get("subscriptionType").and_then(|v| v.as_str()).map(|s| format!("Claude {}", crate::providers::helpers::capitalize_first(s)));
                        return Some(ClaudeCred {
                            token: tok.to_string(),
                            expires_at_ms: exp,
                            plan,
                            source: "auto",
                            source_detail: "macOS Keychain".into(),
                        });
                    }
                }
            }
        }
    }

    None
}

fn push_window(
    windows: &mut Vec<QuotaWindow>,
    body: &Value,
    field: &str,
    id: &str,
    label: &str,
    win_secs: Option<i64>,
    tip_tr: &str,
    tip_en: &str,
) {
    let Some(obj) = body.get(field).filter(|v| v.is_object()) else {
        return;
    };
    let Some(util) = obj.get("utilization").and_then(|v| v.as_f64()) else {
        return;
    };
    let reset_at = obj.get("resets_at").and_then(|v| v.as_str()).map(String::from);
    let reset_after = reset_at.as_deref().and_then(seconds_until_iso);
    windows.push(QuotaWindow::from_used(
        id,
        label,
        util,
        reset_at,
        reset_after,
        win_secs,
        None,
        tip_tr,
        tip_en,
    ));
}

pub async fn fetch(
    client: &Client,
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let Some(cred) = resolve_credentials(saved).await else {
        return snap;
    };

    snap.configured = true;
    snap.source = cred.source.to_string();
    snap.source_detail = Some(cred.source_detail);
    snap.plan = cred.plan;

    if let Some(exp_ms) = cred.expires_at_ms {
        let now_ms = chrono::Utc::now().timestamp_millis();
        if exp_ms > 0 && exp_ms < now_ms {
            snap.status = ProviderStatus::AuthExpired;
            snap.error = Some("OAuth token expired — open Claude Code CLI once to renew session".into());
            return snap;
        }
    }

    let resp = match client
        .get("https://api.anthropic.com/api/oauth/usage")
        .header("Authorization", format!("Bearer {}", cred.token))
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("User-Agent", "claude-code/2.1.0")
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
        snap.error = Some("Session expired — run `claude` to refresh OAuth credentials".into());
        return snap;
    }
    if code.as_u16() == 429 {
        snap.status = ProviderStatus::Warning;
        snap.error = Some("Anthropic usage endpoint rate-limited; retry shortly".into());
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

    let mut windows = Vec::new();
    push_window(
        &mut windows,
        &body,
        "five_hour",
        "five_hour",
        "5-Hour Session",
        Some(18_000),
        "Claude Code 5 saatlik hareketli kullanım penceresi.",
        "Claude Code 5-hour rolling session limit.",
    );
    push_window(
        &mut windows,
        &body,
        "seven_day",
        "seven_day",
        "Weekly Limit",
        Some(604_800),
        "Claude Code haftalık toplam kota kullanımı.",
        "Claude Code 7-day overall quota utilization.",
    );
    push_window(
        &mut windows,
        &body,
        "seven_day_sonnet",
        "seven_day_sonnet",
        "Weekly Sonnet",
        Some(604_800),
        "Haftalık Sonnet modeline özel kota kullanımı.",
        "Weekly Sonnet-specific model quota utilization.",
    );
    push_window(
        &mut windows,
        &body,
        "seven_day_opus",
        "seven_day_opus",
        "Weekly Opus",
        Some(604_800),
        "Haftalık Opus modeline özel kota kullanımı.",
        "Weekly Opus-specific model quota utilization.",
    );

    if let Some(extra) = body.get("extra_usage").filter(|v| v.is_object()) {
        if extra.get("is_enabled").and_then(|v| v.as_bool()).unwrap_or(false) {
            let used = extra.get("used_credits").and_then(|v| v.as_f64()).map(|c| c / 100.0);
            let limit = extra.get("monthly_limit").and_then(|v| v.as_f64()).map(|c| c / 100.0);
            snap.credits = Some(CreditInfo {
                currency: "USD".into(),
                balance: match (limit, used) {
                    (Some(l), Some(u)) => Some((l - u).max(0.0)),
                    _ => None,
                },
                used,
                limit,
                note: Some("Extra Usage".into()),
            });
        }
    }

    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
