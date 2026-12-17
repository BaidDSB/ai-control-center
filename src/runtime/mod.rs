//! MODULE: src/runtime/mod.rs
//! OWNS: Runtime telemetry, console, speed, HTTP, launcher, spawn, prober, and Plus LAN exports.
//! DEPENDS_ON: runtime::{console_buf, gpu_*, http_local, launcher, probe, rpc_worker, spawn, speed, state_file, swap_api, node_*}
//! INVARIANTS: Zero `egui` imports; zero periodic TCP polling against `ggml-rpc-server`.
//! TESTS: tests/runtime_telemetry_tests.rs, tests/workers_lan_tests.rs

mod console_buf;
mod gpu_types;
mod http_local;
mod launcher;
mod probe;
mod rpc_worker;
mod spawn;
mod speed;
mod state_file;
mod swap_api;

#[cfg(windows)]
mod gpu_win;
#[cfg(not(windows))]
mod gpu_linux;

#[cfg(feature = "plus")]
mod node_client;
#[cfg(feature = "plus")]
mod node_server;
#[cfg(feature = "plus")]
mod node_types;

pub use console_buf::{
    ConsoleBuffer, MAX_CONSOLE_LINES, is_critical_error_line, is_rpc_disconnect_line,
    strip_ansi_codes,
};
pub use gpu_types::{
    GpuDeviceInfo, GpuVramInfo, parse_nvidia_smi_apps_csv, parse_nvidia_smi_csv,
    parse_pdh_instance_pid, probe_local_gpu_vram,
};
pub use http_local::{
    HttpResponse, decode_chunked_body, extract_json_bool, extract_json_f64, extract_json_string,
    extract_json_u64, http_local_request,
};
pub use launcher::{
    LaunchOutcome, launch_routing_set, launch_single_profile, sync_live_llama_swap_yaml,
    validate_profile_aux_files,
};
pub use probe::{EngineProbeResult, parse_probed_flags_from_help, probe_engine_binary};
pub use rpc_worker::{
    build_rpc_server_args, launch_rpc_server, probe_rpc_reachable, stop_secondary_worker,
};
pub use spawn::{
    LaunchContext, LineSink, TrackedSlot, launch_frontend, launch_mcpo, start_companion,
    stop_all_tracked, stop_companion, stop_slot,
};
pub use speed::{SpeedMetrics, SpeedTracker, parse_speed_from_line};
pub use state_file::{
    CompanionProbe, ProcStatus, RPC_PROBE_TIMEOUT_MS, RUNNING_STATE_FILENAME, RunningState,
    TrackedProc, active_llm_process_tree_pids, collect_descendant_pids, poll_tracked_processes,
    wait_for_port_release,
};
pub use swap_api::{
    RunningModelInfo, llama_swap_ui_url, poll_llama_slots_speed, poll_llama_swap_running, poll_llama_swap_slots_speed,
    soft_unload_llama_swap, trigger_peer_upstream_load,
};

#[cfg(feature = "plus")]
pub use node_client::{
    fetch_secondary_status, post_secondary_peer, post_secondary_peer_load, post_secondary_rpc,
    post_secondary_rpc_lock, post_secondary_standby, test_dual_port_diag,
};
#[cfg(feature = "plus")]
pub use node_server::{SecondaryControlServer, SecondaryServerConfig};
#[cfg(feature = "plus")]
pub use node_types::{DualPortDiag, NodeControlAction, NodeLockState, NodeStatusPayload};