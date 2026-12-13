//! MODULE: src/runtime/http_local.rs
//! OWNS: Zero-dependency HTTP/1.1 local client over `TcpStream`, chunked decoding, and tiny JSON readers.
//! DEPENDS_ON: platform::normalize_probe_host, std::net
//! INVARIANTS: Response capped at 256 KiB; timeouts enforced on connect, read, and write.
//! TESTS: tests/runtime_telemetry_tests.rs

use crate::platform::normalize_probe_host;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 262_144;

/// Parsed HTTP/1.1 response from a local or LAN endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Executes a blocking HTTP/1.1 request with `Connection: close` and strict byte/time caps.
pub fn http_local_request(
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    body: Option<&str>,
    bearer_token: Option<&str>,
    timeout_ms: u64,
) -> Result<HttpResponse, String> {
    if port == 0 {
        return Err("Port is 0".to_string());
    }
    let norm = normalize_probe_host(host);
    let addr: SocketAddr = (norm.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| format!("Resolve {norm}:{port} failed: {e}"))?
        .next()
        .ok_or_else(|| format!("No socket address for {norm}:{port}"))?;

    let timeout = Duration::from_millis(timeout_ms.max(50));
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| format!("Connect {norm}:{port} failed: {e}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let payload = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {norm}:{port}\r\nConnection: close\r\n"
    );
    if let Some(tok) = bearer_token
        && !tok.trim().is_empty()
    {
        req.push_str(&format!("Authorization: Bearer {}\r\n", tok.trim()));
    }
    if body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    req.push_str("\r\n");
    req.push_str(payload);

    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Write failed: {e}"))?;

    let mut raw = Vec::new();
    let mut limited = stream.take(MAX_RESPONSE_BYTES as u64);
    limited
        .read_to_end(&mut raw)
        .map_err(|e| format!("Read failed: {e}"))?;

    let text = String::from_utf8_lossy(&raw);
    let Some((head, body_part)) = text.split_once("\r\n\r\n") else {
        return Err("Malformed HTTP response".to_string());
    };
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    let is_chunked = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let decoded = if is_chunked {
        decode_chunked_body(body_part)
    } else {
        body_part.to_string()
    };

    Ok(HttpResponse {
        status,
        body: decoded,
    })
}

/// Decodes an HTTP/1.1 `Transfer-Encoding: chunked` body.
pub fn decode_chunked_body(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some((len_line, after_len)) = rest.split_once("\r\n") {
        let hex = len_line.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(hex, 16) else {
            break;
        };
        if len == 0 || after_len.len() < len {
            break;
        }
        out.push_str(&after_len[..len]);
        rest = after_len[len..].strip_prefix("\r\n").unwrap_or(&after_len[len..]);
    }
    out
}

/// Extracts a string value for `"key": "value"` from a flat JSON snippet.
pub fn extract_json_string(src: &str, key: &str) -> Option<String> {
    let rest = find_json_value_start(src, key)?;
    let inner = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => {
                if let Some(esc) = chars.next() {
                    match esc {
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        other => out.push(other),
                    }
                }
            }
            c => out.push(c),
        }
    }
    None
}

/// Extracts a numeric `f64` value for `"key": 123.45` from a JSON snippet.
pub fn extract_json_f64(src: &str, key: &str) -> Option<f64> {
    let rest = find_json_value_start(src, key)?;
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Extracts an unsigned integer value for `"key": 123` from a JSON snippet.
pub fn extract_json_u64(src: &str, key: &str) -> Option<u64> {
    let rest = find_json_value_start(src, key)?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u64>().ok()
}

/// Extracts a boolean value for `"key": true|false` from a JSON snippet.
pub fn extract_json_bool(src: &str, key: &str) -> Option<bool> {
    let rest = find_json_value_start(src, key)?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn find_json_value_start<'a>(src: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let mut offset = 0;
    while let Some(pos) = src[offset..].find(&needle) {
        let after_key = &src[offset + pos + needle.len()..];
        let trimmed = after_key.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            return Some(after_colon.trim_start());
        }
        offset += pos + needle.len();
    }
    None
}