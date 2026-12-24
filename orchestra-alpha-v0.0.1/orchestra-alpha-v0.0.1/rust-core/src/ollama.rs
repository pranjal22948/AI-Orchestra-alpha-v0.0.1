// SPDX-License-Identifier: Apache-2.0
//! Operational loopback-only Ollama execution adapter.
//!
//! Safety guarantees:
//! - Loopback-only (`127.0.0.1`, `localhost`, `[::1]`) via strict `reqwest::Url::parse`.
//! - Disables redirects and system proxies so requests never leave loopback.
//! - Shield-gated (`net.request`) with optional hash-chained audit logging.
//! - Supports model discovery (`/api/tags`), metadata (`/api/show`), non-streaming
//!   chat (`/api/chat`), NDJSON streaming with cooperative `AtomicBool` cancellation,
//!   and real token accounting.
//! - Never marks model output as independently verified (`verified: false`).
#![allow(dead_code)]

use crate::shield::{self, Effect, Policy};
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const OLLAMA_DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";

pub fn validate_loopback_base(url: &str) -> Result<String, String> {
    let trimmed = url.trim().trim_end_matches('/');
    let parsed = reqwest::Url::parse(trimmed).map_err(|e| format!("invalid Ollama URL: {e}"))?;
    if parsed.scheme() != "http" {
        return Err("Ollama adapter allows loopback http:// URLs only".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Ollama URL must not contain embedded credentials".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("Ollama URL must not contain query or fragment".into());
    }
    let host = parsed.host_str().unwrap_or("");
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(format!("refusing non-loopback Ollama host '{host}'"));
    }
    Ok(trimmed.to_string())
}

fn build_client(timeout_ms: u64) -> Result<Client, String> {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(timeout_ms.clamp(250, 120_000)))
        .build()
        .map_err(|e| format!("failed to build Ollama HTTP client: {e}"))
}

