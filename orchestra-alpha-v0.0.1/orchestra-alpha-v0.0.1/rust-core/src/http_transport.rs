//! Bounded loopback HTTP transport & stateful chunked framing (RUN-02).

use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub(crate) const MAX_HTTP_HEADER_BYTES: usize = 64 * 1024;
pub(crate) const MAX_HTTP_BODY_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct CancelableHttpResponse {
    pub(crate) status: u16,
    pub(crate) retry_after: Option<u64>,
    pub(crate) body: Vec<u8>,
}

pub(crate) struct CancelablePostError {
    pub(crate) message: String,
    pub(crate) cancelled: bool,
    pub(crate) client_connection_cancelled: bool,
}

pub(crate) fn parse_loopback_http_url(url: &str) -> Result<(String, String, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "only plain loopback http:// endpoints are supported".to_string())?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err("invalid or missing host in endpoint URL".into());
    }
    if path.contains('?') || path.contains('#') {
        return Err("endpoint URL must not contain query or fragment".into());
    }
    let host_only = if authority.starts_with('[') {
        authority
            .find(']')
            .map(|end| &authority[..=end])
            .unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if !matches!(host_only, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(format!(
            "refusing non-loopback HTTP destination: {host_only}"
        ));
    }
    let connect_addr = if authority.starts_with('[') {
        if authority.contains("]:") {
            authority.to_string()
        } else {
            format!("{authority}:80")
        }
    } else if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    Ok((connect_addr, authority.to_string(), path.to_string()))
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

/// RUN-02: Stateful HTTP chunked-transfer framing validator.
/// Returns `Ok(true)` ONLY when a complete terminal `0\r\n` chunk and trailer
/// terminator (`\r\n`) have been parsed; `Ok(false)` if more bytes are needed;
/// `Err(...)` immediately on malformed chunk size or framing.
pub(crate) fn chunked_body_is_complete(raw: &[u8]) -> Result<bool, String> {
    let mut pos = 0usize;
    let mut total_payload = 0usize;
    loop {
        let Some(rel_crlf) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            return Ok(false);
        };
        let size_line = std::str::from_utf8(&raw[pos..pos + rel_crlf])
            .map_err(|_| "invalid UTF-8 in chunk size line".to_string())?;
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        if size_hex.is_empty() {
            return Err("empty chunk size".into());
        }
        let chunk_len = usize::from_str_radix(size_hex, 16)
            .map_err(|_| format!("invalid hex chunk size: {size_hex}"))?;
        pos += rel_crlf + 2;
        if chunk_len == 0 {
            loop {
                if raw[pos..].starts_with(b"\r\n") {
                    return Ok(true);
                }
                let Some(tr_crlf) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
                    return Ok(false);
                };
                if tr_crlf == 0 {
                    return Ok(true);
                }
                pos += tr_crlf + 2;
            }
        }
        total_payload = total_payload
            .checked_add(chunk_len)
            .ok_or_else(|| "chunked body size overflow".to_string())?;
        if total_payload > MAX_HTTP_BODY_BYTES {
            return Err("chunked body exceeds MAX_HTTP_BODY_BYTES".into());
        }
        let needed = pos
            .checked_add(chunk_len)
            .and_then(|v| v.checked_add(2))
            .ok_or_else(|| "chunked offset overflow".to_string())?;
        if raw.len() < needed {
            return Ok(false);
        }
        if &raw[pos + chunk_len..pos + chunk_len + 2] != b"\r\n" {
            return Err("missing CRLF after chunk payload".into());
        }
        pos = needed;
    }
}

