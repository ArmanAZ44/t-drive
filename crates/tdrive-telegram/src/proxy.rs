use std::time::{Duration, Instant};
use tdrive_core::{ProxyConfig, unprotect_string_from_base64, validate_socks5_url};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_socks::tcp::Socks5Stream;

use crate::types::ProxyTestResult;

/// Telegram production DC2 IPv4 endpoint used for reachability probes.
pub const TELEGRAM_DC2_ADDR: &str = "149.154.167.50:443";
pub const TELEGRAM_DC2_HOST: &str = "149.154.167.50";
pub const TELEGRAM_DC2_PORT: u16 = 443;

/// Summary of the MTProxy evaluation against `grammers-mtsender` 0.12.0.
pub const MTPROXY_SUPPORT_NOTE: &str = "MTProxy (obfuscated2 / dd / ee fake-TLS) is not natively \
implemented in grammers-mtsender 0.12.0. T-Drive supports SOCKS5 directly and recommends running \
a local SOCKS5 bridge (such as Xray, sing-box, or an MTProxy-to-SOCKS5 adapter) when MTProxy is needed. \
See docs/MTPROXY_EVALUATION.md for full details.";

/// Build a redacted proxy display string (never exposes password).
pub fn format_proxy_redacted(cfg: &ProxyConfig) -> String {
    match cfg {
        ProxyConfig::None => "Direct (no proxy)".into(),
        ProxyConfig::Socks5 {
            host,
            port,
            username,
            password_protected,
        } => {
            if let Some(u) = username.as_deref().filter(|s| !s.is_empty()) {
                let pass_tag = if password_protected.is_some() {
                    ":***"
                } else {
                    ""
                };
                format!("socks5://{u}{pass_tag}@{host}:{port}")
            } else {
                format!("socks5://{host}:{port}")
            }
        }
    }
}

/// Build the full `socks5://` URL for `grammers-mtsender`. Caller must NEVER log this return value.
pub fn build_proxy_url(cfg: &ProxyConfig) -> Result<Option<String>, String> {
    match cfg {
        ProxyConfig::None => Ok(None),
        ProxyConfig::Socks5 {
            host,
            port,
            username,
            password_protected,
        } => {
            let formatted_host = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]")
            } else {
                host.clone()
            };
            let url = if let Some(u) = username.as_deref().filter(|s| !s.is_empty()) {
                let encoded_user = percent_encode_userinfo(u);
                if let Some(enc_pw) = password_protected {
                    let pw = unprotect_string_from_base64(enc_pw)
                        .map_err(|e| format!("failed to unprotect proxy password: {e}"))?;
                    let encoded_pw = percent_encode_userinfo(pw.expose());
                    format!("socks5://{encoded_user}:{encoded_pw}@{formatted_host}:{port}")
                } else {
                    format!("socks5://{encoded_user}@{formatted_host}:{port}")
                }
            } else {
                format!("socks5://{formatted_host}:{port}")
            };
            validate_socks5_url(&url).map_err(|e| e.to_string())?;
            Ok(Some(url))
        }
    }
}

/// Test raw TCP connectivity to Telegram DC2 either directly or via SOCKS5.
pub async fn test_connection(
    host: Option<&str>,
    port: Option<u16>,
    username: Option<&str>,
    password: Option<&str>,
    timeout_secs: u64,
) -> ProxyTestResult {
    let start = Instant::now();
    let dur = Duration::from_secs(timeout_secs.clamp(2, 30));
    let target = TELEGRAM_DC2_ADDR.to_string();

    let result = match (host.filter(|h| !h.trim().is_empty()), port) {
        (Some(proxy_host), Some(proxy_port)) => {
            let proxy_addr = format!("{}:{proxy_port}", proxy_host.trim());
            let fut = async {
                match username.filter(|u| !u.is_empty()) {
                    Some(u) => Socks5Stream::connect_with_password(
                        proxy_addr.as_str(),
                        (TELEGRAM_DC2_HOST, TELEGRAM_DC2_PORT),
                        u,
                        password.unwrap_or(""),
                    )
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                    None => Socks5Stream::connect(
                        proxy_addr.as_str(),
                        (TELEGRAM_DC2_HOST, TELEGRAM_DC2_PORT),
                    )
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                }
            };
            timeout(dur, fut).await
        }
        _ => {
            let fut = async {
                TcpStream::connect(&target)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            timeout(dur, fut).await
        }
    };

    let latency_ms = start.elapsed().as_millis() as u64;
    match result {
        Ok(Ok(())) => ProxyTestResult {
            ok: true,
            latency_ms,
            target,
            message: format!("Connected to Telegram DC2 in {latency_ms} ms"),
        },
        Ok(Err(err)) => ProxyTestResult {
            ok: false,
            latency_ms,
            target,
            message: format!("Connection failed: {err}"),
        },
        Err(_) => ProxyTestResult {
            ok: false,
            latency_ms,
            target,
            message: format!("Connection timed out after {} s", dur.as_secs()),
        },
    }
}

fn percent_encode_userinfo(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tdrive_core::protect_to_base64;

    #[test]
    fn redacted_proxy_never_leaks_password() {
        let cfg = ProxyConfig::Socks5 {
            host: "127.0.0.1".into(),
            port: 1080,
            username: Some("alice".into()),
            password_protected: Some(protect_to_base64(b"topsecret").unwrap()),
        };
        let redacted = format_proxy_redacted(&cfg);
        assert!(!redacted.contains("topsecret"));
        assert!(redacted.contains("alice:***@127.0.0.1:1080"));
        let built = build_proxy_url(&cfg).unwrap().unwrap();
        assert!(built.contains("alice:topsecret@127.0.0.1:1080"));
    }
}