fn enforce_shield(
    base: &str,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
) -> Result<(), String> {
    if let Some(pol) = policy {
        let dec = shield::evaluate(pol, "net.request", base)?;
        if let Some(ap) = audit_path {
            let _ = shield::append_audit(ap, actor, &dec);
        }
        if dec.effect != Effect::Allow {
            return Err(format!(
                "Shield denied Ollama request ({:?}: {})",
                dec.effect, dec.reason
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct OllamaChatRequest {
    pub base_url: String,
    pub model: String,
    pub prompt: String,
    pub num_ctx: Option<u32>,
    pub num_predict: Option<u32>,
    pub timeout_ms: u64,
}

#[derive(Clone, Debug)]
pub struct OllamaChatResult {
    pub model: String,
    pub content: String,
    pub prompt_eval_count: Option<u64>,
    pub eval_count: Option<u64>,
    pub total_duration_ns: Option<u64>,
    pub elapsed_ms: u64,
    pub cancelled: bool,
    pub completed: bool,
    pub verified: bool,
}

impl OllamaChatResult {
    pub fn to_json(&self) -> Value {
        json!({
            "backend": "ollama",
            "model": self.model,
            "content": self.content,
            "prompt_eval_count": self.prompt_eval_count,
            "eval_count": self.eval_count,
            "total_duration_ns": self.total_duration_ns,
            "elapsed_ms": self.elapsed_ms,
            "cancelled": self.cancelled,
            "completed": self.completed,
            "verified": self.verified,
        })
    }
}

pub fn list_models(
    base_url: &str,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
    timeout_ms: u64,
) -> Result<Value, String> {
    let base = validate_loopback_base(base_url)?;
    enforce_shield(&base, policy, audit_path, actor)?;
    let client = build_client(timeout_ms)?;
    let resp = client
        .get(format!("{base}/api/tags"))
        .send()
        .map_err(|e| format!("Ollama /api/tags failed: {e}"))?;
    let status = resp.status().as_u16();
    let body: Value = resp
        .json()
        .map_err(|e| format!("invalid Ollama /api/tags JSON (HTTP {status}): {e}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("Ollama /api/tags returned HTTP {status}"));
    }
    Ok(body)
}

pub fn show_model(
    base_url: &str,
    model: &str,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
    timeout_ms: u64,
) -> Result<Value, String> {
    let base = validate_loopback_base(base_url)?;
    enforce_shield(&base, policy, audit_path, actor)?;
    let client = build_client(timeout_ms)?;
    let resp = client
        .post(format!("{base}/api/show"))
        .json(&json!({ "name": model }))
        .send()
        .map_err(|e| format!("Ollama /api/show failed: {e}"))?;
    let status = resp.status().as_u16();
    let body: Value = resp
        .json()
        .map_err(|e| format!("invalid Ollama /api/show JSON (HTTP {status}): {e}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("Ollama /api/show returned HTTP {status}"));
    }
    Ok(body)
}

fn build_chat_payload(req: &OllamaChatRequest, stream: bool) -> Value {
    let mut opts = json!({});
    if let Some(ctx) = req.num_ctx {
        opts["num_ctx"] = json!(ctx);
    }
    if let Some(np) = req.num_predict {
        opts["num_predict"] = json!(np);
    }
    let mut payload = json!({
        "model": req.model,
        "messages": [{"role": "user", "content": req.prompt}],
        "stream": stream,
    });
    if opts.as_object().is_some_and(|o| !o.is_empty()) {
        payload["options"] = opts;
    }
    payload
}

pub fn chat_once(
    req: &OllamaChatRequest,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
) -> Result<OllamaChatResult, String> {
    let base = validate_loopback_base(&req.base_url)?;
    enforce_shield(&base, policy, audit_path, actor)?;
    let client = build_client(req.timeout_ms)?;
    let started = Instant::now();
    let resp = client
        .post(format!("{base}/api/chat"))
        .json(&build_chat_payload(req, false))
        .send()
        .map_err(|e| format!("Ollama /api/chat failed: {e}"))?;
    let status = resp.status().as_u16();
    let body: Value = resp
        .json()
        .map_err(|e| format!("invalid Ollama /api/chat JSON (HTTP {status}): {e}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("Ollama /api/chat returned HTTP {status}: {body}"));
    }
    let content = body["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();
    Ok(OllamaChatResult {
        model: req.model.clone(),
        content,
        prompt_eval_count: body["prompt_eval_count"].as_u64(),
        eval_count: body["eval_count"].as_u64(),
        total_duration_ns: body["total_duration"].as_u64(),
        elapsed_ms: started.elapsed().as_millis() as u64,
        cancelled: false,
        completed: body["done"].as_bool().unwrap_or(true),
        verified: false,
    })
}

pub fn chat_stream<F>(
    req: &OllamaChatRequest,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
    cancel: &AtomicBool,
    mut on_delta: F,
) -> Result<OllamaChatResult, String>
where
    F: FnMut(&str),
{
    let base = validate_loopback_base(&req.base_url)?;
    enforce_shield(&base, policy, audit_path, actor)?;
    let client = build_client(req.timeout_ms)?;
    let started = Instant::now();
    let resp = client
        .post(format!("{base}/api/chat"))
        .json(&build_chat_payload(req, true))
        .send()
        .map_err(|e| format!("Ollama /api/chat stream failed: {e}"))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("Ollama /api/chat stream returned HTTP {status}"));
    }
    let reader = BufReader::new(resp);
    let mut full = String::new();
    let mut prompt_eval = None;
    let mut eval_count = None;
    let mut total_dur = None;
    let mut done = false;
    let mut cancelled = false;

    for line_res in reader.lines() {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        let line = line_res.map_err(|e| format!("Ollama stream read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let chunk: Value = serde_json::from_str(trimmed)
            .map_err(|e| format!("invalid Ollama NDJSON chunk: {e}"))?;
        if let Some(delta) = chunk["message"]["content"].as_str() {
            if !delta.is_empty() {
                on_delta(delta);
                full.push_str(delta);
            }
        }
        if chunk["done"].as_bool().unwrap_or(false) {
            done = true;
            prompt_eval = chunk["prompt_eval_count"].as_u64();
            eval_count = chunk["eval_count"].as_u64();
            total_dur = chunk["total_duration"].as_u64();
            break;
        }
    }

    Ok(OllamaChatResult {
        model: req.model.clone(),
        content: full,
        prompt_eval_count: prompt_eval,
        eval_count,
        total_duration_ns: total_dur,
        elapsed_ms: started.elapsed().as_millis() as u64,
        cancelled,
        completed: done && !cancelled,
        verified: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn mock_server(
        status: &str,
        content_type: &str,
        body: String,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        let content_type = content_type.to_string();
        let h = thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), h)
    }

    #[test]
    fn rejects_non_loopback_and_userinfo_bypass() {
        assert!(validate_loopback_base("https://example.com:11434").is_err());
        assert!(validate_loopback_base("http://127.0.0.1@evil.example:11434").is_err());
        assert!(validate_loopback_base("http://0.0.0.0:11434").is_err());
        assert!(validate_loopback_base("http://127.0.0.1:11434").is_ok());
        assert!(validate_loopback_base("http://[::1]:11434").is_ok());
    }

    #[test]
    fn chat_once_and_shield_deny_work_honestly() {
        let body = json!({
            "message": {"role": "assistant", "content": "OK"},
            "done": true,
            "prompt_eval_count": 7,
            "eval_count": 2,
            "total_duration": 123456u64
        })
        .to_string();
        let (url, h) = mock_server("200 OK", "application/json", body);
        let req = OllamaChatRequest {
            base_url: url,
            model: "test-model".into(),
            prompt: "ping".into(),
            num_ctx: Some(1024),
            num_predict: Some(32),
            timeout_ms: 2000,
        };
        let res = chat_once(&req, None, None, "test").unwrap();
        h.join().unwrap();
        assert_eq!(res.content, "OK");
        assert_eq!(res.prompt_eval_count, Some(7));
        assert_eq!(res.eval_count, Some(2));
        assert!(res.completed);
        assert!(!res.verified);

        let deny_pol = Policy {
            version: 1,
            default_effect: Effect::Deny,
            rules: vec![shield::Rule {
                id: "deny-net".into(),
                action: "net.request".into(),
                resource: "*".into(),
                effect: Effect::Deny,
                reason: Some("blocked".into()),
            }],
        };
        let denied = chat_once(&req, Some(&deny_pol), None, "test");
        assert!(denied.is_err());
    }

    #[test]
    fn chat_stream_emits_deltas_and_supports_cancellation() {
        let ndjson = concat!(
            "{\"message\":{\"content\":\"Hel\"},\"done\":false}\n",
            "{\"message\":{\"content\":\"lo\"},\"done\":false}\n",
            "{\"message\":{\"content\":\"\"},\"done\":true,\"prompt_eval_count\":5,\"eval_count\":2}\n"
        )
        .to_string();
        let (url, h) = mock_server("200 OK", "application/x-ndjson", ndjson.clone());
        let req = OllamaChatRequest {
            base_url: url,
            model: "test-model".into(),
            prompt: "say hello".into(),
            num_ctx: None,
            num_predict: None,
            timeout_ms: 2000,
        };
        let cancel = AtomicBool::new(false);
        let mut deltas = Vec::new();
        let res = chat_stream(&req, None, None, "test", &cancel, |d| {
            deltas.push(d.to_string())
        })
        .unwrap();
        h.join().unwrap();
        assert_eq!(deltas, vec!["Hel", "lo"]);
        assert_eq!(res.content, "Hello");
        assert!(res.completed);
        assert!(!res.cancelled);

        let (url2, h2) = mock_server("200 OK", "application/x-ndjson", ndjson);
        let req2 = OllamaChatRequest {
            base_url: url2,
            ..req
        };
        let cancel2 = AtomicBool::new(true);
        let res2 = chat_stream(&req2, None, None, "test", &cancel2, |_| {}).unwrap();
        h2.join().unwrap();
        assert!(res2.cancelled);
        assert!(!res2.completed);
    }
}
