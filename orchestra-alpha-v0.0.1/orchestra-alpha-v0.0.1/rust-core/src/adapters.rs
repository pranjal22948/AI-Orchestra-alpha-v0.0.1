// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 â€” External adapter discovery (OpenCode, NVIDIA NOCA,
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
pub fn opencode_auth_header() -> Option<String> {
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

// ---------------------------------------------------------------------------
// OpenCode HTTP API adapter (v2.6.x, local `opencode serve`).
//
// Only loopback endpoints are accepted. Credentials come from environment
// variables (`OPENCODE_SERVER_PASSWORD` or `ORCHESTRA_OPENCODE_AUTH`) and are
// only ever placed in the Authorization header; they are never returned in
// results, errors, or audit output.
// ---------------------------------------------------------------------------

const OPENCODE_ADAPTER_ID: &str = "opencode-http/2.0-experimental";

/// Session ids are used as URL path segments; accept only the documented
/// `ses...` shape so a crafted id cannot change the request path.
fn valid_session_id(id: &str) -> bool {
    let id = id.trim();
    (4..=128).contains(&id.len())
        && id.starts_with("ses")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn bounded_clean_text(
    field: &str,
    text: &str,
    max_chars: usize,
) -> std::result::Result<String, String> {
    if text.chars().any(|c| c.is_control()) {
        return Err(format!("{field} contains control characters"));
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format!("{field} must not be empty"));
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!("{field} exceeds {max_chars} characters"));
    }
    Ok(trimmed.to_string())
}

fn http_json_method(
    method: &str,
    url: &str,
    auth: Option<&str>,
    body: Option<&Value>,
    timeout_ms: u64,
) -> Value {
    let timeout = timeout_ms.clamp(100, 300_000);
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout))
        .no_proxy()
        .build()
    {
        Ok(c) => c,
        Err(e) => return json!({"reachable": false, "error": format!("http client error: {e}")}),
    };
    let m = match reqwest::Method::from_bytes(method.as_bytes()) {
        Ok(m) => m,
        Err(_) => return json!({"reachable": false, "error": "invalid HTTP method"}),
    };
    let mut req = client.request(m, url).header("Accept", "application/json");
    if let Some(a) = auth {
        req = req.header("Authorization", a);
    }
    if let Some(b) = body {
        req = req.json(b);
    }
    match req.send() {
        Ok(resp) => {
            let status = resp.status().as_u16();
            if resp
                .content_length()
                .is_some_and(|len| len as usize > MAX_PROBE_BODY_BYTES)
            {
                return json!({"reachable": true, "http_status": status, "parsed": Value::Null, "auth_required": status == 401 || status == 403, "error": "response body exceeds probe limit"});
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
            let parsed = if bytes.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice::<Value>(&bytes).unwrap_or_else(|_| {
                    json!({"raw": String::from_utf8_lossy(&bytes).chars().take(512).collect::<String>()})
                })
            };
            json!({
                "reachable": true,
                "http_status": status,
                "auth_required": status == 401 || status == 403,
                "parsed": parsed,
            })
        }
        Err(e) => {
            let msg: String = e.to_string().chars().take(200).collect();
            json!({"reachable": false, "error": msg})
        }
    }
}

