//! MODULE: src/runtime/state_file.rs
//! OWNS: `running_state.toml` PID tracking, descendant PID tree walker, and zero-spawn status polling.
//! DEPENDS_ON: platform, serde, toml
//! INVARIANTS: Deletes `running_state.toml` when all slots are idle; verifies PID+start_id before trust.
//! TESTS: tests/runtime_telemetry_tests.rs

use crate::platform::{
    exe_name_matches, is_port_open, snapshot_process_parent_pairs, snapshot_running_process_names,
    verify_process_identity,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

pub const RUNNING_STATE_FILENAME: &str = "running_state.toml";
pub const RPC_PROBE_TIMEOUT_MS: u64 = 400;

/// Metadata for a single tracked child process launched by AI Control Center.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackedProc {
    pub pid: u32,
    pub exe_name: String,
    pub start_id: String,
    pub label: String,
    pub routing_set_id: String,
    pub routing_mode: String,
    pub profile_id: String,
    pub rpc_endpoint: String,
}

/// Persistent sticky-note state enabling clean re-attach across GUI restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunningState {
    pub backend: Option<TrackedProc>,
    pub frontend: Option<TrackedProc>,
    pub mcpo: Option<TrackedProc>,
    pub rpc_server: Option<TrackedProc>,
}

/// Descriptor for polling one Companion Service via TCP port or zero-spawn process name snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanionProbe {
    pub port: u16,
    pub process_name: String,
}

/// Live running booleans returned by `poll_tracked_processes`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcStatus {
    pub backend: bool,
    pub frontend: bool,
    pub mcpo: bool,
    pub rpc_server: bool,
    pub companion_running: Vec<bool>,
}

impl RunningState {
    pub fn is_empty(&self) -> bool {
        self.backend.is_none()
            && self.frontend.is_none()
            && self.mcpo.is_none()
            && self.rpc_server.is_none()
    }

    pub fn load(config_dir: &Path) -> Self {
        let path = config_dir.join(RUNNING_STATE_FILENAME);
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        toml::from_str::<Self>(&raw).unwrap_or_default()
    }

    /// Saves state to `running_state.toml`, or deletes the file when all slots are idle.
    pub fn save(&self, config_dir: &Path) -> Result<(), String> {
        let path = config_dir.join(RUNNING_STATE_FILENAME);
        if self.is_empty() {
            if path.exists() {
                let _ = fs::remove_file(&path);
            }
            return Ok(());
        }
        let _ = fs::create_dir_all(config_dir);
        let text = toml::to_string_pretty(self)
            .map_err(|e| format!("Failed serializing {RUNNING_STATE_FILENAME}: {e}"))?;
        fs::write(&path, text).map_err(|e| format!("Failed writing {}: {e}", path.display()))
    }

    /// Prunes any slot whose PID exited or was recycled by the OS; returns true if any slot changed.
    pub fn prune_dead(&mut self) -> bool {
        let mut changed = false;
        for slot in [
            &mut self.backend,
            &mut self.frontend,
            &mut self.mcpo,
            &mut self.rpc_server,
        ] {
            if let Some(p) = slot.as_ref()
                && !verify_process_identity(p.pid, &p.exe_name, &p.start_id)
            {
                *slot = None;
                changed = true;
            }
        }
        changed
    }
}

/// BFS walk returning `roots` plus all live descendant PIDs from `(pid, parent_pid)` pairs.
pub fn collect_descendant_pids(roots: &[u32], pairs: &[(u32, u32)]) -> HashSet<u32> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    for &r in roots {
        if r != 0 && visited.insert(r) {
            queue.push_back(r);
        }
    }
    while let Some(parent) = queue.pop_front() {
        for &(pid, ppid) in pairs {
            if ppid == parent && pid != 0 && visited.insert(pid) {
                queue.push_back(pid);
            }
        }
    }
    visited
}

/// Collects all live PIDs in the tracked LLM backend (`llama-swap` + child engine) and RPC worker trees.
pub fn active_llm_process_tree_pids(state: &RunningState) -> HashSet<u32> {
    let mut roots = Vec::new();
    if let Some(b) = &state.backend {
        roots.push(b.pid);
    }
    if let Some(r) = &state.rpc_server {
        roots.push(r.pid);
    }
    if roots.is_empty() {
        return HashSet::new();
    }
    let pairs = snapshot_process_parent_pairs();
    collect_descendant_pids(&roots, &pairs)
}

/// Polls tracked process slots and companion service probes with zero child spawns.
pub fn poll_tracked_processes(state: &mut RunningState, probes: &[CompanionProbe]) -> ProcStatus {
    state.prune_dead();

    let needs_proc_snap = probes.iter().any(|p| !p.process_name.trim().is_empty());
    let running_names = if needs_proc_snap {
        snapshot_running_process_names()
    } else {
        HashSet::new()
    };

    let companion_running = probes
        .iter()
        .map(|probe| {
            let port_up = probe.port > 0 && is_port_open("127.0.0.1", probe.port);
            let proc_up = !probe.process_name.trim().is_empty()
                && running_names
                    .iter()
                    .any(|n| exe_name_matches(n, &probe.process_name));
            port_up || proc_up
        })
        .collect();

    ProcStatus {
        backend: state.backend.is_some(),
        frontend: state.frontend.is_some(),
        mcpo: state.mcpo.is_some(),
        rpc_server: state.rpc_server.is_some(),
        companion_running,
    }
}

/// Waits up to `max_ms` for `host:port` to stop accepting connections after stopping a tracked process.
pub fn wait_for_port_release(host: &str, port: u16, max_ms: u64) -> bool {
    if port == 0 {
        return true;
    }
    let deadline = Instant::now() + Duration::from_millis(max_ms);
    while Instant::now() < deadline {
        if !is_port_open(host, port) {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    !is_port_open(host, port)
}