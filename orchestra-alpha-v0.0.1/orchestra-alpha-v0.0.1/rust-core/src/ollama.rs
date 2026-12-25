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
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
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

const STREAM_POLL_CHUNK_MS: u64 = 200;
const MAX_HTTP_HEADER_BYTES: usize = 64 * 1024;
const MAX_NDJSON_LINE_BYTES: usize = 4 * 1024 * 1024;

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn connect_loopback_stream(
    base: &str,
    overall_timeout: Duration,
) -> Result<(TcpStream, String, String), String> {
    let parsed = reqwest::Url::parse(base).map_err(|e| format!("invalid Ollama URL: {e}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "missing host in Ollama URL".to_string())?;
    let port = parsed.port_or_known_default().unwrap_or(11434);
    let path_prefix = parsed.path().trim_end_matches('/');
    let req_path = format!("{path_prefix}/api/chat");
    let host_header = if parsed.port().is_some() {
        format!("{host}:{port}")
    } else {
        host.to_string()
    };
    let addrs: Vec<SocketAddr> = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| format!("failed to resolve Ollama loopback address: {e}"))?
        .collect();
    if addrs.is_empty() {
        return Err("Ollama loopback address resolved to zero endpoints".into());
    }
    let connect_timeout = overall_timeout.min(Duration::from_millis(2000));
    let mut last_err = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, connect_timeout) {
            Ok(stream) => return Ok((stream, req_path, host_header)),
            Err(e) => last_err = Some(e),
        }
    }
    Err(format!(
        "Ollama /api/chat stream failed: {}",
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "connection failed".into())
    ))
}

fn write_all_interruptible(
    stream: &mut TcpStream,
    mut data: &[u8],
    cancel: &AtomicBool,
    started: Instant,
    overall_timeout: Duration,
) -> Result<bool, String> {
    while !data.is_empty() {
        if cancel.load(Ordering::SeqCst) {
            return Ok(true);
        }
        if started.elapsed() >= overall_timeout {
            return Err("Ollama /api/chat stream write timed out".into());
        }
        match stream.write(data) {
            Ok(0) => return Err("Ollama /api/chat stream closed during request write".into()),
            Ok(n) => data = &data[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(format!("Ollama /api/chat stream write failed: {e}")),
        }
    }
    let _ = stream.flush();
    Ok(false)
}

struct StreamParser<'a, F> {
    line_buf: Vec<u8>,
    full: String,
    prompt_eval: Option<u64>,
    eval_count: Option<u64>,
    total_dur: Option<u64>,
    done: bool,
    cancelled: bool,
    cancel: &'a AtomicBool,
    on_delta: F,
}

