use crate::models::{
    AuthFieldDef, ProviderCategory, ProviderSecretConfig, ProviderSnapshot, ProviderStatus,
    QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, home_join, iso_from_unix_ms, read_json_file, seconds_until_iso, ProviderMeta,
};

pub const META: ProviderMeta = ProviderMeta {
    id: "qwen_code",
    name: "Qwen Code / Alibaba",
    short_name: "Qwen Code",
    category: ProviderCategory::CodingPlan,
    accent_color: "#8b5cf6",
    setup_hint_tr: "Qwen Code CLI ile giriş yapın (`qwen`) — `~/.qwen/oauth_creds.json` oturumu otomatik algılanır. İsterseniz DashScope API anahtarı da ekleyebilirsiniz.",
    setup_hint_en: "Sign in with Qwen Code CLI (`qwen`) — `~/.qwen/oauth_creds.json` is detected automatically, or add a DashScope API key.",
    docs_url: "https://qwenlm.github.io/qwen-code-docs/",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "api_key".into(),
        label_tr: "DashScope / Alibaba API Anahtarı (İsteğe Bağlı)".into(),
        label_en: "DashScope / Alibaba API Key (Optional)".into(),
        placeholder_tr: "sk-... (Qwen CLI oturumu yoksa)".into(),
        placeholder_en: "sk-... (if not using Qwen CLI OAuth)".into(),
        secret: true,
        required: false,
        options: vec![],
    }]
}

pub async fn fetch(
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());

    // Check local Qwen Code OAuth session
    if let Some(path) = home_join(".qwen/oauth_creds.json") {
        if let Some(json) = read_json_file(&path) {
            let has_tok = json
                .get("access_token")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if has_tok {
                snap.configured = true;
                snap.source = "auto".into();
                snap.source_detail = Some("~/.qwen/oauth_creds.json".into());
                snap.plan = Some("Qwen OAuth (Free Daily Tier)".into());

                let exp_ms = json.get("expiry_date").and_then(|v| v.as_i64());
                let now_ms = chrono::Utc::now().timestamp_millis();
                if let Some(exp) = exp_ms {
                    if exp > 0 && exp < now_ms {
                        snap.status = ProviderStatus::AuthExpired;
                        snap.error = Some("Qwen OAuth token expired — run `qwen` to refresh session".into());
                        return snap;
                    }
                    let reset_at = iso_from_unix_ms(exp);
                    let reset_after = reset_at.as_deref().and_then(seconds_until_iso);
                    snap.windows = vec![QuotaWindow::from_remaining(
                        "oauth_session",
                        "OAuth Session",
                        100.0,
                        reset_at,
                        reset_after,
                        None,
                        Some("Active · 2,000 req/day tier".into()),
                        "Qwen Code yerel OAuth oturum durumu (Qwen kamuya açık canlı yüzde API'si sunmadığından oturum geçerliliği izlenir).",
                        "Qwen Code local OAuth session health (Qwen does not expose a live percentage quota API; tracks session validity).",
                    )];
                }
                snap.status = ProviderStatus::Ok;
                return snap;
            }
        }
    }

    // Check manual or env DashScope API key
    let manual_key = saved
        .and_then(|s| s.api_key.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| (s.to_string(), "manual", "Manual API Key".to_string()));

    let env_key = std::env::var("DASHSCOPE_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| (s.trim().to_string(), "env", "ENV:DASHSCOPE_API_KEY".to_string()));

    if let Some((_k, src, detail)) = manual_key.or(env_key) {
        snap.configured = true;
        snap.source = src.to_string();
        snap.source_detail = Some(detail);
        snap.plan = Some("DashScope / Coding Plan".into());
        snap.status = ProviderStatus::Ok;
        snap.windows = vec![QuotaWindow::from_remaining(
            "dashscope_key",
            "API Key Connected",
            100.0,
            None,
            None,
            None,
            Some("Active key configured".into()),
            "DashScope anahtarı bağlı; Alibaba Cloud Coding Plan kotaları konsol üzerinden faturalandırılır.",
            "DashScope key configured; Alibaba Cloud Coding Plan usage is billed via console.",
        )];
    }

    snap
}
