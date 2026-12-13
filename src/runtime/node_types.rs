//! MODULE: src/runtime/node_types.rs
//! OWNS: Plus Primary <-> Secondary JSON status payload, control actions, RPC lease lock, and dual-port diag.
//! DEPENDS_ON: config::{RpcBackendKind, SecondaryMode}, runtime::http_local
//! INVARIANTS: Missing v1.9 fields (`llm_vram_mib`, `pp_tps`, `tg_tps`) default cleanly on legacy JSON.
//! TESTS: tests/workers_lan_tests.rs

use super::http_local::{
    extract_json_bool, extract_json_f64, extract_json_string, extract_json_u64,
};
use crate::config::{RpcBackendKind, SecondaryMode};
use std::time::{Duration, Instant};

/// Live telemetry & mode snapshot published by Secondary over `GET /status`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeStatusPayload {
    pub mode: SecondaryMode,
    pub vram_used_mib: u64,
    pub vram_total_mib: u64,
    pub llm_vram_mib: u64,
    pub shared_used_mib: u64,
    pub shared_total_mib: u64,
    pub gpu_name: String,
    pub loaded_model_alias: String,
    pub available_aliases: Vec<String>,
    pub rpc_locked: bool,
    pub peer_port: u16,
    pub rpc_port: u16,
    pub rpc_backend: RpcBackendKind,
    pub available_rpc_backends: Vec<RpcBackendKind>,
    pub pp_tps: Option<f64>,
    pub tg_tps: Option<f64>,
}

/// Control commands queued by `SecondaryControlServer` for execution by the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeControlAction {
    SetStandby,
    SetPeer { model: Option<String> },
    SetRpc { backend: Option<RpcBackendKind> },
    PeerLoad { model: String },
}

/// Result of testing both Control (`11450`) and RPC (`50052`) ports on Secondary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualPortDiag {
    pub control_ok: bool,
    pub rpc_port_open: bool,
    pub summary: String,
}

/// Auto-expiring RPC lease preventing accidental Secondary teardown mid-generation.
#[derive(Debug, Clone, Default)]
pub struct NodeLockState {
    pub locked_until: Option<Instant>,
}

impl NodeLockState {
    pub fn set_lock(&mut self, locked: bool, lease_secs: u64) {
        if locked {
            let clamped = lease_secs.clamp(3, 60);
            self.locked_until = Some(Instant::now() + Duration::from_secs(clamped));
        } else {
            self.locked_until = None;
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked_until.is_some_and(|t| Instant::now() < t)
    }

    pub fn force_unlock(&mut self) {
        self.locked_until = None;
    }
}

pub fn json_escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

impl NodeStatusPayload {
    /// Serializes this payload as compact JSON without pulling in `serde_json`.
    pub fn to_json(&self) -> String {
        let aliases: Vec<String> = self
            .available_aliases
            .iter()
            .map(|a| format!("\"{}\"", json_escape_str(a)))
            .collect();
        let backends: Vec<String> = self
            .available_rpc_backends
            .iter()
            .map(|b| format!("\"{}\"", b.as_str()))
            .collect();
        let pp_s = self
            .pp_tps
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "null".to_string());
        let tg_s = self
            .tg_tps
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "null".to_string());

        format!(
            "{{\"mode\":\"{}\",\"vram_used_mib\":{},\"vram_total_mib\":{},\"llm_vram_mib\":{},\"shared_used_mib\":{},\"shared_total_mib\":{},\"gpu_name\":\"{}\",\"loaded_model_alias\":\"{}\",\"available_aliases\":[{}],\"rpc_locked\":{},\"peer_port\":{},\"rpc_port\":{},\"rpc_backend\":\"{}\",\"available_rpc_backends\":[{}],\"pp_tps\":{pp_s},\"tg_tps\":{tg_s}}}",
            self.mode.as_str(),
            self.vram_used_mib,
            self.vram_total_mib,
            self.llm_vram_mib,
            self.shared_used_mib,
            self.shared_total_mib,
            json_escape_str(&self.gpu_name),
            json_escape_str(&self.loaded_model_alias),
            aliases.join(","),
            self.rpc_locked,
            self.peer_port,
            self.rpc_port,
            self.rpc_backend.as_str(),
            backends.join(","),
        )
    }

    /// Parses a `/status` JSON payload (missing v1.9 fields default cleanly).
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let mode_s = extract_json_string(raw, "mode")
            .ok_or_else(|| "Missing 'mode' in /status JSON".to_string())?;
        let mode = SecondaryMode::parse(&mode_s).unwrap_or(SecondaryMode::Standby);
        let rpc_backend = extract_json_string(raw, "rpc_backend")
            .and_then(|s| RpcBackendKind::parse(&s))
            .unwrap_or(RpcBackendKind::LlamaCpp);

        let available_aliases = extract_json_string_array(raw, "available_aliases");
        let available_rpc_backends = extract_json_string_array(raw, "available_rpc_backends")
            .into_iter()
            .filter_map(|s| RpcBackendKind::parse(&s))
            .collect();

        Ok(Self {
            mode,
            vram_used_mib: extract_json_u64(raw, "vram_used_mib").unwrap_or(0),
            vram_total_mib: extract_json_u64(raw, "vram_total_mib").unwrap_or(0),
            llm_vram_mib: extract_json_u64(raw, "llm_vram_mib").unwrap_or(0),
            shared_used_mib: extract_json_u64(raw, "shared_used_mib").unwrap_or(0),
            shared_total_mib: extract_json_u64(raw, "shared_total_mib").unwrap_or(0),
            gpu_name: extract_json_string(raw, "gpu_name").unwrap_or_default(),
            loaded_model_alias: extract_json_string(raw, "loaded_model_alias").unwrap_or_default(),
            available_aliases,
            rpc_locked: extract_json_bool(raw, "rpc_locked").unwrap_or(false),
            peer_port: extract_json_u64(raw, "peer_port").unwrap_or(8080) as u16,
            rpc_port: extract_json_u64(raw, "rpc_port").unwrap_or(50052) as u16,
            rpc_backend,
            available_rpc_backends,
            pp_tps: extract_json_f64(raw, "pp_tps"),
            tg_tps: extract_json_f64(raw, "tg_tps"),
        })
    }
}

fn extract_json_string_array(src: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\"");
    let Some(pos) = src.find(&needle) else {
        return Vec::new();
    };
    let rest = &src[pos + needle.len()..];
    let Some(open) = rest.find('[') else {
        return Vec::new();
    };
    let Some(close) = rest[open + 1..].find(']') else {
        return Vec::new();
    };
    let inner = &rest[open + 1..open + 1 + close];
    let mut out = Vec::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            let mut item = String::new();
            while let Some(c) = chars.next() {
                if c == '"' {
                    break;
                }
                if c == '\\'
                    && let Some(esc) = chars.next()
                {
                    item.push(esc);
                } else {
                    item.push(c);
                }
            }
            if !item.is_empty() {
                out.push(item);
            }
        }
    }
    out
}