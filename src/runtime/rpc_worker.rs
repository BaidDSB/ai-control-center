//! MODULE: src/runtime/rpc_worker.rs
//! OWNS: On-demand RPC reachability probe and Secondary `ggml-rpc-server` / `rpc-server` launcher.
//! DEPENDS_ON: config::{RpcBackendKind, SecondaryNodeConfig}, platform, runtime::state_file
//! INVARIANTS: Never call `probe_rpc_reachable` on a periodic timer; only startup, pre-launch, or user click.
//! TESTS: tests/workers_lan_tests.rs

use super::state_file::{RPC_PROBE_TIMEOUT_MS, RunningState, TrackedProc, wait_for_port_release};
use crate::config::{RpcBackendKind, SecondaryNodeConfig};
use crate::platform::{
    CommandExtPlatform, get_process_start_id, is_port_open_timeout, stop_process_by_name,
    stop_process_tree, verify_process_identity,
};
use std::path::Path;
use std::process::{Command, Stdio};

/// One-shot on-demand TCP probe against `"host:port"` with `RPC_PROBE_TIMEOUT_MS` (400 ms).
pub fn probe_rpc_reachable(endpoint: &str) -> bool {
    let Some((host, port_s)) = endpoint.trim().rsplit_once(':') else {
        return false;
    };
    let Ok(port) = port_s.parse::<u16>() else {
        return false;
    };
    let clean_host = host.trim_matches(|c| c == '[' || c == ']');
    is_port_open_timeout(clean_host, port, RPC_PROBE_TIMEOUT_MS)
}

/// Builds deterministic CLI args for `ggml-rpc-server` / `ik_llama` `rpc-server`.
pub fn build_rpc_server_args(sec: &SecondaryNodeConfig) -> Vec<String> {
    let bind = if sec.bind_ip.trim().is_empty() {
        "0.0.0.0"
    } else {
        sec.bind_ip.trim()
    };
    let mut args = vec![
        "-H".to_string(),
        bind.to_string(),
        "-p".to_string(),
        sec.rpc_port.to_string(),
        "--device".to_string(),
        "CUDA0".to_string(),
    ];
    if sec.rpc_enable_cache {
        args.push("-c".to_string());
    }
    args
}

/// Stops any tracked Secondary backend and RPC worker cleanly and persists `running_state.toml`.
pub fn stop_secondary_worker(config_dir: &Path, state: &mut RunningState) {
    if let Some(b) = state.backend.take()
        && verify_process_identity(b.pid, &b.exe_name, &b.start_id)
    {
        stop_process_tree(b.pid);
    }
    if let Some(r) = state.rpc_server.take()
        && verify_process_identity(r.pid, &r.exe_name, &r.start_id)
    {
        stop_process_tree(r.pid);
    }
    let _ = state.save(config_dir);
}

/// Launches the requested Secondary RPC worker (`llama.cpp` or `ik_llama.cpp`) and records its PID.
pub fn launch_rpc_server(
    config_dir: &Path,
    sec: &SecondaryNodeConfig,
    backend: RpcBackendKind,
    state: &mut RunningState,
) -> Result<TrackedProc, String> {
    let exe_str = sec.rpc_exe_for(backend);
    if exe_str.is_empty() {
        return Err(format!(
            "No {} RPC executable configured in Setup -> LAN & Nodes.",
            backend.label()
        ));
    }
    let exe = Path::new(exe_str);
    if !exe.is_file() {
        return Err(format!("RPC executable not found: {}", exe.display()));
    }

    stop_secondary_worker(config_dir, state);
    let _ = wait_for_port_release("127.0.0.1", sec.rpc_port, 1500);

    if sec.pre_rpc_cleanup_enabled {
        for proc_name in &sec.pre_rpc_close_processes {
            stop_process_by_name(proc_name);
        }
    }

    let work_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let args = build_rpc_server_args(sec);

    let child = Command::new(exe)
        .args(&args)
        .current_dir(work_dir)
        .no_window()
        .prepare_managed()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed starting {}: {e}", exe.display()))?;

    let pid = child.id();
    let exe_name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("rpc-server")
        .to_string();
    let tracked = TrackedProc {
        pid,
        exe_name,
        start_id: get_process_start_id(pid),
        label: format!("RPC ({})", backend.short_label()),
        routing_set_id: String::new(),
        routing_mode: backend.as_str().to_string(),
        profile_id: String::new(),
        rpc_endpoint: format!("{}:{}", sec.bind_ip, sec.rpc_port),
    };
    state.rpc_server = Some(tracked.clone());
    let _ = state.save(config_dir);
    Ok(tracked)
}