use crate::models::{
    AuthFieldDef, ProviderCategory, ProviderSecretConfig, ProviderSnapshot, ProviderStatus,
    QuotaWindow,
};
use crate::providers::helpers::{
    base_snapshot, run_cli_hidden, seconds_until_iso, ProviderMeta,
};

pub const META: ProviderMeta = ProviderMeta {
    id: "antigravity",
    name: "Google Antigravity",
    short_name: "Antigravity",
    category: ProviderCategory::Subscription,
    accent_color: "#6366f1",
    setup_hint_tr: "Antigravity CLI (`agy`) kuruluysa ve oturum açıksa kotalar `agy -p /usage` üzerinden otomatik okunur.",
    setup_hint_en: "When Antigravity CLI (`agy`) is installed and signed in, quotas are read automatically via `agy -p /usage`.",
    docs_url: "https://antigravity.google",
};

pub fn auth_fields() -> Vec<AuthFieldDef> {
    vec![AuthFieldDef {
        key: "custom_endpoint".into(),
        label_tr: "Özel `agy` İkili Yolu (İsteğe Bağlı)".into(),
        label_en: "Custom `agy` Binary Path (Optional)".into(),
        placeholder_tr: "Varsayılan: PATH üzerindeki agy".into(),
        placeholder_en: "Default: agy on PATH".into(),
        secret: false,
        required: false,
        options: vec![],
    }]
}

pub(crate) fn parse_usage_tsv(output: &str) -> Vec<QuotaWindow> {
    let mut windows = Vec::new();
    for (idx, line) in output.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split(char::from(9u8)).map(str::trim).collect();
        if parts.len() < 3 {
            continue;
        }
        let group = parts[0];
        let metric = parts[1];
        let pct_str = parts[2].trim_end_matches('%').trim();
        let Ok(pct_val) = pct_str.parse::<f64>() else {
            continue;
        };

        let raw_reset = parts.get(3).copied().unwrap_or("");
        let (reset_at, reset_after) = if !raw_reset.is_empty() && !raw_reset.starts_with("1970-") {
            (Some(raw_reset.to_string()), seconds_until_iso(raw_reset))
        } else {
            (None, None)
        };

        let lower_metric = metric.to_lowercase();
        let win_secs = if lower_metric.contains("five hour") || lower_metric.contains("5 hour") {
            Some(18_000)
        } else if lower_metric.contains("weekly") || lower_metric.contains("7 day") {
            Some(604_800)
        } else {
            None
        };

        let short_window = if lower_metric.contains("five hour") {
            "5h"
        } else if lower_metric.contains("weekly") {
            "Weekly"
        } else {
            metric
        };
        let short_group = group
            .replace(" Models", "")
            .replace(" models", "");
        let label = format!("{} · {}", short_group.trim(), short_window);

        let is_remaining = lower_metric.contains("remaining");
        let id = format!("agy_{idx}");
        let tip_tr = format!("{group} — {metric} (agy CLI canlı verisi).");
        let tip_en = format!("{group} — {metric} (live data from agy CLI).");

        if is_remaining {
            windows.push(QuotaWindow::from_remaining(
                id, label, pct_val, reset_at, reset_after, win_secs, None, tip_tr, tip_en,
            ));
        } else {
            windows.push(QuotaWindow::from_used(
                id, label, pct_val, reset_at, reset_after, win_secs, None, tip_tr, tip_en,
            ));
        }
    }
    // Order 5h windows before Weekly for quick scanning
    windows.sort_by_key(|w| match w.window_seconds {
        Some(18_000) => 0,
        Some(604_800) => 1,
        _ => 2,
    });
    windows
}

pub async fn fetch(
    enabled: bool,
    saved: Option<&ProviderSecretConfig>,
) -> ProviderSnapshot {
    let mut snap = base_snapshot(&META, enabled, saved, auth_fields());
    let custom_bin = saved
        .and_then(|s| s.custom_endpoint.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let bin = custom_bin.unwrap_or("agy");

    let output = match run_cli_hidden(bin, &["-p", "/usage"], 25).await {
        Ok(out) => out,
        Err(err) => {
            // If default `agy` isn't installed at all, mark as NeedsSetup rather than hard Error
            if custom_bin.is_none() && (err.contains("program not found") || err.contains("os error 2") || err.contains("cannot find") || err.contains("No such file")) {
                return snap;
            }
            snap.configured = true;
            snap.source = "auto".into();
            snap.source_detail = Some(format!("{bin} -p /usage"));
            snap.status = ProviderStatus::Error;
            snap.error = Some(err);
            return snap;
        }
    };

    let windows = parse_usage_tsv(&output);
    if windows.is_empty() {
        let lower = output.to_lowercase();
        snap.configured = true;
        snap.source = "auto".into();
        snap.source_detail = Some(format!("{bin} -p /usage"));
        if lower.contains("login") || lower.contains("auth") || lower.contains("unauthorized") {
            snap.status = ProviderStatus::AuthExpired;
            snap.error = Some("Antigravity CLI requires sign-in".into());
        } else {
            snap.status = ProviderStatus::Error;
            snap.error = Some("Unexpected `agy -p /usage` output format".into());
        }
        return snap;
    }

    snap.configured = true;
    snap.source = "auto".into();
    snap.source_detail = Some("agy CLI".into());
    snap.plan = Some("Antigravity".into());
    snap.status = ProviderSnapshot::compute_status_from_windows(&windows);
    snap.windows = windows;
    snap
}