fn opencode_result(kind: &str, resp: Value, ok_status: u16) -> std::result::Result<Value, String> {
    let status = resp["http_status"].as_u64().unwrap_or(0);
    if resp["reachable"] != true {
        return Err(format!(
            "OpenCode endpoint unreachable: {}",
            resp["error"].as_str().unwrap_or("connection failed")
        ));
    }
    if resp["auth_required"] == true {
        return Err(format!(
            "OpenCode API authentication required or rejected (HTTP {status}); set OPENCODE_SERVER_PASSWORD or ORCHESTRA_OPENCODE_AUTH"
        ));
    }
    if resp.get("error").is_some() {
        return Err(format!(
            "OpenCode API response rejected: {}",
            resp["error"].as_str().unwrap_or("invalid response")
        ));
    }
    let parsed = resp["parsed"].clone();
    if status != ok_status as u64 {
        let detail = parsed
            .pointer("/error/message")
            .or_else(|| parsed.get("message"))
            .or_else(|| parsed.get("raw"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .take(200)
            .collect::<String>();
        return Err(format!("OpenCode API returned HTTP {status}: {detail}"));
    }
    Ok(json!({
        "adapter": OPENCODE_ADAPTER_ID,
        "operation": kind,
        "ok": true,
        "http_status": status,
        "data": parsed.get("data").cloned().unwrap_or(parsed),
        "verified_end_to_end": false,
    }))
}

/// Create an OpenCode session (`POST /api/session`). Optionally bound to a
/// model `(providerID, modelID)` and an absolute working directory.
pub fn opencode_create_session(
    base_url: &str,
    auth: Option<&str>,
    title: &str,
    directory: Option<&str>,
    model: Option<(&str, &str)>,
    timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    let title = bounded_clean_text("title", title, 200)?;
    let mut body = json!({"title": title});
    if let Some(dir) = directory {
        let dir = dir.trim();
        let absolute = dir.starts_with('/')
            || (dir.len() >= 3
                && dir.as_bytes()[1] == b':'
                && (dir.as_bytes()[2] == b'\\' || dir.as_bytes()[2] == b'/'));
        if !absolute || dir.chars().any(|c| c.is_control()) {
            return Err("directory must be an absolute path without control characters".into());
        }
        body["location"] = json!({"directory": dir});
    }
    if let Some((provider, id)) = model {
        let provider = bounded_clean_text("model provider", provider, 128)?;
        let id = bounded_clean_text("model id", id, 200)?;
        body["model"] = json!({"providerID": provider, "id": id});
    }
    let resp = http_json_method(
        "POST",
        &format!("{base}/api/session"),
        auth,
        Some(&body),
        timeout_ms,
    );
    opencode_result("session.create", resp, 200)
}

/// Send a prompt to an existing OpenCode session (`POST /api/session/{id}/prompt`).
/// Returns the queue receipt; this adapter does not claim the task completed.
pub fn opencode_prompt(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    text: &str,
    timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    if !valid_session_id(session_id) {
        return Err("invalid OpenCode session id".into());
    }
    let text = bounded_clean_text("prompt text", text, 32_768)?;
    let body = json!({"text": text});
    let resp = http_json_method(
        "POST",
        &format!("{base}/api/session/{}/prompt", session_id.trim()),
        auth,
        Some(&body),
        timeout_ms,
    );
    opencode_result("session.prompt", resp, 200)
}

/// Send a prompt to an existing OpenCode session (`POST /api/session/{id}/prompt`)
/// and poll session state + messages for up to `wait_ms`. Returns honestly with
/// `completed: false, timed_out: true` if the turn has not finished within the
/// bounded wait window (never claims completion on timeout).
pub fn opencode_prompt_and_wait(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    text: &str,
    wait_ms: u64,
    request_timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let sent = opencode_prompt(base_url, auth, session_id, text, request_timeout_ms)?;
    if wait_ms == 0 {
        return Ok(sent);
    }
    let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
    let poll_interval = Duration::from_millis(250);
    let mut polls = 0u64;
    let mut last_state = String::new();
    let mut last_assistant_text: Option<String> = None;
    let mut last_provider_error: Option<String> = None;
    let mut saw_busy = false;
    let mut prev_text_snapshot: Option<String> = None;
    let mut stable_text_polls = 0u32;
    while std::time::Instant::now() < deadline {
        polls += 1;
        let sess = opencode_get_session(base_url, auth, session_id, request_timeout_ms)?;
        let sdata = &sess["data"];
        let status = sdata["status"]
            .as_str()
            .or_else(|| sdata["state"].as_str())
            .or_else(|| sdata["status"]["type"].as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let time_busy_present = sdata
            .get("time")
            .and_then(|t| t.get("busy"))
            .is_some_and(|v| !v.is_null());
        if time_busy_present {
            saw_busy = true;
        }
        last_state = if !status.is_empty() {
            status.clone()
        } else if time_busy_present {
            "busy".to_string()
        } else {
            "idle".to_string()
        };
        let finished = matches!(status.as_str(), "idle" | "completed" | "done" | "error")
            || sdata["busy"].as_bool() == Some(false)
            || sdata["completed"].as_bool() == Some(true)
            || (status.is_empty() && saw_busy && !time_busy_present);
        if finished || polls % 4 == 0 {
            let msgs = opencode_messages(base_url, auth, session_id, request_timeout_ms)?;
            if let Some(arr) = msgs["data"].as_array() {
                // Support both OpenCode v2.6 (newest-first, `type: "assistant"`, `content: [...]`)
                // and legacy/mock shapes (`role: "assistant"`, `parts: [...]`).
                for m in arr.iter() {
                    let role = m["type"]
                        .as_str()
                        .or_else(|| m["role"].as_str())
                        .or_else(|| m["info"]["role"].as_str())
                        .unwrap_or("");
                    if role == "assistant" {
                        if let Some(err_msg) = m
                            .get("retry")
                            .and_then(|r| r.get("error"))
                            .and_then(|e| e.get("message"))
                            .and_then(Value::as_str)
                            .or_else(|| {
                                m.get("error")
                                    .and_then(|e| e.get("message"))
                                    .and_then(Value::as_str)
                            })
                        {
                            last_provider_error = Some(err_msg.to_string());
                        }
                        if let Some(t) = m["text"].as_str() {
                            if !t.is_empty() {
                                last_assistant_text = Some(t.to_string());
                                break;
                            }
                        }
                        for key in ["content", "parts"] {
                            if let Some(parts) = m[key].as_array() {
                                let joined: String = parts
                                    .iter()
                                    .filter_map(|p| {
                                        if p["type"].as_str() == Some("text") {
                                            p["text"].as_str()
                                        } else {
                                            None
                                        }
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                if !joined.is_empty() {
                                    last_assistant_text = Some(joined);
                                    break;
                                }
                            }
                        }
                        if last_assistant_text.is_some() {
                            break;
                        }
                    }
                }
            }
            if let Some(cur) = &last_assistant_text {
                if prev_text_snapshot.as_deref() == Some(cur.as_str()) {
                    stable_text_polls = stable_text_polls.saturating_add(1);
                } else {
                    prev_text_snapshot = Some(cur.clone());
                    stable_text_polls = 0;
                }
            }
            // OpenCode v2.6.6 can keep `data.time.busy` populated after emitting the
            // final assistant text; treat unchanged non-empty text across 2 message
            // polls (~2 s) with no provider error as completed.
            let text_stabilized = last_assistant_text.is_some()
                && last_provider_error.is_none()
                && stable_text_polls >= 2;
            if finished || (last_assistant_text.is_some() && !time_busy_present) || text_stabilized
            {
                let effective_state = if text_stabilized && last_state == "busy" {
                    "completed".to_string()
                } else {
                    last_state.clone()
                };
                return Ok(json!({
                    "adapter": OPENCODE_ADAPTER_ID,
                    "operation": "session.prompt_and_wait",
                    "ok": true,
                    "completed": status != "error" && last_provider_error.is_none(),
                    "timed_out": false,
                    "session_status": effective_state,
                    "polls": polls,
                    "assistant_text": last_assistant_text,
                    "provider_error": last_provider_error,
                    "tokens": sdata.get("tokens").cloned().unwrap_or(Value::Null),
                    "cost": sdata.get("cost").cloned().unwrap_or(Value::Null),
                    "messages": msgs["data"],
                    "prompt_receipt": sent["data"],
                }));
            }
        }
        std::thread::sleep(poll_interval);
    }
    Ok(json!({
        "adapter": OPENCODE_ADAPTER_ID,
        "operation": "session.prompt_and_wait",
        "ok": true,
        "completed": false,
        "timed_out": true,
        "wait_ms": wait_ms,
        "session_status": last_state,
        "polls": polls,
        "assistant_text": last_assistant_text,
        "provider_error": last_provider_error,
        "prompt_receipt": sent["data"],
    }))
}

/// Cancel/abort running work in a session (`POST /api/session/{id}/interrupt`).
pub fn opencode_interrupt(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    if !valid_session_id(session_id) {
        return Err("invalid OpenCode session id".into());
    }
    let resp = http_json_method(
        "POST",
        &format!("{base}/api/session/{}/interrupt", session_id.trim()),
        auth,
        None,
        timeout_ms,
    );
    opencode_result("session.interrupt", resp, 200)
}

/// Read a session's current state (`GET /api/session/{id}`).
pub fn opencode_get_session(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    if !valid_session_id(session_id) {
        return Err("invalid OpenCode session id".into());
    }
    let resp = http_json_method(
        "GET",
        &format!("{base}/api/session/{}", session_id.trim()),
        auth,
        None,
        timeout_ms,
    );
    opencode_result("session.get", resp, 200)
}

/// Read session messages (`GET /api/session/{id}/message`), bounded by the
/// adapter response limit.
pub fn opencode_messages(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    if !valid_session_id(session_id) {
        return Err("invalid OpenCode session id".into());
    }
    let resp = http_json_method(
        "GET",
        &format!("{base}/api/session/{}/message", session_id.trim()),
        auth,
        None,
        timeout_ms,
    );
    opencode_result("session.messages", resp, 200)
}

/// Delete an OpenCode session (`DELETE /api/session/{id}`).
pub fn opencode_delete_session(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    timeout_ms: u64,
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    if !valid_session_id(session_id) {
        return Err("invalid OpenCode session id".into());
    }
    let resp = http_json_method(
        "DELETE",
        &format!("{base}/api/session/{}", session_id.trim()),
        auth,
        None,
        timeout_ms,
    );
    opencode_result("session.delete", resp, 204)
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
        "opencode_adapter": opencode_adapter_status(opencode_url, false, false),
        "openclaw_adapter": crate::openclaw::openclaw_status(None, false),
        "basalt_adapter": if probe {
            crate::basalt::probe_basalt(&crate::basalt::BasaltConfig::rtx5090_qwen4_nvfp4_target())
        } else {
            json!({"backend": "basalt", "probed": false, "fallback_backend": "llamacpp"})
        },
        "basalt_profiles": crate::basalt::operating_profiles_json(),
        "sandbox": crate::sandbox::probe_bwrap(Path::new("bwrap")),
        "heterogeneous": crate::basalt::probe_heterogeneous_devices(),
        "summary": {
            "detected_tools": detected_tools,
            "reachable_local_endpoints": reachable_endpoints,
            "verified_end_to_end": false,
            "external_adapters_disabled_by_default": true,
        },
        "note": "Discovery uses documented CLI/HTTP/config interfaces only. Detection or reachability is not end-to-end verification.",
    })
}

/// Honest OpenCode adapter status: disabled by default until explicitly enabled,
/// loopback-only, and never claims end-to-end verification from mere probing.
pub fn opencode_adapter_status(base_url: &str, enabled: bool, probe: bool) -> Value {
    let loopback_res = loopback_base(base_url);
    let loopback_ok = loopback_res.is_ok();
    let auth_configured = opencode_auth_header().is_some();
    let probe_info = if enabled && probe && loopback_ok {
        probe_opencode_api(base_url, opencode_auth_header().as_deref(), 1500)
    } else {
        json!({
            "reachable": false,
            "verified": false,
            "auth_required": false,
        })
    };
    let configured = enabled && loopback_ok && auth_configured;
    let status = if !enabled {
        "disabled_by_default"
    } else if !loopback_ok {
        "blocked_non_loopback"
    } else if !auth_configured {
        "not_configured_missing_auth"
    } else if probe_info["verified"] == true {
        "reachable_unverified"
    } else {
        "configured_unreachable"
    };
    json!({
        "adapter": OPENCODE_ADAPTER_ID,
        "enabled": enabled,
        "disabled_by_default": true,
        "configured": configured,
        "auth_configured": auth_configured,
        "endpoint": base_url.trim(),
        "loopback_only": loopback_ok,
        "reachable": probe_info["reachable"],
        "verified_end_to_end": false,
        "status": status,
        "error": loopback_res.err(),
    })
}

/// Bounded Nexus specialist coordination & external adapter status (First Ideology:
/// single shared local model, max 2 active slots, external adapters disabled by default).
pub fn nexus_capabilities_json(_root: Option<&Path>) -> Value {
    json!({
        "nexus": "orchestra-nexus/2.0",
        "first_ideology": true,
        "shared_local_model_only": true,
        "max_concurrent_slots": 2,
        "opencode": opencode_adapter_status("http://127.0.0.1:4099", false, false),
        "openclaw": crate::openclaw::openclaw_status(None, false),
        "verified_end_to_end": false,
    })
}

/// Bounded, session-filtered Server-Sent Events (SSE) parser for OpenCode
/// incremental streaming updates.
pub struct OpencodeSseStreamState {
    pub session_id: String,
    pub accumulated_text: String,
    pub completed: bool,
    pub failed: bool,
    pub events_seen: u64,
    max_seen_ids: usize,
    seen_ids: std::collections::VecDeque<String>,
}

impl OpencodeSseStreamState {
    pub fn new(session_id: impl Into<String>, max_seen_ids: usize) -> Self {
        Self {
            session_id: session_id.into(),
            accumulated_text: String::new(),
            completed: false,
            failed: false,
            events_seen: 0,
            max_seen_ids: max_seen_ids.max(8),
            seen_ids: std::collections::VecDeque::new(),
        }
    }

    /// Parse one blank-line-delimited SSE frame. Returns `Some(event_json)`
    /// only for unseen events belonging to `self.session_id`.
    pub fn ingest_block(&mut self, block: &str) -> Option<Value> {
        let mut sse_id: Option<String> = None;
        let mut data_lines: Vec<&str> = Vec::new();
        for raw_line in block.lines() {
            let line = raw_line.trim_end_matches('\r');
            if line.starts_with(':') || line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("id:") {
                sse_id = Some(rest.trim().to_string());
            } else if let Some(rest) = line.strip_prefix("data:") {
                data_lines.push(rest.trim_start());
            }
        }
        if data_lines.is_empty() {
            return None;
        }
        let payload_str = data_lines.join("\n");
        let parsed: Value = serde_json::from_str(&payload_str).ok()?;
        let event_id = sse_id
            .or_else(|| parsed.get("id").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        if !event_id.is_empty() && self.seen_ids.iter().any(|s| s == &event_id) {
            return None;
        }
        let props = parsed.get("properties").unwrap_or(&parsed);
        let ev_session = props
            .get("sessionID")
            .or_else(|| props.get("session_id"))
            .or_else(|| parsed.get("sessionID"))
            .and_then(Value::as_str);
        if let Some(sid) = ev_session {
            if sid != self.session_id {
                return None;
            }
        } else {
            // Strictly filter out events without an explicit matching session ID.
            return None;
        }
        if !event_id.is_empty() {
            if self.seen_ids.len() >= self.max_seen_ids {
                self.seen_ids.pop_front();
            }
            self.seen_ids.push_back(event_id.clone());
        }
        self.events_seen += 1;
        let ev_type = parsed
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if ev_type == "session.idle" {
            self.completed = true;
            return Some(json!({
                "kind": "completed",
                "type": ev_type,
                "session_id": self.session_id,
                "event_id": event_id,
            }));
        }
        if ev_type.contains("error") {
            self.failed = true;
            return Some(json!({
                "kind": "error",
                "type": ev_type,
                "session_id": self.session_id,
                "event_id": event_id,
                "detail": props.get("error").cloned().unwrap_or(Value::Null),
            }));
        }
        if let Some(delta) = props.get("delta").and_then(Value::as_str) {
            if !delta.is_empty() {
                self.accumulated_text.push_str(delta);
                return Some(json!({
                    "kind": "text_delta",
                    "type": ev_type,
                    "session_id": self.session_id,
                    "event_id": event_id,
                    "text": delta,
                }));
            }
        }
        Some(json!({
            "kind": "event",
            "type": ev_type,
            "session_id": self.session_id,
            "event_id": event_id,
        }))
    }
}

/// Connect to OpenCode's loopback SSE event stream (`GET {base}/api/event`),
/// filter events strictly to `session_id`, deduplicate event IDs, handle
/// multiline/chunked SSE frames safely, and invoke `on_event` incrementally as
/// each event arrives (before the stream closes).
#[allow(clippy::too_many_arguments)]
pub fn opencode_stream_session_events(
    base_url: &str,
    auth: Option<&str>,
    session_id: &str,
    wait_ms: u64,
    max_events: usize,
    request_timeout_ms: u64,
    mut on_event: impl FnMut(&Value),
) -> std::result::Result<Value, String> {
    let base = loopback_base(base_url)?;
    if !valid_session_id(session_id) {
        return Err("invalid OpenCode session id".into());
    }
    let timeout = Duration::from_millis(request_timeout_ms.clamp(500, 120_000));
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(timeout.min(Duration::from_secs(10)))
        .timeout(
            Duration::from_millis(wait_ms.clamp(500, 300_000))
                .saturating_add(Duration::from_secs(2)),
        )
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("failed to build SSE HTTP client: {e}"))?;
    let mut req = client
        .get(format!("{base}/api/event"))
        .header("Accept", "text/event-stream");
    if let Some(a) = auth.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.header("Authorization", a);
    }
    let resp = req
        .send()
        .map_err(|e| format!("OpenCode SSE connect failed: {e}"))?;
    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Err("OpenCode SSE authentication required (set OPENCODE_SERVER_PASSWORD or ORCHESTRA_OPENCODE_AUTH)".into());
    }
    if !(200..300).contains(&status) {
        return Err(format!("OpenCode SSE endpoint returned HTTP {status}"));
    }

    let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms.clamp(200, 300_000));
    use std::io::BufRead as _;
    let mut reader = std::io::BufReader::new(resp);
    let mut line = String::new();
    let mut block = String::new();
    let mut state = OpencodeSseStreamState::new(session_id.trim(), 256);
    let cap = max_events.clamp(1, 2000);
    let mut timed_out = false;
    let mut emitted = 0usize;

    loop {
        if std::time::Instant::now() >= deadline {
            timed_out = true;
            break;
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if block.len().saturating_add(line.len()) > MAX_HTTP_BODY_BYTES {
                    return Err("SSE event frame exceeded maximum allowed size".into());
                }
                if line == "\n" || line == "\r\n" {
                    if !block.trim().is_empty() {
                        if let Some(ev) = state.ingest_block(&block) {
                            emitted += 1;
                            on_event(&ev);
                            if state.completed || state.failed || emitted >= cap {
                                break;
                            }
                        }
                        block.clear();
                    }
                } else {
                    block.push_str(&line);
                }
            }
            Err(e) => {
                if state.completed || state.failed {
                    break;
                }
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock
                {
                    timed_out = true;
                    break;
                }
                return Err(format!("OpenCode SSE read error: {e}"));
            }
        }
    }
    if !block.trim().is_empty() && !state.completed && !state.failed && emitted < cap {
        if let Some(ev) = state.ingest_block(&block) {
            emitted += 1;
            on_event(&ev);
        }
    }
    Ok(json!({
        "adapter": OPENCODE_ADAPTER_ID,
        "operation": "session.stream",
        "ok": !state.failed,
        "completed": state.completed,
        "failed": state.failed,
        "timed_out": timed_out && !state.completed && !state.failed,
        "session_id": state.session_id,
        "events_emitted": emitted,
        "assistant_text": state.accumulated_text,
    }))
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

    type Captured = std::sync::Arc<std::sync::Mutex<Vec<(String, String, String, String)>>>;

    struct ScriptedServer {
        base: String,
        captured: Captured,
    }

    /// Serve one HTTP response per scripted entry, capturing method, path,
    /// Authorization header and body of each request.
    fn spawn_scripted(responses: Vec<(&'static str, &'static str)>) -> ScriptedServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let captured = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let cap = captured.clone();
        std::thread::spawn(move || {
            for (status_line, body) in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let mut content_length = 0usize;
                loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&raw[..pos]).to_ascii_lowercase();
                        for line in head.lines() {
                            if let Some(v) = line.strip_prefix("content-length:") {
                                content_length = v.trim().parse().unwrap_or(0);
                            }
                        }
                        if raw.len() >= pos + 4 + content_length {
                            break;
                        }
                    }
                }
                let split = raw
                    .windows(4)
                    .position(|w| w == b"\r\n\r\n")
                    .map(|p| (p, p + 4))
                    .unwrap_or((raw.len(), raw.len()));
                let head = String::from_utf8_lossy(&raw[..split.0]).into_owned();
                let body_bytes = &raw[split.1..];
                let mut lines = head.lines();
                let request_line = lines.next().unwrap_or("").to_string();
                let mut parts = request_line.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("").to_string();
                let auth = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("authorization:")
                            .map(|v| v.trim().to_string())
                    })
                    .unwrap_or_default();
                cap.lock().unwrap().push((
                    method,
                    path,
                    auth,
                    String::from_utf8_lossy(body_bytes).into_owned(),
                ));
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        ScriptedServer {
            base: format!("http://{addr}"),
            captured,
        }
    }

    #[test]
    fn opencode_adapter_lifecycle_uses_documented_routes_and_envelopes() {
        let srv = spawn_scripted(vec![
            (
                "200 OK",
                r#"{"data":{"id":"ses_abc123","title":"Orchestra smoke"}}"#,
            ),
            ("200 OK", r#"{"data":{"id":"msg_1","status":"queued"}}"#),
            ("200 OK", r#"{"data":{"interrupted":true}}"#),
            (
                "200 OK",
                r#"{"data":{"id":"ses_abc123","title":"Orchestra smoke"}}"#,
            ),
            ("200 OK", r#"{"data":[]}"#),
            ("204 No Content", ""),
        ]);
        let auth = "Basic b3BlbmNvZGU6c2VjcmV0";
        let created = opencode_create_session(
            &srv.base,
            Some(auth),
            "Orchestra smoke",
            Some("D:\\AI-Orchestra-Dev"),
            Some(("local", "qwen3-8b")),
            5000,
        )
        .unwrap();
        assert_eq!(created["data"]["id"], "ses_abc123");
        assert_eq!(created["verified_end_to_end"], false);
        let prompted =
            opencode_prompt(&srv.base, Some(auth), "ses_abc123", "Reply with ok", 5000).unwrap();
        assert_eq!(prompted["data"]["status"], "queued");
        opencode_interrupt(&srv.base, Some(auth), "ses_abc123", 5000).unwrap();
        let got = opencode_get_session(&srv.base, Some(auth), "ses_abc123", 5000).unwrap();
        assert_eq!(got["data"]["title"], "Orchestra smoke");
        let msgs = opencode_messages(&srv.base, Some(auth), "ses_abc123", 5000).unwrap();
        assert!(msgs["data"].as_array().unwrap().is_empty());
        let deleted = opencode_delete_session(&srv.base, Some(auth), "ses_abc123", 5000).unwrap();
        assert_eq!(deleted["http_status"], 204);

        let reqs = srv.captured.lock().unwrap().clone();
        assert_eq!(reqs.len(), 6);
        assert_eq!(
            (reqs[0].0.as_str(), reqs[0].1.as_str()),
            ("POST", "/api/session")
        );
        let create_body: Value = serde_json::from_str(&reqs[0].3).unwrap();
        assert_eq!(create_body["title"], "Orchestra smoke");
        assert_eq!(create_body["model"]["providerID"], "local");
        assert_eq!(create_body["model"]["id"], "qwen3-8b");
        assert_eq!(create_body["location"]["directory"], "D:\\AI-Orchestra-Dev");
        assert_eq!(
            reqs[0].2.to_ascii_lowercase(),
            auth.to_ascii_lowercase(),
            "auth header must be sent"
        );
        assert_eq!(
            (reqs[1].0.as_str(), reqs[1].1.as_str()),
            ("POST", "/api/session/ses_abc123/prompt")
        );
        assert_eq!(
            serde_json::from_str::<Value>(&reqs[1].3).unwrap()["text"],
            "Reply with ok"
        );
        assert_eq!(
            (reqs[2].0.as_str(), reqs[2].1.as_str()),
            ("POST", "/api/session/ses_abc123/interrupt")
        );
        assert_eq!(
            (reqs[3].0.as_str(), reqs[3].1.as_str()),
            ("GET", "/api/session/ses_abc123")
        );
        assert_eq!(
            (reqs[4].0.as_str(), reqs[4].1.as_str()),
            ("GET", "/api/session/ses_abc123/message")
        );
        assert_eq!(
            (reqs[5].0.as_str(), reqs[5].1.as_str()),
            ("DELETE", "/api/session/ses_abc123")
        );
    }

    #[test]
    fn opencode_adapter_rejects_injection_non_loopback_and_bad_input_before_network() {
        // None of these may open a connection.
        for bad_id in [
            "",
            "../api/info",
            "ses/abc",
            "msg_abc123",
            "foo",
            "ses_abc 123",
            "ses_abc123?x=1",
        ] {
            assert!(
                opencode_prompt("http://127.0.0.1:9", None, bad_id, "hi", 1000).is_err(),
                "session id {bad_id:?} must be rejected"
            );
            assert!(opencode_interrupt("http://127.0.0.1:9", None, bad_id, 1000).is_err());
            assert!(opencode_delete_session("http://127.0.0.1:9", None, bad_id, 1000).is_err());
            assert!(opencode_get_session("http://127.0.0.1:9", None, bad_id, 1000).is_err());
        }
        for bad_base in [
            "http://example.com:4099",
            "https://127.0.0.1:4099",
            "http://u:p@127.0.0.1:4099",
        ] {
            assert!(opencode_create_session(bad_base, None, "t", None, None, 1000).is_err());
        }
        assert!(
            opencode_create_session("http://127.0.0.1:9", None, "  ", None, None, 1000).is_err()
        );
        assert!(
            opencode_create_session("http://127.0.0.1:9", None, "bad\nline", None, None, 1000)
                .is_err()
        );
        assert!(opencode_create_session(
            "http://127.0.0.1:9",
            None,
            "t",
            Some("relative/dir"),
            None,
            1000
        )
        .is_err());
        assert!(opencode_prompt(
            "http://127.0.0.1:9",
            None,
            "ses_abc123",
            "bad\u{0000}text",
            1000
        )
        .is_err());
        let huge = "x".repeat(40_000);
        assert!(opencode_prompt("http://127.0.0.1:9", None, "ses_abc123", &huge, 1000).is_err());
    }

    #[test]
    fn opencode_adapter_auth_failures_and_errors_never_leak_credentials() {
        let srv = spawn_scripted(vec![
            (
                "401 Unauthorized",
                r#"{"error":{"message":"unauthorized"}}"#,
            ),
            (
                "404 Not Found",
                r#"{"error":{"message":"session not found"}}"#,
            ),
            ("500 Internal Server Error", "not json"),
        ]);
        let secret_auth = "Basic c2VjcmV0LXBhc3N3b3Jk";
        let err =
            opencode_get_session(&srv.base, Some(secret_auth), "ses_missing1", 5000).unwrap_err();
        assert!(err.contains("authentication required"), "{err}");
        assert!(
            !err.contains("secret") && !err.contains(secret_auth),
            "{err}"
        );
        let err =
            opencode_prompt(&srv.base, Some(secret_auth), "ses_missing1", "hi", 5000).unwrap_err();
        assert!(
            err.contains("404") && err.contains("session not found"),
            "{err}"
        );
        assert!(!err.contains(secret_auth));
        let err =
            opencode_interrupt(&srv.base, Some(secret_auth), "ses_missing1", 5000).unwrap_err();
        assert!(err.contains("500") && !err.contains(secret_auth), "{err}");
    }

    #[test]
    fn opencode_sse_parser_filters_sessions_and_deduplicates_events() {
        let mut st = OpencodeSseStreamState::new("ses_target", 64);

        // Wrong session must be ignored.
        let other = "data: {\"id\":\"ev-1\",\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_other\",\"delta\":\"noise\"}}\n\n";
        assert!(st.ingest_block(other).is_none());

        // Matching incremental text delta.
        let ev1 = "id: ev-2\ndata: {\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_target\",\"delta\":\"Hello \"}}\n\n";
        let p1 = st.ingest_block(ev1).expect("delta 1");
        assert_eq!(p1["kind"], "text_delta");
        assert_eq!(p1["text"], "Hello ");

        // Duplicate event ID must be suppressed.
        assert!(st.ingest_block(ev1).is_none());

        // Second delta appends cleanly.
        let ev2 = "id: ev-3\ndata: {\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_target\",\"delta\":\"world\"}}\n\n";
        let p2 = st.ingest_block(ev2).expect("delta 2");
        assert_eq!(p2["kind"], "text_delta");
        assert_eq!(st.accumulated_text, "Hello world");

        // Session idle marks completion.
        let done = "id: ev-4\ndata: {\"type\":\"session.idle\",\"properties\":{\"sessionID\":\"ses_target\"}}\n\n";
        let p3 = st.ingest_block(done).expect("idle");
        assert_eq!(p3["kind"], "completed");
        assert!(st.completed);
    }

    #[test]
    fn opencode_live_sse_stream_delivers_incremental_deltas() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 1024];
                let _ = stream.read(&mut req_buf);
                let headers = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(headers.as_bytes());
                let _ = stream.flush();
                let frames = [
                    "id: 1\ndata: {\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_other\",\"delta\":\"skip\"}}\n\n",
                    "id: 2\ndata: {\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_live\",\"delta\":\"Hi \"}}\n\n",
                    "id: 2\ndata: {\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_live\",\"delta\":\"Hi \"}}\n\n",
                    "id: 3\ndata: {\"type\":\"message.part.updated\",\"properties\":{\"sessionID\":\"ses_live\",\"delta\":\"there!\"}}\n\n",
                    "id: 4\ndata: {\"type\":\"session.idle\",\"properties\":{\"sessionID\":\"ses_live\"}}\n\n",
                ];
                for f in frames {
                    let _ = stream.write_all(f.as_bytes());
                    let _ = stream.flush();
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });

        let mut seen = Vec::new();
        let summary = opencode_stream_session_events(
            &format!("http://{addr}"),
            None,
            "ses_live",
            5000,
            20,
            2000,
            |ev| seen.push(ev.clone()),
        )
        .unwrap();
        let _ = handle.join();
        assert_eq!(summary["completed"], true);
        assert_eq!(summary["assistant_text"], "Hi there!");
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[0]["text"], "Hi ");
        assert_eq!(seen[1]["text"], "there!");
        assert_eq!(seen[2]["kind"], "completed");
    }

    #[test]
    fn opencode_and_nexus_stay_disabled_by_default_and_loopback_only() {
        let off = opencode_adapter_status("http://127.0.0.1:4099", false, true);
        assert_eq!(off["enabled"], false);
        assert_eq!(off["disabled_by_default"], true);
        assert_eq!(off["configured"], false);
        assert_eq!(off["reachable"], false);
        assert_eq!(off["status"], "disabled_by_default");
        assert_eq!(off["verified_end_to_end"], false);

        let remote = opencode_adapter_status("https://evil.example:4099", true, true);
        assert_eq!(remote["loopback_only"], false);
        assert_eq!(remote["status"], "blocked_non_loopback");

        let nexus = nexus_capabilities_json(None);
        assert_eq!(nexus["max_concurrent_slots"], 2);
        assert_eq!(nexus["first_ideology"], true);
        assert_eq!(nexus["opencode"]["status"], "disabled_by_default");
        assert_eq!(nexus["openclaw"]["status"], "disabled_by_default");
    }
}
