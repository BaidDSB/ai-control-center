//! MODULE: src/runtime/node_server.rs
//! OWNS: Plus Secondary Bearer-authenticated HTTP/JSON control server with 423 lock and instant wake.
//! DEPENDS_ON: config::{RpcBackendKind, SecondaryMode}, runtime::{http_local, node_types}
//! INVARIANTS: Constant-time Bearer auth; rejects Standby/Peer with 423 while RPC lease is active.
//! TESTS: tests/workers_lan_tests.rs

use super::http_local::{extract_json_bool, extract_json_string, extract_json_u64};
use super::node_types::{NodeControlAction, NodeLockState, NodeStatusPayload};
use crate::config::{RpcBackendKind, SecondaryMode};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const MAX_REQ_BYTES: usize = 16_384;

/// Configuration passed when starting `SecondaryControlServer`.
#[derive(Clone)]
pub struct SecondaryServerConfig {
    pub bind_ip: String,
    pub control_port: u16,
    pub auth_token: String,
    pub allowed_primary_ip: String,
    pub wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// Passive HTTP listener running on a Secondary node (`Plus`).
pub struct SecondaryControlServer {
    pub local_port: u16,
    status: Arc<Mutex<NodeStatusPayload>>,
    lock: Arc<Mutex<NodeLockState>>,
    actions: Arc<Mutex<VecDeque<NodeControlAction>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl SecondaryControlServer {
    pub fn start(cfg: SecondaryServerConfig) -> Result<Self, String> {
        let bind = if cfg.bind_ip.trim().is_empty() {
            "0.0.0.0"
        } else {
            cfg.bind_ip.trim()
        };
        let listener = TcpListener::bind((bind, cfg.control_port))
            .map_err(|e| format!("Failed binding {bind}:{}: {e}", cfg.control_port))?;
        let local_port = listener
            .local_addr()
            .map(|a| a.port())
            .unwrap_or(cfg.control_port);
        let _ = listener.set_nonblocking(true);

        let status = Arc::new(Mutex::new(NodeStatusPayload::default()));
        let lock = Arc::new(Mutex::new(NodeLockState::default()));
        let actions = Arc::new(Mutex::new(VecDeque::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let st_c = status.clone();
        let lk_c = lock.clone();
        let ac_c = actions.clone();
        let stop_c = stop.clone();

        let handle = thread::spawn(move || {
            while !stop_c.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        handle_client(stream, peer.ip(), &cfg, &st_c, &lk_c, &ac_c);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(100)),
                }
            }
        });

        Ok(Self {
            local_port,
            status,
            lock,
            actions,
            stop,
            handle: Some(handle),
        })
    }

    pub fn update_status(&self, mut next: NodeStatusPayload) {
        next.rpc_locked = self.is_rpc_locked();
        if let Ok(mut g) = self.status.lock() {
            *g = next;
        }
    }

    pub fn is_rpc_locked(&self) -> bool {
        self.lock.lock().map(|g| g.is_locked()).unwrap_or(false)
    }

    pub fn force_unlock(&self) {
        if let Ok(mut g) = self.lock.lock() {
            g.force_unlock();
        }
    }

