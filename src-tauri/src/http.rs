use reqwest::Client;
use std::time::Duration;

pub fn build_client(allow_insecure_tls: bool) -> Result<Client, String> {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(16))
        .connect_timeout(Duration::from_secs(8))
        .user_agent(concat!("QuotaDeck/", env!("CARGO_PKG_VERSION")));

    if allow_insecure_tls {
        builder = builder.danger_accept_invalid_certs(true);
    }

    builder
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

pub fn format_reqwest_error(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        return "Request timed out (16s)".to_string();
    }
    let msg = err.to_string();
    if msg.contains("certificate") || msg.contains("UnknownIssuer") || msg.contains("tls") || msg.contains("SSL") {
        return "TLS certificate error — enable 'Trust custom / proxy certificates' in Settings if using antivirus HTTPS inspection".to_string();
    }
    if err.is_connect() {
        return "Connection failed — check internet or proxy settings".to_string();
    }
    format!("Network error: {msg}")
}
