// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — External adapter discovery (OpenCode, NVIDIA NOCA,
//! NVIDIA OpenShell, Colab MCP, local inference endpoints).
//!
//! Discovery only uses documented interfaces: executable presence/version
//! flags, loopback HTTP endpoints (`/api/info`, `/api/tags`, `/v1/models`) and
//! JSON configuration files. It never scrapes screens, never extracts
//! credentials from other applications, and never sends non-loopback requests.
//!
//! `verified_end_to_end` is always `false` in this module: reachability is not
//! proof that an external tool completed a real task. End-to-end verification
//! must be recorded separately with evidence.
#![allow(dead_code)]

use super::*;
use std::time::Duration;

const MAX_PROBE_BODY_BYTES: usize = 256 * 1024;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn parse_version(raw: &str) -> Option<String> {
    let re = regex::Regex::new(r"\d+\.\d+(?:\.\d+)?").ok()?;
    re.find(raw).map(|m| m.as_str().to_string())
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Optional OpenCode HTTP Basic credential, supplied only through environment
/// variables so it never appears in process arguments or output.
fn opencode_auth_header() -> Option<String> {
    if let Ok(auth) = std::env::var("ORCHESTRA_OPENCODE_AUTH") {
        let auth = auth.trim();
        if !auth.is_empty() {
            return Some(format!("Basic {auth}"));
        }
    }
    if let Ok(pw) = std::env::var("OPENCODE_SERVER_PASSWORD") {
        if !pw.is_empty() {
            return Some(format!(
                "Basic {}",
                base64_encode(format!("opencode:{pw}").as_bytes())
            ));
        }
    }
    None
}

/// Validate that `base_url` is a plain loopback HTTP endpoint (no TLS, no
/// userinfo, no query/fragment) and return it without a trailing slash.
fn loopback_base(base_url: &str) -> std::result::Result<String, String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("empty endpoint URL".into());
    }
    let probe = format!("{trimmed}/api/info");
    let (_, authority, _) = parse_loopback_http_url(&probe)?;
    Ok(format!("http://{authority}"))
}

fn http_get_json(url: &str, auth: Option<&str>, timeout_ms: u64) -> Value {
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .no_proxy()
        .build()
    {
        Ok(c) => c,
        Err(e) => return json!({"reachable": false, "error": format!("http client error: {e}")}),
    };
    let mut req = client.get(url).header("Accept", "application/json");
    if let Some(a) = auth {
        req = req.header("Authorization", a);
    }
    match req.send() {
        Ok(resp) => {
            let status = resp.status().as_u16();
            if resp
                .content_length()
                .is_some_and(|len| len as usize > MAX_PROBE_BODY_BYTES)
            {
                return json!({"reachable": true, "http_status": status, "parsed": Value::Null, "error": "response body exceeds probe limit"});
            }
            let bytes = match resp.bytes() {
                Ok(b) => b,
                Err(e) => {
                    return json!({"reachable": true, "http_status": status, "parsed": Value::Null, "error": format!("body read failed: {e}")})
                }
            };
            if bytes.len() > MAX_PROBE_BODY_BYTES {
                return json!({"reachable": true, "http_status": status, "parsed": Value::Null, "error": "response body exceeds probe limit"});
            }
            let parsed = serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null);
            json!({"reachable": true, "http_status": status, "parsed": parsed})
        }
        Err(e) => {
            let msg: String = e.to_string().chars().take(200).collect();
            json!({"reachable": false, "error": msg})
        }
    }
}

/// Probe the documented OpenCode local HTTP API (`GET /api/info`). A 401/403
/// response is reported as reachable + auth required without any secret.
pub fn probe_opencode_api(base_url: &str, auth: Option<&str>, timeout_ms: u64) -> Value {
    let base = match loopback_base(base_url) {
        Ok(b) => b,
        Err(e) => return json!({"reachable": false, "verified": false, "error": e}),
    };
    let resp = http_get_json(&format!("{base}/api/info"), auth, timeout_ms);
    let status = resp["http_status"].as_u64().unwrap_or(0);
    let parsed = &resp["parsed"];
    let api_version = parsed.get("version").and_then(Value::as_str);
    let capabilities = parsed.get("capabilities").cloned().unwrap_or(Value::Null);
    let auth_required = status == 401 || status == 403;
    let verified = resp["reachable"] == true && status == 200 && api_version.is_some();
    json!({
        "endpoint": format!("{base}/api/info"),
        "reachable": resp["reachable"],
        "http_status": resp.get("http_status").cloned().unwrap_or(Value::Null),
        "auth_required": auth_required,
        "authenticated": verified,
        "api_version": api_version,
        "capabilities": capabilities,
        "verified": verified,
        "error": resp.get("error").cloned().unwrap_or(Value::Null),
    })
}

