use crate::config::{RpcBackendKind, SecondaryMode};
use std::collections::VecDeque;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_HTTP_REQ_BYTES: usize = 16_384;
const MAX_HTTP_RESP_BYTES: usize = 65_536;
const DEFAULT_RPC_LEASE_SECS: u64 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeStatusPayload {
    pub mode: SecondaryMode,
    pub vram_used_mib: u64,
    pub vram_total_mib: u64,
    pub llm_vram_mib: u64,
    pub shared_used_mib: Option<u64>,
    pub shared_total_mib: Option<u64>,
    pub gpu_name: String,
    pub loaded_model_alias: String,
    pub available_aliases: Vec<String>,
    pub rpc_locked: bool,
    pub peer_port: u16,
    pub rpc_port: u16,
    pub rpc_backend: RpcBackendKind,
    pub available_rpc_backends: Vec<String>,
    pub gen_state: String,
    pub pp_tok_x10: Option<u32>,
    pub tg_tok_x10: Option<u32>,
}

impl Default for NodeStatusPayload {
    fn default() -> Self {
        Self {
            mode: SecondaryMode::Standby,
            vram_used_mib: 0,
            vram_total_mib: 0,
            llm_vram_mib: 0,
            shared_used_mib: None,
            shared_total_mib: None,
            gpu_name: String::new(),
            loaded_model_alias: String::new(),
            available_aliases: Vec::new(),
            rpc_locked: false,
            peer_port: 8080,
            rpc_port: 50052,
            rpc_backend: RpcBackendKind::LlamaCpp,
            available_rpc_backends: Vec::new(),
            gen_state: String::new(),
            pp_tok_x10: None,
            tg_tok_x10: None,
        }
    }
}

impl NodeStatusPayload {
    pub fn peer_speed_snapshot(&self) -> super::speed::LiveSpeedSnapshot {
        super::speed::LiveSpeedSnapshot {
            phase: super::speed::InferencePhase::parse(&self.gen_state),
            pp_tok_s: self.pp_tok_x10.map(|v| v as f32 / 10.0),
            tg_tok_s: self.tg_tok_x10.map(|v| v as f32 / 10.0),
            prompt_tokens: None,
            gen_tokens: None,
            active_model: self.loaded_model_alias.clone(),
            source: "peer",
        }
    }

    pub fn to_json(&self) -> String {
        let opt_u64 = |v: Option<u64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let opt_x10 = |v: Option<u32>| match v {
            Some(n) => format!("{:.1}", n as f32 / 10.0),
            None => "null".to_string(),
        };
        let aliases: Vec<String> = self
            .available_aliases
            .iter()
            .map(|a| format!("\"{}\"", json_escape(a)))
            .collect();
        let backends: Vec<String> = self
            .available_rpc_backends
            .iter()
            .map(|b| format!("\"{}\"", json_escape(b)))
            .collect();
        format!(
            concat!(
                "{{\"mode\":\"{}\",\"vram_used_mib\":{},\"vram_total_mib\":{},\"llm_vram_mib\":{},",
                "\"shared_used_mib\":{},\"shared_total_mib\":{},\"gpu_name\":\"{}\",",
                "\"loaded_model_alias\":\"{}\",\"available_aliases\":[{}],",
                "\"rpc_locked\":{},\"peer_port\":{},\"rpc_port\":{},",
                "\"rpc_backend\":\"{}\",\"available_rpc_backends\":[{}],",
                "\"gen_state\":\"{}\",\"pp_tok_s\":{},\"tg_tok_s\":{}}}"
            ),
            self.mode.as_str(),
            self.vram_used_mib,
            self.vram_total_mib,
            self.llm_vram_mib,
            opt_u64(self.shared_used_mib),
            opt_u64(self.shared_total_mib),
            json_escape(&self.gpu_name),
            json_escape(&self.loaded_model_alias),
            aliases.join(","),
            self.rpc_locked,
            self.peer_port,
            self.rpc_port,
            self.rpc_backend.as_str(),
            backends.join(","),
            json_escape(&self.gen_state),
            opt_x10(self.pp_tok_x10),
            opt_x10(self.tg_tok_x10),
        )
    }

