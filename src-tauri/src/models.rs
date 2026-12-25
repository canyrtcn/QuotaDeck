use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderCategory {
    Subscription,
    CodingPlan,
    ApiCredits,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Ok,
    Warning,
    Critical,
    NeedsSetup,
    AuthExpired,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaWindow {
    pub id: String,
    pub label: String,
    pub used_percent: f64,
    pub remaining_percent: f64,
    pub reset_at: Option<String>,
    pub reset_after_seconds: Option<i64>,
    pub window_seconds: Option<i64>,
    pub detail: Option<String>,
    pub tooltip_tr: String,
    pub tooltip_en: String,
}

impl QuotaWindow {
    pub fn from_used(
        id: impl Into<String>,
        label: impl Into<String>,
        used_percent: f64,
        reset_at: Option<String>,
        reset_after_seconds: Option<i64>,
        window_seconds: Option<i64>,
        detail: Option<String>,
        tooltip_tr: impl Into<String>,
        tooltip_en: impl Into<String>,
    ) -> Self {
        let clamped_used = used_percent.clamp(0.0, 100.0);
        let remaining = (100.0 - clamped_used).clamp(0.0, 100.0);
        Self {
            id: id.into(),
            label: label.into(),
            used_percent: (clamped_used * 10.0).round() / 10.0,
            remaining_percent: (remaining * 10.0).round() / 10.0,
            reset_at,
            reset_after_seconds,
            window_seconds,
            detail,
            tooltip_tr: tooltip_tr.into(),
            tooltip_en: tooltip_en.into(),
        }
    }

    pub fn from_remaining(
        id: impl Into<String>,
        label: impl Into<String>,
        remaining_percent: f64,
        reset_at: Option<String>,
        reset_after_seconds: Option<i64>,
        window_seconds: Option<i64>,
        detail: Option<String>,
        tooltip_tr: impl Into<String>,
        tooltip_en: impl Into<String>,
    ) -> Self {
        let clamped_rem = remaining_percent.clamp(0.0, 100.0);
        let used = (100.0 - clamped_rem).clamp(0.0, 100.0);
        Self {
            id: id.into(),
            label: label.into(),
            used_percent: (used * 10.0).round() / 10.0,
            remaining_percent: (clamped_rem * 10.0).round() / 10.0,
            reset_at,
            reset_after_seconds,
            window_seconds,
            detail,
            tooltip_tr: tooltip_tr.into(),
            tooltip_en: tooltip_en.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditInfo {
    pub currency: String,
    pub balance: Option<f64>,
    pub used: Option<f64>,
    pub limit: Option<f64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthFieldOption {
    pub value: String,
    pub label_tr: String,
    pub label_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthFieldDef {
    pub key: String,
    pub label_tr: String,
    pub label_en: String,
    pub placeholder_tr: String,
    pub placeholder_en: String,
    pub secret: bool,
    pub required: bool,
    pub options: Vec<AuthFieldOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryPoint {
    pub ts: String,
    pub primary_used: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderSnapshot {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub category: ProviderCategory,
    pub accent_color: String,
    pub status: ProviderStatus,
    pub enabled: bool,
    pub configured: bool,
    pub has_saved_credentials: bool,
    pub masked_key: Option<String>,
    pub saved_secondary: Option<String>,
    pub saved_custom_endpoint: Option<String>,
    pub source: String,
    pub source_detail: Option<String>,
    pub plan: Option<String>,
    pub windows: Vec<QuotaWindow>,
    pub credits: Option<CreditInfo>,
    pub history: Vec<HistoryPoint>,
    pub updated_at: String,
    pub error: Option<String>,
    pub setup_hint_tr: String,
    pub setup_hint_en: String,
    pub docs_url: String,
    pub auth_fields: Vec<AuthFieldDef>,
}

impl ProviderSnapshot {
    pub fn compute_status_from_windows(windows: &[QuotaWindow]) -> ProviderStatus {
        let max_used = windows
            .iter()
            .map(|w| w.used_percent)
            .fold(0.0_f64, f64::max);
        if max_used >= 90.0 {
            ProviderStatus::Critical
        } else if max_used >= 75.0 {
            ProviderStatus::Warning
        } else {
            ProviderStatus::Ok
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: String,
    pub theme: String,
    pub refresh_interval_secs: u64,
    pub display_mode: String,
    pub hide_unconfigured: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub launch_at_startup: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    pub allow_insecure_tls: bool,
    pub enabled_providers: HashMap<String, bool>,
    pub pinned_providers: Vec<String>,
    pub provider_order: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "en".to_string(),
            theme: "light".to_string(),
            refresh_interval_secs: 120,
            display_mode: "remaining".to_string(),
            hide_unconfigured: true,
            close_to_tray: true,
            launch_at_startup: false,
            auto_check_updates: true,
            allow_insecure_tls: false,
            enabled_providers: HashMap::new(),
            pinned_providers: Vec::new(),
            provider_order: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ProviderSecretConfig {
    pub api_key: Option<String>,
    pub secondary_value: Option<String>,
    pub custom_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PersistedConfig {
    pub settings: AppSettings,
    pub credentials: HashMap<String, ProviderSecretConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardState {
    pub providers: Vec<ProviderSnapshot>,
    pub settings: AppSettings,
    pub refreshed_at: String,
    pub config_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveCredentialInput {
    pub provider_id: String,
    pub api_key: Option<String>,
    pub secondary_value: Option<String>,
    pub custom_endpoint: Option<String>,
}

pub fn mask_secret(s: &str) -> String {
    let trimmed = s.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{}••••{}", prefix, suffix)
}
