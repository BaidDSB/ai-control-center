//! MODULE: src/runtime/mod.rs
//! OWNS: Runtime telemetry, console streaming, live speed tracking, HTTP client, and PID state exports.
//! DEPENDS_ON: runtime::{console_buf, gpu_types, gpu_win|gpu_linux, http_local, speed, state_file, swap_api}
//! INVARIANTS: Zero `egui` imports; zero periodic TCP polling against `ggml-rpc-server`.
//! TESTS: tests/runtime_telemetry_tests.rs

mod console_buf;
mod gpu_types;
mod http_local;
mod speed;
mod state_file;
mod swap_api;

#[cfg(windows)]
mod gpu_win;
#[cfg(not(windows))]
mod gpu_linux;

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
pub use speed::{SpeedMetrics, SpeedTracker, parse_speed_from_line};
pub use state_file::{
    CompanionProbe, ProcStatus, RPC_PROBE_TIMEOUT_MS, RUNNING_STATE_FILENAME, RunningState,
    TrackedProc, active_llm_process_tree_pids, collect_descendant_pids, poll_tracked_processes,
    wait_for_port_release,
};
pub use swap_api::{
    RunningModelInfo, llama_swap_ui_url, poll_llama_slots_speed, poll_llama_swap_running,
    soft_unload_llama_swap, trigger_peer_upstream_load,
};