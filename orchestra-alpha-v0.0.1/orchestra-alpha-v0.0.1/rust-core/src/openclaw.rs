// SPDX-License-Identifier: Apache-2.0
//! OpenClaw optional discovery & loopback-only HTTP adapter.
//!
//! Independently verified upstream facts:
//! - Repository: `openclaw/openclaw` (GitHub)
//! - License: MIT
//! - Default Gateway: loopback `127.0.0.1:18789` (WebSocket v4 with `connect.challenge`
//!   nonce handshake + operator credentials; optional OpenAI-compatible HTTP
//!   `POST /v1/chat/completions` when explicitly enabled).
//! - Security model: single trusted operator (NOT multi-tenant adversarial isolation).
//!
//! Disabled by default. Never extracts credentials, never exposes unauthenticated
//! gateways, and treats external OpenClaw skills as untrusted until reviewed.

use crate::shield::{self, Effect, Policy};
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

pub const OPENCLAW_DEFAULT_ENDPOINT: &str = "http://127.0.0.1:18789";

fn is_loopback_http(url: &str) -> Result<String, String> {
    let trimmed = url.trim().trim_end_matches('/');
    let parsed =
        reqwest::Url::parse(trimmed).map_err(|e| format!("invalid OpenClaw endpoint URL: {e}"))?;
    if parsed.scheme() != "http" {
        return Err("OpenClaw adapter allows loopback http:// URLs only".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("OpenClaw endpoint URL must not include embedded credentials".to_string());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("OpenClaw endpoint URL must not include query or fragment".to_string());
    }
    let host = parsed.host_str().unwrap_or("");
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(format!(
            "refusing non-loopback OpenClaw endpoint '{host}' (prevent unauthenticated exposure)"
        ));
    }
    Ok(trimmed.to_string())
}

pub fn openclaw_status(endpoint: Option<&str>, enabled: bool) -> Value {
    let url = endpoint.unwrap_or(OPENCLAW_DEFAULT_ENDPOINT);
    let loopback_ok = is_loopback_http(url).is_ok();
    let token_configured = std::env::var("OPENCLAW_GATEWAY_TOKEN")
        .ok()
        .is_some_and(|s| !s.trim().is_empty());
    let configured = enabled && loopback_ok && token_configured;
    let reachable = if enabled && loopback_ok {
        let host_port = url
            .trim()
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("127.0.0.1:18789");
        host_port
            .parse()
            .ok()
            .and_then(|addr| TcpStream::connect_timeout(&addr, Duration::from_millis(400)).ok())
            .is_some()
    } else {
        false
    };
    json!({
        "adapter": "openclaw/2.0-optional",
        "enabled": enabled,
        "disabled_by_default": true,
        "configured": configured,
        "token_configured": token_configured,
        "upstream_repo": "openclaw/openclaw",
        "license": "MIT",
        "endpoint": url,
        "loopback_only": loopback_ok,
        "reachable": reachable,
        "protocol_notes": "Primary control plane is WebSocket v4 (connect.challenge nonce + operator scopes). Optional HTTP POST /v1/chat/completions requires explicit gateway token.",
        "security_model": "Single trusted operator — NOT a multi-tenant sandbox. Skills are untrusted until reviewed.",
        "skills_trusted_by_default": false,
        "verified_end_to_end": false,
        "status": if !enabled {
            "disabled_by_default"
        } else if !loopback_ok {
            "blocked_non_loopback"
        } else if !token_configured {
            "not_configured_missing_token"
        } else if reachable {
            "reachable_unverified"
        } else {
            "gateway_not_running"
        }
    })
}

pub fn capabilities_json(endpoint: Option<&str>, enabled: bool) -> Value {
    openclaw_status(endpoint, enabled)
}

/// Optional Shield-gated call to OpenClaw's documented OpenAI-compatible HTTP
/// endpoint (`POST {base}/v1/chat/completions`). Requires `enabled = true`,
/// loopback URL, Shield `net.request` allow, and `OPENCLAW_GATEWAY_TOKEN` env var.
#[allow(clippy::too_many_arguments)]
pub fn openclaw_chat_gated(
    endpoint: &str,
    enabled: bool,
    model: &str,
    prompt: &str,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
    timeout_ms: u64,
) -> Result<Value, String> {
    if !enabled {
        return Err("OpenClaw adapter is disabled; pass --enable-openclaw to opt in".into());
    }
    let base = is_loopback_http(endpoint)?;
    let token = std::env::var("OPENCLAW_GATEWAY_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "OPENCLAW_GATEWAY_TOKEN is required (never unauthenticated)".to_string())?;

    if let Some(pol) = policy {
        let dec = shield::evaluate(pol, "net.request", &base)?;
        if let Some(ap) = audit_path {
            let _ = shield::append_audit(ap, actor, &dec);
        }
        if dec.effect != Effect::Allow {
            return Err(format!(
                "Shield blocked OpenClaw request ({:?}: {})",
                dec.effect, dec.reason
            ));
        }
    }

    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(timeout_ms.clamp(500, 60_000)))
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))?;
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
    });
    let resp = client
        .post(format!("{base}/v1/chat/completions"))
        .bearer_auth(token)
        .json(&body)
        .send()
        .map_err(|e| format!("OpenClaw HTTP request failed: {e}"))?;
    let status = resp.status().as_u16();
    let json_body: Value = resp
        .json()
        .map_err(|e| format!("invalid OpenClaw JSON response (HTTP {status}): {e}"))?;
    Ok(json!({
        "adapter": "openclaw/2.0-optional",
        "http_status": status,
        "ok": (200..300).contains(&status),
        "verified_end_to_end": false,
        "response": json_body,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openclaw_rejects_non_loopback_and_disabled_by_default() {
        assert!(is_loopback_http("https://example.com:18789").is_err());
        assert!(is_loopback_http("http://0.0.0.0:18789").is_err());
        assert!(is_loopback_http("http://127.0.0.1@evil.example:18789").is_err());
        assert!(is_loopback_http("http://127.0.0.1:18789?next=https://evil.example").is_err());
        assert!(is_loopback_http("http://127.0.0.1:18789").is_ok());
        assert!(is_loopback_http("http://localhost:18789").is_ok());
        assert!(is_loopback_http("http://[::1]:18789").is_ok());
        assert!(is_loopback_http("http://[::1]").is_ok());

        let st = openclaw_status(None, false);
        assert_eq!(st["status"], "disabled_by_default");
        assert_eq!(st["disabled_by_default"], true);
        assert_eq!(st["configured"], false);
        assert_eq!(st["reachable"], false);
        assert_eq!(st["license"], "MIT");
        assert_eq!(st["skills_trusted_by_default"], false);
        assert_eq!(st["verified_end_to_end"], false);
        assert_eq!(
            capabilities_json(None, false)["status"],
            "disabled_by_default"
        );

        let err = openclaw_chat_gated(
            OPENCLAW_DEFAULT_ENDPOINT,
            false,
            "default",
            "hi",
            None,
            None,
            "test",
            1000,
        )
        .unwrap_err();
        assert!(err.contains("disabled"));

        let non_loopback_err = openclaw_chat_gated(
            "http://example.com:18789",
            true,
            "default",
            "hi",
            None,
            None,
            "test",
            1000,
        )
        .unwrap_err();
        assert!(non_loopback_err.contains("non-loopback"));
    }
}