    pub fn from_json(raw: &str) -> Option<Self> {
        let mode_str = extract_json_string(raw, "mode")?;
        let mode = SecondaryMode::parse(&mode_str)?;
        let rpc_backend = extract_json_string(raw, "rpc_backend")
            .and_then(|s| RpcBackendKind::parse(&s))
            .unwrap_or_default();
        Some(Self {
            mode,
            vram_used_mib: extract_json_u64(raw, "vram_used_mib").unwrap_or(0),
            vram_total_mib: extract_json_u64(raw, "vram_total_mib").unwrap_or(0),
            llm_vram_mib: extract_json_u64(raw, "llm_vram_mib").unwrap_or(0),
            shared_used_mib: extract_json_u64(raw, "shared_used_mib"),
            shared_total_mib: extract_json_u64(raw, "shared_total_mib"),
            gpu_name: extract_json_string(raw, "gpu_name").unwrap_or_default(),
            loaded_model_alias: extract_json_string(raw, "loaded_model_alias").unwrap_or_default(),
            available_aliases: extract_json_string_array(raw, "available_aliases"),
            rpc_locked: extract_json_bool(raw, "rpc_locked").unwrap_or(false),
            peer_port: extract_json_u64(raw, "peer_port").unwrap_or(8080) as u16,
            rpc_port: extract_json_u64(raw, "rpc_port").unwrap_or(50052) as u16,
            rpc_backend,
            available_rpc_backends: extract_json_string_array(raw, "available_rpc_backends"),
            gen_state: extract_json_string(raw, "gen_state").unwrap_or_default(),
            pp_tok_x10: extract_json_f32_x10(raw, "pp_tok_s"),
            tg_tok_x10: extract_json_f32_x10(raw, "tg_tok_s"),
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct NodeLockState {
    pub locked: bool,
    pub expires_at: Option<Instant>,
}

impl NodeLockState {
    pub fn is_locked_now(&self, now: Instant) -> bool {
        if !self.locked {
            return false;
        }
        match self.expires_at {
            Some(exp) => now < exp,
            None => true,
        }
    }

    pub fn set_lock(&mut self, locked: bool, lease_secs: u64, now: Instant) {
        if locked {
            let clamped = lease_secs.clamp(3, 60);
            self.locked = true;
            self.expires_at = Some(now + Duration::from_secs(clamped));
        } else {
            self.force_unlock();
        }
    }

    pub fn force_unlock(&mut self) {
        self.locked = false;
        self.expires_at = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeControlAction {
    SetStandby,
    SetPeer { model: Option<String> },
    SetRpc { backend: Option<RpcBackendKind> },
    PeerLoad { model: String },
}

#[derive(Clone, Debug, Default)]
pub struct SecondaryControlState {
    pub status: NodeStatusPayload,
    pub lock: NodeLockState,
    pub auth_token: String,
    pub allowed_primary_ip: String,
    pub pending_actions: VecDeque<NodeControlAction>,
}

pub fn generate_node_auth_token() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();

    let mut h1 = DefaultHasher::new();
    nanos.hash(&mut h1);
    pid.hash(&mut h1);
    seq.hash(&mut h1);
    let a = h1.finish();

    let mut h2 = DefaultHasher::new();
    a.rotate_left(19).hash(&mut h2);
    (nanos ^ 0x9e37_79b9_7f4a_7c15).hash(&mut h2);
    "ai-control-center-v1.4".hash(&mut h2);
    let b = h2.finish();

    format!("{a:016x}{b:016x}")
}

fn normalize_peer_ip(ip: &str) -> &str {
    let trimmed = ip.trim();
    trimmed.strip_prefix("::ffff:").unwrap_or(trimmed)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn handle_control_request(
    peer_ip: &str,
    method: &str,
    path: &str,
    auth_header: Option<&str>,
    body: &str,
    state: &Mutex<SecondaryControlState>,
) -> (u16, &'static str, String) {
    let now = Instant::now();
    let Ok(mut st) = state.lock() else {
        return (500, "Internal Server Error", r#"{"error":"state_lock"}"#.to_string());
    };

    let allow_ip = st.allowed_primary_ip.trim();
    if !allow_ip.is_empty() && !normalize_peer_ip(peer_ip).eq_ignore_ascii_case(normalize_peer_ip(allow_ip)) {
        return (403, "Forbidden", r#"{"error":"ip_not_allowed"}"#.to_string());
    }

    let expected_token = st.auth_token.trim();
    let provided = auth_header
        .and_then(|h| {
            let trimmed = h.trim();
            if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
                Some(trimmed[7..].trim())
            } else {
                None
            }
        })
        .unwrap_or("");
    if expected_token.is_empty() || !constant_time_eq(provided.as_bytes(), expected_token.as_bytes()) {
        return (401, "Unauthorized", r#"{"error":"unauthorized"}"#.to_string());
    }

    let clean_path = path.split('?').next().unwrap_or(path);
    let locked_now = st.lock.is_locked_now(now);
    if !locked_now && st.lock.locked {
        st.lock.force_unlock();
    }

    match (method, clean_path) {
        ("GET", "/status") => {
            let mut payload = st.status.clone();
            payload.rpc_locked = locked_now;
            (200, "OK", payload.to_json())
        }
        ("POST", "/mode/standby") => {
            if locked_now {
                return (423, "Locked", r#"{"error":"rpc_locked"}"#.to_string());
            }
            st.pending_actions.push_back(NodeControlAction::SetStandby);
            (200, "OK", r#"{"ok":true,"mode":"standby"}"#.to_string())
        }
        ("POST", "/mode/peer") => {
            if locked_now {
                return (423, "Locked", r#"{"error":"rpc_locked"}"#.to_string());
            }
            let model = extract_json_string(body, "model").filter(|m| !m.trim().is_empty());
            st.pending_actions.push_back(NodeControlAction::SetPeer { model });
            (200, "OK", r#"{"ok":true,"mode":"peer"}"#.to_string())
        }
        ("POST", "/mode/rpc") => {
            let backend = extract_json_string(body, "backend")
                .and_then(|s| RpcBackendKind::parse(&s));
            if locked_now
                && (st.status.mode != SecondaryMode::Rpc
                    || backend.is_some_and(|b| b != st.status.rpc_backend))
            {
                return (423, "Locked", r#"{"error":"rpc_locked"}"#.to_string());
            }
            st.pending_actions
                .push_back(NodeControlAction::SetRpc { backend });
            let eff = backend.unwrap_or(st.status.rpc_backend).as_str();
            (
                200,
                "OK",
                format!(r#"{{"ok":true,"mode":"rpc","backend":"{eff}"}}"#),
            )
        }
        ("POST", "/peer/load") => {
            if st.status.mode != SecondaryMode::Peer {
                return (409, "Conflict", r#"{"error":"not_in_peer_mode"}"#.to_string());
            }
            let Some(model) = extract_json_string(body, "model").filter(|m| !m.trim().is_empty()) else {
                return (400, "Bad Request", r#"{"error":"missing_model"}"#.to_string());
            };
            st.pending_actions.push_back(NodeControlAction::PeerLoad { model });
            (200, "OK", r#"{"ok":true}"#.to_string())
        }
        ("POST", "/rpc/lock") => {
            let Some(locked) = extract_json_bool(body, "locked") else {
                return (400, "Bad Request", r#"{"error":"missing_locked"}"#.to_string());
            };
            let lease_secs = extract_json_u64(body, "lease_secs").unwrap_or(DEFAULT_RPC_LEASE_SECS);
            st.lock.set_lock(locked, lease_secs, now);
            st.status.rpc_locked = st.lock.is_locked_now(now);
            (
                200,
                "OK",
                format!(r#"{{"ok":true,"rpc_locked":{}}}"#, st.status.rpc_locked),
            )
        }
        _ => (404, "Not Found", r#"{"error":"not_found"}"#.to_string()),
    }
}

pub struct SecondaryControlServer {
    bound_port: u16,
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl SecondaryControlServer {
    pub fn start(
        bind_ip: &str,
        port: u16,
        state: Arc<Mutex<SecondaryControlState>>,
    ) -> Result<Self, String> {
        Self::start_with_wake(bind_ip, port, state, None)
    }

    pub fn start_with_wake(
        bind_ip: &str,
        port: u16,
        state: Arc<Mutex<SecondaryControlState>>,
        on_action: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, String> {
        let host = if bind_ip.trim().is_empty() {
            "0.0.0.0"
        } else {
            bind_ip.trim()
        };
        let addr = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let listener = TcpListener::bind(&addr)
            .map_err(|e| format!("Failed to bind Secondary control server on {addr}: {e}"))?;
        let bound_port = listener
            .local_addr()
            .map(|a| a.port())
            .unwrap_or(port);
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Failed to set non-blocking listener: {e}"))?;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_bg = stop_flag.clone();

        let handle = thread::spawn(move || {
            while !stop_bg.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, peer_addr)) => {
                        let peer_ip = peer_addr.ip().to_string();
                        serve_single_connection(stream, &peer_ip, &state, on_action.as_deref());
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        });

        Ok(Self {
            bound_port,
            stop_flag,
            handle: Some(handle),
        })
    }

    pub fn bound_port(&self) -> u16 {
        self.bound_port
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for SecondaryControlServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn serve_single_connection(
    mut stream: TcpStream,
    peer_ip: &str,
    state: &Mutex<SecondaryControlState>,
    on_action: Option<&(dyn Fn() + Send + Sync)>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(600)));

    let mut buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];
    let mut header_end: Option<usize> = None;
    let mut content_len: usize = 0;

    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(MAX_HTTP_REQ_BYTES.saturating_sub(buf.len()));
                buf.extend_from_slice(&tmp[..take]);
                if header_end.is_none()
                    && let Some(pos) = find_crlf_crlf(&buf)
                {
                    header_end = Some(pos + 4);
                    let hdr_str = String::from_utf8_lossy(&buf[..pos]);
                    content_len = parse_content_length(&hdr_str).min(MAX_HTTP_REQ_BYTES);
                }
                if let Some(h_end) = header_end
                    && buf.len() >= h_end + content_len
                {
                    break;
                }
                if buf.len() >= MAX_HTTP_REQ_BYTES {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let Some(h_end) = header_end else {
        return;
    };
    let head = String::from_utf8_lossy(&buf[..h_end - 4]);
    let body_end = (h_end + content_len).min(buf.len());
    let body = String::from_utf8_lossy(&buf[h_end..body_end]);

    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut auth_header: Option<&str> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("authorization")
        {
            auth_header = Some(v.trim());
        }
    }

    let (code, reason, resp_body) =
        handle_control_request(peer_ip, method, path, auth_header, &body, state);
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
        resp_body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
    if method == "POST"
        && code == 200
        && let Some(wake) = on_action
    {
        wake();
    }
}

pub fn http_node_request(
    host: &str,
    port: u16,
    token: &str,
    method: &str,
    path: &str,
    body_json: Option<&str>,
    timeout_ms: u64,
) -> Result<(u16, String), String> {
    let h = host.trim();
    if h.is_empty() || port == 0 {
        return Err("Secondary host or control port is empty.".to_string());
    }
    let addr_str = if h.contains(':') && !h.starts_with('[') {
        format!("[{h}]:{port}")
    } else {
        format!("{h}:{port}")
    };
    let sock_addr = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("Invalid address {addr_str}: {e}"))?
        .next()
        .ok_or_else(|| format!("Could not resolve {addr_str}"))?;

    let timeout = Duration::from_millis(timeout_ms.max(100));
    let mut stream = TcpStream::connect_timeout(&sock_addr, timeout)
        .map_err(|e| format!("Connection to {addr_str} failed: {e}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let payload = body_json.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr_str}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        token.trim(),
        payload.len()
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Write failed: {e}"))?;
    let _ = stream.flush();

    let mut raw = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(MAX_HTTP_RESP_BYTES.saturating_sub(raw.len()));
                raw.extend_from_slice(&chunk[..take]);
                if raw.len() >= MAX_HTTP_RESP_BYTES {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let text = String::from_utf8_lossy(&raw);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return Err("Malformed HTTP response from Secondary node.".to_string());
    };
    let status_code = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or_else(|| "Missing HTTP status code.".to_string())?;
    Ok((status_code, body.to_string()))
}

pub fn fetch_secondary_status(
    host: &str,
    control_port: u16,
    token: &str,
    timeout_ms: u64,
) -> Result<NodeStatusPayload, String> {
    let (code, body) = http_node_request(host, control_port, token, "GET", "/status", None, timeout_ms)?;
    if code != 200 {
        return Err(format!("HTTP {code}: {}", body.trim()));
    }
    NodeStatusPayload::from_json(&body)
        .ok_or_else(|| format!("Invalid status JSON: {}", body.trim()))
}

pub fn post_secondary_mode(
    host: &str,
    control_port: u16,
    token: &str,
    path: &str,
    body_json: Option<&str>,
    timeout_ms: u64,
) -> Result<(u16, String), String> {
    http_node_request(host, control_port, token, "POST", path, body_json, timeout_ms)
}

pub fn post_secondary_rpc_lock(
    host: &str,
    control_port: u16,
    token: &str,
    locked: bool,
    lease_secs: u64,
    timeout_ms: u64,
) -> Result<bool, String> {
    let body = format!(r#"{{"locked":{locked},"lease_secs":{lease_secs}}}"#);
    let (code, resp) = http_node_request(
        host,
        control_port,
        token,
        "POST",
        "/rpc/lock",
        Some(&body),
        timeout_ms,
    )?;
    if code != 200 {
        return Err(format!("HTTP {code}: {}", resp.trim()));
    }
    Ok(extract_json_bool(&resp, "rpc_locked").unwrap_or(locked))
}

fn find_crlf_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_content_length(headers: &str) -> usize {
    for line in headers.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
            && let Ok(n) = v.trim().parse::<usize>()
        {
            return n;
        }
    }
    0
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r#"\\"#),
            '\n' => out.push_str(r#"\n"#),
            '\r' => out.push_str(r#"\r"#),
            '\t' => out.push_str(r#"\t"#),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn find_json_value_slice<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let mut search = json;
    while let Some(pos) = search.find(&needle) {
        let after_key = &search[pos + needle.len()..];
        let trimmed = after_key.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            return Some(after_colon.trim_start());
        }
        search = after_key;
    }
    None
}

fn parse_quoted_json_string(raw: &str) -> Option<(String, &str)> {
    let mut chars = raw.char_indices();
    let (_, first) = chars.next()?;
    if first != '"' {
        return None;
    }
    let mut out = String::new();
    let mut escaped = false;
    for (idx, ch) in chars {
        if escaped {
            match ch {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some((out, &raw[idx + 1..]));
        } else {
            out.push(ch);
        }
    }
    None
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let val = find_json_value_slice(json, key)?;
    parse_quoted_json_string(val).map(|(s, _)| s)
}

fn extract_json_u64(json: &str, key: &str) -> Option<u64> {
    let val = find_json_value_slice(json, key)?;
    if val.starts_with("null") {
        return None;
    }
    let digits: String = val.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

fn extract_json_f32_x10(json: &str, key: &str) -> Option<u32> {
    let val = find_json_value_slice(json, key)?;
    if val.starts_with("null") {
        return None;
    }
    let num: String = val
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let f = num.parse::<f32>().ok()?;
    if f.is_finite() && f >= 0.0 {
        Some((f * 10.0).round() as u32)
    } else {
        None
    }
}

fn extract_json_bool(json: &str, key: &str) -> Option<bool> {
    let val = find_json_value_slice(json, key)?;
    if val.starts_with("true") {
        Some(true)
    } else if val.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn extract_json_string_array(json: &str, key: &str) -> Vec<String> {
    let Some(val) = find_json_value_slice(json, key) else {
        return Vec::new();
    };
    let Some(mut rest) = val.strip_prefix('[') else {
        return Vec::new();
    };
    let mut items = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() || rest.starts_with(']') {
            break;
        }
        if let Some(after_comma) = rest.strip_prefix(',') {
            rest = after_comma;
            continue;
        }
        if let Some((item, tail)) = parse_quoted_json_string(rest) {
            items.push(item);
            rest = tail;
        } else {
            break;
        }
    }
    items
}
pub fn stop_secondary_worker() {
    super::state::stop_tracked_backend();
    super::state::stop_tracked_rpc_server();
}

pub fn build_rpc_server_args(cfg: &crate::config::StackConfig) -> Vec<String> {
    let bind_ip = cfg.secondary_node.bind_ip.trim();
    let host = if bind_ip.is_empty() { "0.0.0.0" } else { bind_ip };
    let port = if cfg.secondary_node.rpc_port == 0 {
        50052
    } else {
        cfg.secondary_node.rpc_port
    };
    let mut args = vec![
        "-H".to_string(),
        host.to_string(),
        "-p".to_string(),
        port.to_string(),
        "--device".to_string(),
        "CUDA0".to_string(),
    ];
    if cfg.secondary_node.rpc_enable_cache {
        args.push("-c".to_string());
    }
    args
}

pub fn launch_rpc_server(
    cfg: &crate::config::StackConfig,
    backend: RpcBackendKind,
) -> Result<u32, String> {
    use crate::platform::{self, CommandExtPlatform};
    use std::path::Path;
    use std::process::{Command, Stdio};

    let raw_exe = cfg.secondary_node.rpc_exe_for_backend(backend);
    if raw_exe.is_empty() {
        return Err(format!(
            "Secondary {} RPC executable is not configured in Edit Mode -> SETUP -> LAN & Nodes.",
            backend.label()
        ));
    }
    let exe_path = Path::new(raw_exe);
    if !exe_path.is_file() {
        return Err(format!(
            "{} RPC server executable not found: {raw_exe}",
            backend.label()
        ));
    }

    // Enforce mutual exclusion: stop any local backend or prior RPC server first.
    stop_secondary_worker();

    // Optional opt-in Pre-RPC VRAM cleanup for user-approved GPU-holding processes.
    if cfg.secondary_node.pre_rpc_cleanup_enabled {
        for proc_name in &cfg.secondary_node.pre_rpc_close_processes {
            let trimmed = proc_name.trim();
            if !trimmed.is_empty() {
                platform::stop_process_by_name(trimmed);
            }
        }
    }

    let args = build_rpc_server_args(cfg);
    let mut cmd = Command::new(exe_path);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_window();
    if let Some(parent) = exe_path.parent()
        && parent.is_dir()
    {
        cmd.current_dir(parent);
    }
    platform::prepare_managed_command(&mut cmd);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn RPC server ({raw_exe}): {e}"))?;
    let pid = child.id();
    let exe_name = exe_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ggml-rpc-server")
        .to_string();
    let start_id = platform::get_process_start_id(pid);

    super::state::record_tracked(
        super::state::TrackedSlot::RpcServer,
        super::state::TrackedProc {
            pid,
            exe_name,
            start_id,
            label: format!("RPC Worker [{}] (:{}", backend.short_label(), cfg.secondary_node.rpc_port),
            routing_set_id: String::new(),
            routing_mode: "rpc_worker".to_string(),
            profile_id: String::new(),
            rpc_endpoint: String::new(),
        },
    );
    Ok(pid)
}
pub fn post_secondary_peer_load(
    host: &str,
    control_port: u16,
    token: &str,
    model_alias: &str,
    timeout_ms: u64,
) -> Result<(u16, String), String> {
    let body = format!(r#"{{"model":"{}"}}"#, json_escape(model_alias.trim()));
    http_node_request(
        host,
        control_port,
        token,
        "POST",
        "/peer/load",
        Some(&body),
        timeout_ms,
    )
}

pub fn trigger_peer_upstream_load(peer_port: u16, model_alias: &str) -> Result<u16, String> {
    let alias = model_alias.trim();
    if peer_port == 0 || alias.is_empty() {
        return Err("Invalid peer port or empty model alias.".to_string());
    }
    let addr = format!("127.0.0.1:{peer_port}");
    let sock_addr = addr
        .to_socket_addrs()
        .map_err(|e| format!("Resolve {addr}: {e}"))?
        .next()
        .ok_or_else(|| format!("Could not resolve {addr}"))?;
    let timeout = Duration::from_millis(3000);
    let mut stream = TcpStream::connect_timeout(&sock_addr, timeout)
        .map_err(|e| format!("Connect local peer {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = format!(
        "GET /upstream/{alias}/ HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Write upstream load: {e}"))?;
    let _ = stream.flush();

    let mut buf = [0u8; 512];
    let n = stream.read(&mut buf).unwrap_or(0);
    let text = String::from_utf8_lossy(&buf[..n]);
    let code = text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(200);
    Ok(code)
}