pub(crate) fn decode_chunked_body(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(rel_crlf) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            return Err("incomplete chunked transfer-encoding size line".into());
        };
        if rel_crlf > 64 {
            return Err("chunk size line exceeds maximum safe length".into());
        }
        let size_line = std::str::from_utf8(&raw[pos..pos + rel_crlf])
            .map_err(|_| "invalid UTF-8 in chunk size".to_string())?;
        let hex_part = size_line.split(';').next().unwrap_or("").trim();
        if hex_part.is_empty() || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("invalid chunk size: {hex_part}"));
        }
        let size = usize::from_str_radix(hex_part, 16)
            .map_err(|_| format!("chunk size overflow: {hex_part}"))?;
        if size > MAX_HTTP_BODY_BYTES {
            return Err("chunk size exceeds MAX_HTTP_BODY_BYTES".into());
        }
        pos = pos
            .checked_add(rel_crlf + 2)
            .ok_or_else(|| "chunk offset overflow".to_string())?;
        if size == 0 {
            return Ok(out);
        }
        let next_total = out
            .len()
            .checked_add(size)
            .ok_or_else(|| "chunked body length overflow".to_string())?;
        if next_total > MAX_HTTP_BODY_BYTES {
            return Err("decoded chunked body exceeds MAX_HTTP_BODY_BYTES".into());
        }
        let data_end = pos
            .checked_add(size)
            .ok_or_else(|| "chunk data end overflow".to_string())?;
        let frame_end = data_end
            .checked_add(2)
            .ok_or_else(|| "chunk frame end overflow".to_string())?;
        if frame_end > raw.len() {
            return Err("truncated chunked transfer-encoding body".into());
        }
        if &raw[data_end..frame_end] != b"\r\n" {
            return Err("missing CRLF terminator after chunk payload".into());
        }
        out.extend_from_slice(&raw[pos..data_end]);
        pos = frame_end;
    }
    Err("missing terminal zero chunk".into())
}

pub(crate) fn parse_http_headers(
    hdr_bytes: &[u8],
) -> Result<(u16, Option<usize>, Option<u64>, bool), String> {
    if hdr_bytes.len() > MAX_HTTP_HEADER_BYTES {
        return Err("HTTP response headers exceed MAX_HTTP_HEADER_BYTES".into());
    }
    let hdr_txt = std::str::from_utf8(hdr_bytes)
        .map_err(|_| "HTTP response headers are not valid UTF-8".to_string())?;
    let mut lines = hdr_txt.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let mut sp = status_line.split_whitespace();
    let proto = sp.next().unwrap_or("");
    if proto != "HTTP/1.1" && proto != "HTTP/1.0" {
        return Err(format!("unsupported HTTP protocol version: {proto}"));
    }
    let status = sp
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|&code| (100..=599).contains(&code))
        .ok_or_else(|| format!("malformed HTTP status line: {status_line}"))?;

    let mut content_length: Option<usize> = None;
    let mut retry_after: Option<u64> = None;
    let mut is_chunked = false;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            return Err(format!("malformed HTTP header line: {line}"));
        };
        let kl = k.trim().to_ascii_lowercase();
        let vl = v.trim();
        if kl == "content-length" {
            if !vl.bytes().all(|b| b.is_ascii_digit()) || vl.is_empty() {
                return Err(format!("invalid Content-Length header: {vl}"));
            }
            let cl = vl
                .parse::<usize>()
                .map_err(|_| format!("Content-Length overflow: {vl}"))?;
            if cl > MAX_HTTP_BODY_BYTES {
                return Err("Content-Length exceeds MAX_HTTP_BODY_BYTES".into());
            }
            if let Some(prev) = content_length {
                if prev != cl {
                    return Err("conflicting duplicate Content-Length headers".into());
                }
            }
            content_length = Some(cl);
        } else if kl == "retry-after" {
            retry_after = vl.parse::<u64>().ok();
        } else if kl == "transfer-encoding" && vl.to_ascii_lowercase().contains("chunked") {
            is_chunked = true;
        }
    }
    if is_chunked && content_length.is_some() {
        return Err(
            "rejecting ambiguous response with both Content-Length and chunked Transfer-Encoding"
                .into(),
        );
    }
    Ok((status, content_length, retry_after, is_chunked))
}