impl<'a, F> StreamParser<'a, F>
where
    F: FnMut(&str),
{
    fn new(cancel: &'a AtomicBool, on_delta: F) -> Self {
        Self {
            line_buf: Vec::new(),
            full: String::new(),
            prompt_eval: None,
            eval_count: None,
            total_dur: None,
            done: false,
            cancelled: false,
            cancel,
            on_delta,
        }
    }

    fn process_line(&mut self) -> Result<(), String> {
        let line = std::str::from_utf8(&self.line_buf)
            .map_err(|e| format!("Ollama stream UTF-8 error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let chunk: Value = serde_json::from_str(trimmed)
            .map_err(|e| format!("invalid Ollama NDJSON chunk: {e}"))?;
        if let Some(delta) = chunk["message"]["content"].as_str() {
            if !delta.is_empty() {
                (self.on_delta)(delta);
                self.full.push_str(delta);
            }
        }
        if self.cancel.load(Ordering::SeqCst) {
            self.cancelled = true;
            return Ok(());
        }
        if chunk["done"].as_bool().unwrap_or(false) {
            self.done = true;
            self.prompt_eval = chunk["prompt_eval_count"].as_u64();
            self.eval_count = chunk["eval_count"].as_u64();
            self.total_dur = chunk["total_duration"].as_u64();
        }
        Ok(())
    }

    fn feed_bytes(&mut self, mut slice: &[u8]) -> Result<(), String> {
        while !slice.is_empty() && !self.done && !self.cancelled {
            if self.cancel.load(Ordering::SeqCst) {
                self.cancelled = true;
                return Ok(());
            }
            if let Some(nl) = slice.iter().position(|&b| b == b'\n') {
                if self.line_buf.len().saturating_add(nl) > MAX_NDJSON_LINE_BYTES {
                    return Err("Ollama NDJSON chunk exceeded 4 MiB line limit".into());
                }
                self.line_buf.extend_from_slice(&slice[..nl]);
                self.process_line()?;
                self.line_buf.clear();
                slice = &slice[nl + 1..];
            } else {
                if self.line_buf.len().saturating_add(slice.len()) > MAX_NDJSON_LINE_BYTES {
                    return Err("Ollama NDJSON chunk exceeded 4 MiB line limit".into());
                }
                self.line_buf.extend_from_slice(slice);
                break;
            }
        }
        Ok(())
    }

    fn finish_trailing(&mut self) -> Result<(), String> {
        if !self.done && !self.cancelled && !self.line_buf.is_empty() {
            if self.cancel.load(Ordering::SeqCst) {
                self.cancelled = true;
                return Ok(());
            }
            self.process_line()?;
            self.line_buf.clear();
        }
        Ok(())
    }
}

enum ChunkState {
    SizeLine,
    Data(usize),
    CrLf,
    Done,
}

fn drain_chunked_buf<F: FnMut(&str)>(
    chunk_buf: &mut Vec<u8>,
    state: &mut ChunkState,
    parser: &mut StreamParser<'_, F>,
) -> Result<(), String> {
    loop {
        if parser.done || parser.cancelled {
            return Ok(());
        }
        match *state {
            ChunkState::SizeLine => {
                let Some(nl) = chunk_buf.iter().position(|&b| b == b'\n') else {
                    break;
                };
                let size_str = std::str::from_utf8(&chunk_buf[..nl])
                    .map_err(|e| format!("invalid HTTP chunk header: {e}"))?;
                let hex_part = size_str
                    .trim_end_matches('\r')
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim();
                let size = usize::from_str_radix(hex_part, 16)
                    .map_err(|e| format!("invalid HTTP chunk size '{hex_part}': {e}"))?;
                chunk_buf.drain(..=nl);
                if size == 0 {
                    *state = ChunkState::Done;
                    break;
                }
                *state = ChunkState::Data(size);
            }
            ChunkState::Data(rem) => {
                if chunk_buf.is_empty() {
                    break;
                }
                let take = rem.min(chunk_buf.len());
                parser.feed_bytes(&chunk_buf[..take])?;
                chunk_buf.drain(..take);
                if take == rem {
                    *state = ChunkState::CrLf;
                } else {
                    *state = ChunkState::Data(rem - take);
                }
            }
            ChunkState::CrLf => {
                if chunk_buf.starts_with(b"\r\n") {
                    chunk_buf.drain(..2);
                    *state = ChunkState::SizeLine;
                } else if chunk_buf.starts_with(b"\n") {
                    chunk_buf.drain(..1);
                    *state = ChunkState::SizeLine;
                } else if chunk_buf.len() >= 2 {
                    return Err("invalid HTTP chunk terminator".into());
                } else {
                    break;
                }
            }
            ChunkState::Done => break,
        }
    }
    Ok(())
}

pub fn chat_stream<F>(
    req: &OllamaChatRequest,
    policy: Option<&Policy>,
    audit_path: Option<&Path>,
    actor: &str,
    cancel: &AtomicBool,
    on_delta: F,
) -> Result<OllamaChatResult, String>
where
    F: FnMut(&str),
{
    let base = validate_loopback_base(&req.base_url)?;
    enforce_shield(&base, policy, audit_path, actor)?;
    let overall_timeout = Duration::from_millis(req.timeout_ms.clamp(250, 120_000));
    let chunk_timeout = overall_timeout.min(Duration::from_millis(STREAM_POLL_CHUNK_MS));
    let started = Instant::now();

    let (mut stream, req_path, host_header) = connect_loopback_stream(&base, overall_timeout)?;
    let _ = stream.set_read_timeout(Some(chunk_timeout));
    let _ = stream.set_write_timeout(Some(overall_timeout.min(Duration::from_millis(2000))));

    let body_bytes = serde_json::to_vec(&build_chat_payload(req, true))
        .map_err(|e| format!("failed to serialize Ollama request: {e}"))?;
    let http_req = format!(
        "POST {req_path} HTTP/1.1\r\nHost: {host_header}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    );
    if write_all_interruptible(
        &mut stream,
        http_req.as_bytes(),
        cancel,
        started,
        overall_timeout,
    )? || write_all_interruptible(&mut stream, &body_bytes, cancel, started, overall_timeout)?
    {
        drop(stream);
        return Ok(OllamaChatResult {
            model: req.model.clone(),
            content: String::new(),
            prompt_eval_count: None,
            eval_count: None,
            total_duration_ns: None,
            elapsed_ms: started.elapsed().as_millis() as u64,
            cancelled: true,
            completed: false,
            verified: false,
        });
    }

    let mut raw_buf: Vec<u8> = Vec::with_capacity(4096);
    let hdr_end = loop {
        if cancel.load(Ordering::SeqCst) {
            drop(stream);
            return Ok(OllamaChatResult {
                model: req.model.clone(),
                content: String::new(),
                prompt_eval_count: None,
                eval_count: None,
                total_duration_ns: None,
                elapsed_ms: started.elapsed().as_millis() as u64,
                cancelled: true,
                completed: false,
                verified: false,
            });
        }
        if let Some(pos) = find_subslice(&raw_buf, b"\r\n\r\n") {
            break pos;
        }
        if started.elapsed() >= overall_timeout {
            return Err("Ollama /api/chat stream timed out waiting for response headers".into());
        }
        if raw_buf.len() >= MAX_HTTP_HEADER_BYTES {
            return Err("Ollama /api/chat stream headers exceeded 64 KiB".into());
        }
        let mut tmp = [0u8; 4096];
        match stream.read(&mut tmp) {
            Ok(0) => return Err("Ollama /api/chat stream closed before response headers".into()),
            Ok(n) => raw_buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(format!("Ollama stream header read error: {e}")),
        }
    };

    let header_text = String::from_utf8_lossy(&raw_buf[..hdr_end]);
    let mut header_lines = header_text.split("\r\n");
    let status_line = header_lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid Ollama HTTP status line: '{status_line}'"))?;
    if !(200..300).contains(&status) {
        return Err(format!("Ollama /api/chat stream returned HTTP {status}"));
    }

    let mut is_chunked = false;
    let mut content_length: Option<usize> = None;
    for line in header_lines {
        if let Some((name, val)) = line.split_once(':') {
            let name_low = name.trim().to_ascii_lowercase();
            if name_low == "transfer-encoding" && val.to_ascii_lowercase().contains("chunked") {
                is_chunked = true;
            } else if name_low == "content-length" {
                content_length = val.trim().parse::<usize>().ok();
            }
        }
    }

    let mut parser = StreamParser::new(cancel, on_delta);
    let initial_body = &raw_buf[hdr_end + 4..];

    if is_chunked {
        let mut chunk_buf = initial_body.to_vec();
        let mut state = ChunkState::SizeLine;
        drain_chunked_buf(&mut chunk_buf, &mut state, &mut parser)?;
        let mut tmp = [0u8; 4096];
        while !matches!(state, ChunkState::Done) && !parser.done && !parser.cancelled {
            if cancel.load(Ordering::SeqCst) {
                parser.cancelled = true;
                break;
            }
            if started.elapsed() >= overall_timeout {
                return Err("Ollama /api/chat stream timed out".into());
            }
            match stream.read(&mut tmp) {
                Ok(0) => {
                    parser.finish_trailing()?;
                    break;
                }
                Ok(n) => {
                    chunk_buf.extend_from_slice(&tmp[..n]);
                    drain_chunked_buf(&mut chunk_buf, &mut state, &mut parser)?;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(format!("Ollama stream read error: {e}")),
            }
        }
        if matches!(state, ChunkState::Done) && !parser.cancelled {
            parser.finish_trailing()?;
        }
    } else {
        let mut bytes_remaining = content_length;
        let init_usable = bytes_remaining
            .map(|r| r.min(initial_body.len()))
            .unwrap_or(initial_body.len());
        if let Some(ref mut rem) = bytes_remaining {
            *rem -= init_usable;
        }
        parser.feed_bytes(&initial_body[..init_usable])?;

        let mut tmp = [0u8; 4096];
        while bytes_remaining != Some(0) && !parser.done && !parser.cancelled {
            if cancel.load(Ordering::SeqCst) {
                parser.cancelled = true;
                break;
            }
            if started.elapsed() >= overall_timeout {
                return Err("Ollama /api/chat stream timed out".into());
            }
            match stream.read(&mut tmp) {
                Ok(0) => {
                    parser.finish_trailing()?;
                    break;
                }
                Ok(n) => {
                    let usable = bytes_remaining.map(|r| r.min(n)).unwrap_or(n);
                    if let Some(ref mut rem) = bytes_remaining {
                        *rem -= usable;
                    }
                    parser.feed_bytes(&tmp[..usable])?;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(format!("Ollama stream read error: {e}")),
            }
        }
        if bytes_remaining == Some(0) && !parser.cancelled {
            parser.finish_trailing()?;
        }
    }

    drop(stream);

    if parser.cancelled {
        parser.prompt_eval = None;
        parser.eval_count = None;
        parser.total_dur = None;
    }

    Ok(OllamaChatResult {
        model: req.model.clone(),
        content: parser.full,
        prompt_eval_count: parser.prompt_eval,
        eval_count: parser.eval_count,
        total_duration_ns: parser.total_dur,
        elapsed_ms: started.elapsed().as_millis() as u64,
        cancelled: parser.cancelled,
        completed: parser.done && !parser.cancelled,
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
        assert_eq!(res2.eval_count, None);
    }

    #[test]
    fn chat_stream_breaks_promptly_on_cancel_when_server_stalls_without_newline() {
        use std::sync::Arc;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop_srv = Arc::new(AtomicBool::new(false));
        let stop_srv_c = Arc::clone(&stop_srv);
        let h = thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let head = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n";
                let first = "{\"message\":{\"content\":\"Hel\"},\"done\":false}\n";
                let stalled_partial = "{\"message\":{\"content\":\"lo";
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(first.as_bytes());
                let _ = s.write_all(stalled_partial.as_bytes());
                let _ = s.flush();
                // Stall mid-line without sending '\n' until client disconnects or test stops.
                let deadline = Instant::now() + Duration::from_secs(10);
                while !stop_srv_c.load(Ordering::SeqCst) && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(20));
                }
            }
        });

        let req = OllamaChatRequest {
            base_url: format!("http://127.0.0.1:{}", addr.port()),
            model: "test-model".into(),
            prompt: "stall test".into(),
            num_ctx: None,
            num_predict: None,
            timeout_ms: 10_000,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_c = Arc::clone(&cancel);
        let saw_first = Arc::new(AtomicBool::new(false));
        let saw_first_c = Arc::clone(&saw_first);
        let canceller = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !saw_first_c.load(Ordering::SeqCst) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
            thread::sleep(Duration::from_millis(50));
            cancel_c.store(true, Ordering::SeqCst);
        });

        let started = Instant::now();
        let res = chat_stream(&req, None, None, "test", &cancel, |d| {
            if d == "Hel" {
                saw_first.store(true, Ordering::SeqCst);
            }
        })
        .unwrap();
        let elapsed = started.elapsed();

        stop_srv.store(true, Ordering::SeqCst);
        canceller.join().unwrap();
        h.join().unwrap();

        assert!(
            elapsed < Duration::from_millis(2000),
            "expected prompt cancellation break, took {elapsed:?}"
        );
        assert!(res.cancelled);
        assert!(!res.completed);
        assert_eq!(res.content, "Hel");
        assert_eq!(res.eval_count, None);
        assert_eq!(res.prompt_eval_count, None);
    }

    #[test]
    fn chat_stream_handles_chunked_encoding_and_preheader_cancel() {
        use std::sync::Arc;
        // 1. Transfer-Encoding: chunked completion with split JSON across chunks.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let h = thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let c1 = b"{\"message\":{\"content\":\"A";
                let c2 = b"B\"},\"done\":false}\n{\"message\":{\"content\":\"\"},\"done\":true,\"prompt_eval_count\":4,\"eval_count\":3}\n";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
                    c1.len(),
                    std::str::from_utf8(c1).unwrap(),
                    c2.len(),
                    std::str::from_utf8(c2).unwrap(),
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
            }
        });
        let req = OllamaChatRequest {
            base_url: format!("http://127.0.0.1:{}", addr.port()),
            model: "test-model".into(),
            prompt: "chunked".into(),
            num_ctx: None,
            num_predict: None,
            timeout_ms: 2000,
        };
        let cancel = AtomicBool::new(false);
        let res = chat_stream(&req, None, None, "test", &cancel, |_| {}).unwrap();
        h.join().unwrap();
        assert!(res.completed);
        assert!(!res.cancelled);
        assert_eq!(res.content, "AB");
        assert_eq!(res.eval_count, Some(3));
        assert_eq!(res.prompt_eval_count, Some(4));

        // 2. Server stalls before sending HTTP headers; cancel still breaks promptly.
        let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr2 = listener2.local_addr().unwrap();
        let stop2 = Arc::new(AtomicBool::new(false));
        let stop2_c = Arc::clone(&stop2);
        let h2 = thread::spawn(move || {
            if let Ok((mut s, _)) = listener2.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let deadline = Instant::now() + Duration::from_secs(10);
                while !stop2_c.load(Ordering::SeqCst) && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(20));
                }
            }
        });
        let req2 = OllamaChatRequest {
            base_url: format!("http://127.0.0.1:{}", addr2.port()),
            timeout_ms: 10_000,
            ..req
        };
        let cancel2 = Arc::new(AtomicBool::new(false));
        let cancel2_c = Arc::clone(&cancel2);
        let canceller2 = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            cancel2_c.store(true, Ordering::SeqCst);
        });
        let started = Instant::now();
        let res2 = chat_stream(&req2, None, None, "test", &cancel2, |_| {}).unwrap();
        let elapsed = started.elapsed();
        stop2.store(true, Ordering::SeqCst);
        canceller2.join().unwrap();
        h2.join().unwrap();
        assert!(elapsed < Duration::from_millis(2000));
        assert!(res2.cancelled);
        assert!(!res2.completed);
        assert_eq!(res2.eval_count, None);
    }
}
