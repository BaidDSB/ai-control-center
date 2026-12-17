//! MODULE: src/runtime/node_client.rs
//! OWNS: Plus Primary HTTP/JSON client helpers for controlling Secondary and running Dual-Port diagnostics.
//! DEPENDS_ON: config::{RpcBackendKind, SecondaryMode, SecondaryNodeConfig}, platform, runtime::{http_local, node_types}
//! INVARIANTS: Never touches Secondary's `rpc_port` during active RPC runs; dual-port test is user-triggered.
//! TESTS: tests/workers_lan_tests.rs

use super::http_local::http_local_request;
use super::node_types::{DualPortDiag, NodeStatusPayload, json_escape_str};
use super::state_file::RPC_PROBE_TIMEOUT_MS;
use crate::config::{RpcBackendKind, SecondaryMode, SecondaryNodeConfig};
use crate::platform::is_port_open_timeout;

/// Fetches live `NodeStatusPayload` from Secondary's `GET /status` endpoint.
pub fn fetch_secondary_status(sec: &SecondaryNodeConfig) -> Result<NodeStatusPayload, String> {
    let resp = http_local_request(
        "GET",
        &sec.host,
        sec.control_port,
        "/status",
        None,
        Some(&sec.auth_token),
        1200,
    )?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("GET /status failed: HTTP {}", resp.status));
    }
    NodeStatusPayload::from_json(&resp.body)
}

/// Switches Secondary into `Standby` (`0 MB` VRAM).
pub fn post_secondary_standby(sec: &SecondaryNodeConfig) -> Result<(), String> {
    post_ok(sec, "/mode/standby", "{}")
}

/// Switches Secondary into `Peer` mode (optionally preloading `model`).
pub fn post_secondary_peer(sec: &SecondaryNodeConfig, model: Option<&str>) -> Result<(), String> {
    let body = match model.filter(|m| !m.trim().is_empty()) {
        Some(m) => format!("{{\"model\":\"{}\"}}", json_escape_str(m)),
        None => "{}".to_string(),
    };
    post_ok(sec, "/mode/peer", &body)
}

/// Switches Secondary into `RPC` mode for the specified backend (`llama_cpp` or `ik_llama`).
pub fn post_secondary_rpc(
    sec: &SecondaryNodeConfig,
    backend: RpcBackendKind,
) -> Result<(), String> {
    let body = format!("{{\"backend\":\"{}\"}}", backend.as_str());
    post_ok(sec, "/mode/rpc", &body)
}

/// Requests model switch/preload while Secondary is in `Peer` mode.
pub fn post_secondary_peer_load(sec: &SecondaryNodeConfig, model: &str) -> Result<(), String> {
    let body = format!("{{\"model\":\"{}\"}}", json_escape_str(model));
    post_ok(sec, "/peer/load", &body)
}

/// Acquires, refreshes, or releases the Secondary RPC active-session lease.
pub fn post_secondary_rpc_lock(
    sec: &SecondaryNodeConfig,
    locked: bool,
    lease_secs: u64,
) -> Result<(), String> {
    let body = format!("{{\"locked\":{locked},\"lease_secs\":{lease_secs}}}");
    post_ok(sec, "/rpc/lock", &body)
}

/// Tests both Control (`11450`) and RPC (`50052`) ports in one click, diagnosing firewall vs. standby.
pub fn test_dual_port_diag(sec: &SecondaryNodeConfig) -> DualPortDiag {
    let rpc_open = is_port_open_timeout(&sec.host, sec.rpc_port, RPC_PROBE_TIMEOUT_MS);
    match fetch_secondary_status(sec) {
        Ok(st) => {
            let summary = match (st.mode, rpc_open) {
                (SecondaryMode::Rpc, true) => format!(
                    "Control OK (RPC: {}) + RPC port {} Open",
                    st.rpc_backend.short_label(),
                    sec.rpc_port
                ),
                (SecondaryMode::Rpc, false) => format!(
                    "Control OK (RPC mode), but port {} is blocked/closed (check firewall)",
                    sec.rpc_port
                ),
                (mode, _) => format!("Control OK ({}) | RPC port Standby", mode.label()),
            };
            DualPortDiag {
                control_ok: true,
                rpc_port_open: rpc_open,
                summary,
            }
        }
        Err(err) => DualPortDiag {
            control_ok: false,
            rpc_port_open: rpc_open,
            summary: format!("Control unreachable ({err}) | RPC open: {rpc_open}"),
        },
    }
}

fn post_ok(sec: &SecondaryNodeConfig, path: &str, body: &str) -> Result<(), String> {
    let resp = http_local_request(
        "POST",
        &sec.host,
        sec.control_port,
        path,
        Some(body),
        Some(&sec.auth_token),
        2000,
    )?;
    if (200..300).contains(&resp.status) {
        Ok(())
    } else if resp.status == 423 {
        Err("Secondary is RPC Locked (active generation in progress).".to_string())
    } else {
        Err(format!("POST {path} returned HTTP {}", resp.status))
    }
}