pub(crate) fn send_cancelable_post(
    url: &str,
    body: &Value,
    timeout_secs: u64,
    emergency: &AtomicBool,
) -> Result<CancelableHttpResponse, CancelablePostError> {
    use std::io::{ErrorKind, Read, Write};
    use std::net::{Shutdown, TcpStream, ToSocketAddrs};

    let poll_slice = Duration::from_millis(50);
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(1));
    if emergency.load(Ordering::SeqCst) {
        return Err(CancelablePostError {
            message: "emergency cancellation requested before connection".into(),
            cancelled: true,
            client_connection_cancelled: false,
        });
    }
    let (connect_addr, host_header, path) =
        parse_loopback_http_url(url).map_err(|e| CancelablePostError {
            message: e,
            cancelled: false,
            client_connection_cancelled: false,
        })?;
    let mut addrs = connect_addr
        .to_socket_addrs()
        .map_err(|e| CancelablePostError {
            message: format!("failed to resolve loopback address {connect_addr}: {e}"),
            cancelled: false,
            client_connection_cancelled: false,
        })?;
    let sock_addr = addrs.next().ok_or_else(|| CancelablePostError {
        message: format!("no socket address resolved for {connect_addr}"),
        cancelled: false,
        client_connection_cancelled: false,
    })?;
    let connect_timeout = deadline
        .saturating_duration_since(Instant::now())
        .min(Duration::from_secs(2))
        .max(poll_slice);
    let mut stream = TcpStream::connect_timeout(&sock_addr, connect_timeout).map_err(|e| {
        CancelablePostError {
            message: format!("HTTP connect failed: {e}"),
            cancelled: false,
            client_connection_cancelled: false,
        }
    })?;
    let _ = stream.set_read_timeout(Some(poll_slice));
    let _ = stream.set_write_timeout(Some(poll_slice));

    let payload = serde_json::to_vec(body).map_err(|e| CancelablePostError {
        message: format!("failed to serialize request body: {e}"),
        cancelled: false,
        client_connection_cancelled: false,
    })?;
    let mut request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_header}\r\nAuthorization: Bearer local\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    )
    .into_bytes();
    request.extend_from_slice(&payload);

    let mut written = 0usize;
    while written < request.len() {
        if emergency.load(Ordering::SeqCst) {
            let _ = stream.shutdown(Shutdown::Both);
            drop(stream);
            return Err(CancelablePostError {
                message: "client TCP connection closed during request write due to emergency (server-side cancellation unverified)".into(),
                cancelled: true,
                client_connection_cancelled: true,
            });
        }
        if Instant::now() >= deadline {
            let _ = stream.shutdown(Shutdown::Both);
            return Err(CancelablePostError {
                message: "HTTP request write timed out".into(),
                cancelled: false,
                client_connection_cancelled: false,
            });
        }
        match stream.write(&request[written..]) {
            Ok(0) => {
                return Err(CancelablePostError {
                    message: "peer closed connection during request write".into(),
                    cancelled: false,
                    client_connection_cancelled: false,
                });
            }
            Ok(n) => written += n,
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => {
                return Err(CancelablePostError {
                    message: format!("HTTP request write failed: {e}"),
                    cancelled: false,
                    client_connection_cancelled: false,
                });
            }
        }
    }

    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut status: u16 = 0;
    let mut content_length: Option<usize> = None;
    let mut retry_after: Option<u64> = None;
    let mut is_chunked = false;

    loop {
        if emergency.load(Ordering::SeqCst) {
            let _ = stream.shutdown(Shutdown::Both);
            drop(stream);
            return Err(CancelablePostError {
                message: "client TCP connection closed due to emergency condition (server-side cancellation unverified)".into(),
                cancelled: true,
                client_connection_cancelled: true,
            });
        }
        if Instant::now() >= deadline {
            let _ = stream.shutdown(Shutdown::Both);
            return Err(CancelablePostError {
                message: "HTTP response read timed out".into(),
                cancelled: false,
                client_connection_cancelled: false,
            });
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(end) = find_header_end(&buf) {
                        let (st, cl, ra, ch) =
                            parse_http_headers(&buf[..end - 4]).map_err(|e| {
                                CancelablePostError {
                                    message: e,
                                    cancelled: false,
                                    client_connection_cancelled: false,
                                }
                            })?;
                        header_end = Some(end);
                        status = st;
                        content_length = cl;
                        retry_after = ra;
                        is_chunked = ch;
                    } else if buf.len() > MAX_HTTP_HEADER_BYTES {
                        let _ = stream.shutdown(Shutdown::Both);
                        return Err(CancelablePostError {
                            message: "HTTP response headers exceed MAX_HTTP_HEADER_BYTES".into(),
                            cancelled: false,
                            client_connection_cancelled: false,
                        });
                    }
                }
                if let Some(end) = header_end {
                    let body_so_far = buf.len().saturating_sub(end);
                    if body_so_far > MAX_HTTP_BODY_BYTES {
                        let _ = stream.shutdown(Shutdown::Both);
                        return Err(CancelablePostError {
                            message: "HTTP response body exceeds MAX_HTTP_BODY_BYTES".into(),
                            cancelled: false,
                            client_connection_cancelled: false,
                        });
                    }
                    if let Some(cl) = content_length {
                        let expected_total =
                            end.checked_add(cl).ok_or_else(|| CancelablePostError {
                                message: "HTTP Content-Length total size overflow".into(),
                                cancelled: false,
                                client_connection_cancelled: false,
                            })?;
                        if buf.len() >= expected_total {
                            break;
                        }
                    } else if is_chunked {
                        match chunked_body_is_complete(&buf[end..]) {
                            Ok(true) => break,
                            Ok(false) => {}
                            Err(e) => {
                                let _ = stream.shutdown(Shutdown::Both);
                                return Err(CancelablePostError {
                                    message: format!("malformed chunked HTTP response: {e}"),
                                    cancelled: false,
                                    client_connection_cancelled: false,
                                });
                            }
                        }
                    }
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => {
                return Err(CancelablePostError {
                    message: format!("HTTP response read failed: {e}"),
                    cancelled: false,
                    client_connection_cancelled: false,
                });
            }
        }
    }

    let Some(end) = header_end else {
        return Err(CancelablePostError {
            message: "connection closed before HTTP response headers arrived".into(),
            cancelled: false,
            client_connection_cancelled: false,
        });
    };
    let raw_body = if let Some(cl) = content_length {
        let expected_end = end.checked_add(cl).ok_or_else(|| CancelablePostError {
            message: "HTTP Content-Length offset overflow".into(),
            cancelled: false,
            client_connection_cancelled: false,
        })?;
        if buf.len() < expected_end {
            return Err(CancelablePostError {
                message: "truncated HTTP response body".into(),
                cancelled: false,
                client_connection_cancelled: false,
            });
        }
        &buf[end..expected_end]
    } else {
        &buf[end..]
    };
    let body_bytes = if is_chunked {
        decode_chunked_body(raw_body).map_err(|e| CancelablePostError {
            message: e,
            cancelled: false,
            client_connection_cancelled: false,
        })?
    } else {
        raw_body.to_vec()
    };
    Ok(CancelableHttpResponse {
        status,
        retry_after,
        body: body_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run02_chunked_framing_handles_embedded_sentinel_trailers_and_malformed_chunks() {
        let embedded_incomplete = b"a\r\nhello0\r\n\r\n";
        assert_eq!(chunked_body_is_complete(embedded_incomplete), Ok(false));

        let embedded_complete = b"a\r\nhello0\r\n\r\n\r\n0\r\n\r\n";
        assert_eq!(chunked_body_is_complete(embedded_complete), Ok(true));

        let with_trailer_incomplete = b"3\r\nabc\r\n0\r\nX-Checksum: 1234\r\n";
        assert_eq!(chunked_body_is_complete(with_trailer_incomplete), Ok(false));
        let with_trailer_complete = b"3\r\nabc\r\n0\r\nX-Checksum: 1234\r\n\r\n";
        assert_eq!(chunked_body_is_complete(with_trailer_complete), Ok(true));

        assert!(chunked_body_is_complete(b"ZZZZ\r\nabc\r\n").is_err());
    }
}