    pub fn drain_actions(&self) -> Vec<NodeControlAction> {
        self.actions
            .lock()
            .map(|mut g| g.drain(..).collect())
            .unwrap_or_default()
    }
}

impl Drop for SecondaryControlServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn handle_client(
    mut stream: TcpStream,
    peer_ip: IpAddr,
    cfg: &SecondaryServerConfig,
    status: &Arc<Mutex<NodeStatusPayload>>,
    lock: &Arc<Mutex<NodeLockState>>,
    actions: &Arc<Mutex<VecDeque<NodeControlAction>>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));

    if !ip_allowed(peer_ip, &cfg.allowed_primary_ip) {
        write_json_resp(&mut stream, 403, "Forbidden", r#"{"error":"ip not allowed"}"#);
        return;
    }

    let mut buf = vec![0u8; MAX_REQ_BYTES];
    let n = stream.read(&mut buf).unwrap_or(0);
    if n == 0 {
        return;
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let (head, body) = req.split_once("\r\n\r\n").unwrap_or((&req, ""));

    if !auth_ok(head, &cfg.auth_token) {
        write_json_resp(&mut stream, 401, "Unauthorized", r#"{"error":"unauthorized"}"#);
        return;
    }

    let first_line = head.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("").split('?').next().unwrap_or("");

    match (method, path) {
        ("GET", "/status") => {
            let locked = lock.lock().map(|g| g.is_locked()).unwrap_or(false);
            let mut snap = status.lock().map(|g| g.clone()).unwrap_or_default();
            snap.rpc_locked = locked;
            write_json_resp(&mut stream, 200, "OK", &snap.to_json());
        }
        ("POST", "/mode/standby") => {
            if lock.lock().map(|g| g.is_locked()).unwrap_or(false) {
                write_json_resp(&mut stream, 423, "Locked", r#"{"error":"rpc locked"}"#);
                return;
            }
            push_action(actions, &cfg.wake_cb, NodeControlAction::SetStandby);
            write_json_resp(&mut stream, 200, "OK", r#"{"ok":true}"#);
        }
        ("POST", "/mode/peer") => {
            if lock.lock().map(|g| g.is_locked()).unwrap_or(false) {
                write_json_resp(&mut stream, 423, "Locked", r#"{"error":"rpc locked"}"#);
                return;
            }
            let model = extract_json_string(body, "model").filter(|s| !s.trim().is_empty());
            push_action(actions, &cfg.wake_cb, NodeControlAction::SetPeer { model });
            write_json_resp(&mut stream, 200, "OK", r#"{"ok":true}"#);
        }
        ("POST", "/mode/rpc") => {
            let backend = extract_json_string(body, "backend")
                .and_then(|s| RpcBackendKind::parse(&s));
            push_action(actions, &cfg.wake_cb, NodeControlAction::SetRpc { backend });
            write_json_resp(&mut stream, 200, "OK", r#"{"ok":true}"#);
        }
        ("POST", "/peer/load") => {
            let is_peer = status
                .lock()
                .map(|g| g.mode == SecondaryMode::Peer)
                .unwrap_or(false);
            if !is_peer {
                write_json_resp(&mut stream, 409, "Conflict", r#"{"error":"not in peer mode"}"#);
                return;
            }
            let Some(model) = extract_json_string(body, "model").filter(|s| !s.trim().is_empty()) else {
                write_json_resp(&mut stream, 400, "Bad Request", r#"{"error":"missing model"}"#);
                return;
            };
            push_action(actions, &cfg.wake_cb, NodeControlAction::PeerLoad { model });
            write_json_resp(&mut stream, 200, "OK", r#"{"ok":true}"#);
        }
        ("POST", "/rpc/lock") => {
            let locked = extract_json_bool(body, "locked").unwrap_or(false);
            let lease_secs = extract_json_u64(body, "lease_secs").unwrap_or(10);
            if let Ok(mut g) = lock.lock() {
                g.set_lock(locked, lease_secs);
            }
            if let Some(cb) = &cfg.wake_cb {
                cb();
            }
            write_json_resp(&mut stream, 200, "OK", r#"{"ok":true}"#);
        }
        _ => write_json_resp(&mut stream, 404, "Not Found", r#"{"error":"not found"}"#),
    }
}

fn push_action(
    actions: &Arc<Mutex<VecDeque<NodeControlAction>>>,
    wake_cb: &Option<Arc<dyn Fn() + Send + Sync>>,
    act: NodeControlAction,
) {
    if let Ok(mut g) = actions.lock() {
        g.push_back(act);
    }
    if let Some(cb) = wake_cb {
        cb();
    }
}

fn ip_allowed(peer: IpAddr, allowed: &str) -> bool {
    let want = allowed.trim();
    if want.is_empty() {
        return true;
    }
    let peer_str = peer.to_string();
    let norm = peer_str.strip_prefix("::ffff:").unwrap_or(&peer_str);
    norm == want
}

fn auth_ok(head: &str, expected: &str) -> bool {
    let exp = expected.trim();
    if exp.is_empty() {
        return true;
    }
    let Some(token) = head.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        if k.trim().eq_ignore_ascii_case("authorization") {
            v.trim().strip_prefix("Bearer ").map(str::trim)
        } else {
            None
        }
    }) else {
        return false;
    };
    constant_time_eq(token.as_bytes(), exp.as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn write_json_resp(stream: &mut TcpStream, code: u16, reason: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
}