/// Probe Ollama's documented local tag listing (`GET /api/tags`).
pub fn probe_ollama(base_url: &str, timeout_ms: u64) -> Value {
    let base = match loopback_base(base_url) {
        Ok(b) => b,
        Err(e) => return json!({"reachable": false, "error": e}),
    };
    let resp = http_get_json(&format!("{base}/api/tags"), None, timeout_ms);
    let names: Vec<String> = resp["parsed"]["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["name"].as_str().or_else(|| m["model"].as_str()))
                .take(5)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let model_count = resp["parsed"]["models"].as_array().map(|a| a.len());
    json!({
        "endpoint": format!("{base}/api/tags"),
        "reachable": resp["reachable"],
        "http_status": resp.get("http_status").cloned().unwrap_or(Value::Null),
        "model_count": model_count,
        "sample_models": names,
        "error": resp.get("error").cloned().unwrap_or(Value::Null),
    })
}

/// Probe an OpenAI-compatible local model listing (`GET /v1/models`), used by
/// llama.cpp server and local OpenCode providers.
pub fn probe_openai_compatible(base_url: &str, timeout_ms: u64) -> Value {
    let base = match loopback_base(base_url) {
        Ok(b) => b,
        Err(e) => return json!({"reachable": false, "error": e}),
    };
    let resp = http_get_json(&format!("{base}/v1/models"), None, timeout_ms);
    let ids: Vec<String> = resp["parsed"]["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str())
                .take(5)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let model_count = resp["parsed"]["data"].as_array().map(|a| a.len());
    json!({
        "endpoint": format!("{base}/v1/models"),
        "reachable": resp["reachable"],
        "http_status": resp.get("http_status").cloned().unwrap_or(Value::Null),
        "model_count": model_count,
        "sample_models": ids,
        "error": resp.get("error").cloned().unwrap_or(Value::Null),
    })
}

fn probe_tool(name: &str, version_args: &[&str]) -> Value {
    let available = engine::command_available(name);
    if !available {
        return json!({"available": false, "version": null, "version_verified": false});
    }
    let raw = Command::new(name)
        .args(version_args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            let stdout = String::from_utf8_lossy(&o.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
            stdout
                .lines()
                .chain(stderr.lines())
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_string)
        });
    let version = raw.as_deref().and_then(parse_version);
    let version_verified = raw.is_some() && version.is_some();
    let first_line = raw.map(|l| l.chars().take(160).collect::<String>());
    json!({
        "available": true,
        "version": version,
        "version_verified": version_verified,
        "probe_output": first_line,
    })
}

/// True when an OpenCode JSON config contains a `colab-mcp` MCP server entry
/// under either `mcp.colab-mcp` or `mcp.servers.colab-mcp`.
pub fn colab_mcp_configured(config: &Value) -> bool {
    let Some(mcp) = config.get("mcp").and_then(Value::as_object) else {
        return false;
    };
    let mentions_colab = |s: &str| s.to_ascii_lowercase().contains("colab");
    if mcp.keys().any(|k| mentions_colab(k)) {
        return true;
    }
    if let Some(servers) = mcp.get("servers").and_then(Value::as_object) {
        if servers.keys().any(|k| mentions_colab(k)) {
            return true;
        }
        if servers
            .values()
            .any(|v| v.to_string().to_ascii_lowercase().contains("colab-mcp"))
        {
            return true;
        }
    }
    mcp.values()
        .filter(|v| v.is_object())
        .any(|v| v.to_string().to_ascii_lowercase().contains("colab-mcp"))
}

/// Discover external tools, Colab MCP configuration and (optionally) loopback
/// inference/agent endpoints. `probe == false` skips all network and version
/// probes except executable presence checks.
pub fn status(root: Option<&Path>, probe: bool, opencode_url: &str) -> Value {
    let tools = if probe {
        json!({
            "opencode": probe_tool("opencode", &["--version"]),
            "noca": probe_tool("noca", &["--version"]),
            "openshell": probe_tool("openshell", &["--version"]),
            "uvx": probe_tool("uvx", &["--version"]),
            "basalt": probe_tool("basalt", &["--version"]),
            "llama_server": probe_tool("llama-server", &["--version"]),
        })
    } else {
        let presence = |name: &str| json!({"available": engine::command_available(name), "version": null, "version_verified": false});
        json!({
            "opencode": presence("opencode"),
            "noca": presence("noca"),
            "openshell": presence("openshell"),
            "uvx": presence("uvx"),
            "basalt": presence("basalt"),
            "llama_server": presence("llama-server"),
        })
    };

    let mut config_candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("ORCHESTRA_OPENCODE_CONFIG") {
        if !p.trim().is_empty() {
            config_candidates.push(PathBuf::from(p));
        }
    }
    if let Some(r) = root {
        config_candidates.push(r.join("config/opencode.json"));
        config_candidates.push(r.join("opencode.json"));
    }
    let mut checked: Vec<String> = Vec::new();
    let mut colab_configured = false;
    let mut config_source: Option<String> = None;
    for candidate in &config_candidates {
        checked.push(candidate.display().to_string());
        if let Ok(raw) = fs::read_to_string(candidate) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                if colab_mcp_configured(&v) {
                    colab_configured = true;
                    config_source = Some(candidate.display().to_string());
                    break;
                }
            }
        }
    }
    let uvx_available = tools["uvx"]["available"].as_bool().unwrap_or(false);
    let colab_status = match (colab_configured, uvx_available) {
        (true, true) => "configured_prerequisites_present",
        (true, false) => "configured_uvx_missing",
        (false, _) => "not_configured",
    };
    let colab_mcp = json!({
        "configured": colab_configured,
        "config_source": config_source,
        "config_candidates_checked": checked,
        "uvx_available": uvx_available,
        "status": colab_status,
        "verified_end_to_end": false,
        "maturity": "experimental",
        "setup_reference": "https://github.com/googlecolab/colab-mcp",
    });

    let endpoints = if probe {
        let auth = opencode_auth_header();
        json!({
            "opencode": probe_opencode_api(opencode_url, auth.as_deref(), 2000),
            "ollama": probe_ollama("http://127.0.0.1:11434", 1500),
            "llama_cpp_or_local_openai": probe_openai_compatible("http://127.0.0.1:8080", 1500),
        })
    } else {
        json!({"probed": false})
    };

    let mut detected_tools: Vec<&str> = Vec::new();
    for key in [
        "opencode",
        "noca",
        "openshell",
        "uvx",
        "basalt",
        "llama_server",
    ] {
        if tools[key]["available"].as_bool() == Some(true) {
            detected_tools.push(key);
        }
    }
    let mut reachable_endpoints: Vec<&str> = Vec::new();
    if probe {
        for key in ["opencode", "ollama", "llama_cpp_or_local_openai"] {
            if endpoints[key]["reachable"].as_bool() == Some(true) {
                reachable_endpoints.push(key);
            }
        }
    }

    json!({
        "adapters": "orchestra-adapters/2.0-experimental",
        "maturity": "experimental",
        "generated_at_unix": now_unix(),
        "probe_enabled": probe,
        "tools": tools,
        "colab_mcp": colab_mcp,
        "endpoints": endpoints,
        "summary": {
            "detected_tools": detected_tools,
            "reachable_local_endpoints": reachable_endpoints,
            "verified_end_to_end": false,
        },
        "note": "Discovery uses documented CLI/HTTP/config interfaces only. Detection or reachability is not end-to-end verification.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn spawn_stub(status_line: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn version_and_auth_helpers_are_deterministic() {
        assert_eq!(parse_version("opencode v2.6.6\n").as_deref(), Some("2.6.6"));
        assert_eq!(
            parse_version("noca version 0.4.0-rc1").as_deref(),
            Some("0.4.0")
        );
        assert_eq!(parse_version("unknown"), None);
        assert_eq!(base64_encode(b"opencode:secret"), "b3BlbmNvZGU6c2VjcmV0");
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"ab"), "YWI=");
        assert_eq!(
            loopback_base("http://127.0.0.1:4099/").unwrap(),
            "http://127.0.0.1:4099"
        );
        assert!(loopback_base("https://127.0.0.1:4099").is_err());
        assert!(loopback_base("http://example.com:4099").is_err());
        assert!(loopback_base("http://user:pw@127.0.0.1:4099").is_err());
    }

    #[test]
    fn colab_mcp_config_detection_accepts_both_documented_layouts() {
        assert!(colab_mcp_configured(
            &json!({"mcp": {"colab-mcp": {"type": "local", "command": ["uvx", "git+https://github.com/googlecolab/colab-mcp"]}}})
        ));
        assert!(colab_mcp_configured(
            &json!({"mcp": {"servers": {"colab-mcp": {"type": "local", "command": ["uvx", "git+https://github.com/googlecolab/colab-mcp"]}}}})
        ));
        assert!(!colab_mcp_configured(
            &json!({"mcp": {"servers": {"browse": {"type": "local"}}}})
        ));
        assert!(!colab_mcp_configured(&json!({"model": "local/local-main"})));
    }

    #[test]
    fn opencode_probe_reports_auth_required_and_authenticated_info() {
        let base = spawn_stub("401 Unauthorized", "{}");
        let out = probe_opencode_api(&base, None, 2000);
        assert_eq!(out["reachable"], true);
        assert_eq!(out["auth_required"], true);
        assert_eq!(out["verified"], false);
        assert_eq!(out["api_version"], Value::Null);
        assert!(!out.to_string().to_ascii_lowercase().contains("password"));

        let base = spawn_stub(
            "200 OK",
            r#"{"version":"2.6.6","pid":1,"capabilities":{"persistentPty":true}}"#,
        );
        let out = probe_opencode_api(&base, None, 2000);
        assert_eq!(out["verified"], true);
        assert_eq!(out["api_version"], "2.6.6");
        assert_eq!(out["auth_required"], false);
        assert_eq!(out["capabilities"]["persistentPty"], true);

        // Non-loopback endpoints are refused before any network request.
        let out = probe_opencode_api("http://example.com:4099", None, 2000);
        assert_eq!(out["reachable"], false);
        assert_eq!(out["verified"], false);
    }

    #[test]
    fn local_inference_probes_parse_documented_model_lists() {
        let base = spawn_stub(
            "200 OK",
            r#"{"models":[{"name":"qwen3:8b"},{"name":"llama3.2:3b"}]}"#,
        );
        let out = probe_ollama(&base, 2000);
        assert_eq!(out["reachable"], true);
        assert_eq!(out["model_count"], 2);
        assert_eq!(out["sample_models"][0], "qwen3:8b");

        let base = spawn_stub(
            "200 OK",
            r#"{"object":"list","data":[{"id":"local-main"}]}"#,
        );
        let out = probe_openai_compatible(&base, 2000);
        assert_eq!(out["reachable"], true);
        assert_eq!(out["model_count"], 1);
        assert_eq!(out["sample_models"][0], "local-main");

        // Nothing listening on an ephemeral closed port: reachable false, no panic.
        let out = probe_ollama("http://127.0.0.1:9", 300);
        assert_eq!(out["reachable"], false);
    }

    #[test]
    fn status_without_probe_makes_no_network_calls_and_stays_unverified() {
        let out = status(None, false, "http://127.0.0.1:4099");
        assert_eq!(out["probe_enabled"], false);
        assert_eq!(out["endpoints"]["probed"], false);
        assert_eq!(out["summary"]["verified_end_to_end"], false);
        assert_eq!(out["maturity"], "experimental");
        assert!(out["summary"]["detected_tools"].is_array());
        assert_eq!(out["colab_mcp"]["verified_end_to_end"], false);
    }
}
