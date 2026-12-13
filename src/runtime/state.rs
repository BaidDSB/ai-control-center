use crate::config::StackConfig;
use crate::platform;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const RUNNING_STATE_FILE: &str = "running_state.toml";

#[derive(Clone, Copy, Default)]
pub struct ProcStatus {
    pub llama: bool,
    pub owu: bool,
    pub mcpo: bool,
    pub rpc_server: bool,
    pub companion_running: [bool; 8],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackedProc {
    pub pid: u32,
    pub exe_name: String,
    #[serde(default)]
    pub start_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub routing_set_id: String,
    #[serde(default)]
    pub routing_mode: String,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub rpc_endpoint: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunningState {
    #[serde(default)]
    pub backend: Option<TrackedProc>,
    #[serde(default)]
    pub frontend: Option<TrackedProc>,
    #[serde(default)]
    pub mcpo: Option<TrackedProc>,
    #[serde(default)]
    pub rpc_server: Option<TrackedProc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackedSlot {
    Backend,
    Frontend,
    Mcpo,
    RpcServer,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TrackedMeta {
    pub(crate) label: String,
    pub(crate) routing_set_id: String,
    pub(crate) routing_mode: String,
    pub(crate) profile_id: String,
    pub(crate) rpc_endpoint: String,
}

impl RunningState {
    pub fn parse_toml(raw: &str) -> Self {
        toml::from_str(raw).unwrap_or_default()
    }

    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    fn state_path() -> String {
        StackConfig::resolve_config_relative(RUNNING_STATE_FILE)
    }

    fn load_from_disk() -> Self {
        let path = Self::state_path();
        fs::read_to_string(path)
            .map(|raw| Self::parse_toml(&raw))
            .unwrap_or_default()
    }

    fn save_to_disk(&self) {
        let path = Self::state_path();
        if self.backend.is_none()
            && self.frontend.is_none()
            && self.mcpo.is_none()
            && self.rpc_server.is_none()
        {
            let _ = fs::remove_file(path);
            return;
        }
        if let Ok(text) = self.to_toml() {
            let _ = fs::write(path, text);
        }
    }

    fn slot_mut(&mut self, slot: TrackedSlot) -> &mut Option<TrackedProc> {
        match slot {
            TrackedSlot::Backend => &mut self.backend,
            TrackedSlot::Frontend => &mut self.frontend,
            TrackedSlot::Mcpo => &mut self.mcpo,
            TrackedSlot::RpcServer => &mut self.rpc_server,
        }
    }
}

static RUNNING_STATE: OnceLock<Mutex<RunningState>> = OnceLock::new();

fn state_lock() -> &'static Mutex<RunningState> {
    RUNNING_STATE.get_or_init(|| Mutex::new(RunningState::load_from_disk()))
}

pub fn init_running_state() -> RunningState {
    let mut loaded = RunningState::load_from_disk();
    let mut changed = false;

    for slot in [
        &mut loaded.backend,
        &mut loaded.frontend,
        &mut loaded.mcpo,
        &mut loaded.rpc_server,
    ] {
        if let Some(tp) = slot.as_ref()
            && !platform::verify_process_identity(tp.pid, &tp.exe_name, &tp.start_id) {
                *slot = None;
                changed = true;
            }
    }

    if changed {
        loaded.save_to_disk();
    }
    if let Ok(mut guard) = state_lock().lock() {
        *guard = loaded.clone();
    }
    loaded
}

pub fn active_backend_info() -> Option<TrackedProc> {
    state_lock().lock().ok().and_then(|g| g.backend.clone())
}

pub fn collect_descendant_pids(
    root_pids: &[u32],
    pid_parent_pairs: &[(u32, u32)],
) -> std::collections::HashSet<u32> {
    let mut children: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for &(pid, ppid) in pid_parent_pairs {
        if pid > 0 && ppid > 0 && pid != ppid {
            children.entry(ppid).or_default().push(pid);
        }
    }
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    for &r in root_pids {
        if r > 0 && visited.insert(r) {
            queue.push_back(r);
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(kids) = children.get(&cur) {
            for &kid in kids {
                if visited.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }
    visited
}

#[cfg(windows)]
fn snapshot_process_parent_pairs() -> Vec<(u32, u32)> {
    use std::ffi::c_void;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE: *mut c_void = (-1isize) as *mut c_void;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    let mut pairs = Vec::new();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == INVALID_HANDLE {
        return pairs;
    }
    let mut entry = ProcessEntry32W {
        dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0u16; 260],
    };
    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            pairs.push((entry.th32_process_id, entry.th32_parent_process_id));
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        CloseHandle(snap);
    }
    pairs
}

#[cfg(target_os = "linux")]
fn snapshot_process_parent_pairs() -> Vec<(u32, u32)> {
    let mut pairs = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return pairs;
    };
    for ent in entries.flatten() {
        let fname = ent.file_name();
        let Some(s) = fname.to_str() else { continue };
        let Ok(pid) = s.parse::<u32>() else { continue };
        if let Ok(stat) = std::fs::read_to_string(ent.path().join("stat"))
            && let Some(rparen) = stat.rfind(')')
            && let Some(after) = stat.get(rparen + 2..)
            && let Some(ppid_str) = after.split_whitespace().nth(1)
            && let Ok(ppid) = ppid_str.parse::<u32>()
        {
            pairs.push((pid, ppid));
        }
    }
    pairs
}

#[cfg(not(any(windows, target_os = "linux")))]
fn snapshot_process_parent_pairs() -> Vec<(u32, u32)> {
    Vec::new()
}

/// Returns all live PIDs belonging to tracked LLM engines (backend + child engines + RPC worker).
pub fn active_llm_process_tree_pids() -> std::collections::HashSet<u32> {
    let roots: Vec<u32> = state_lock()
        .lock()
        .map(|g| {
            let mut r = Vec::new();
            if let Some(ref b) = g.backend {
                r.push(b.pid);
            }
            if let Some(ref rpc) = g.rpc_server {
                r.push(rpc.pid);
            }
            r
        })
        .unwrap_or_default();
    if roots.is_empty() {
        return std::collections::HashSet::new();
    }
    let pairs = snapshot_process_parent_pairs();
    collect_descendant_pids(&roots, &pairs)
}

pub(crate) fn record_tracked(slot: TrackedSlot, proc_info: TrackedProc) {
    if let Ok(mut guard) = state_lock().lock() {
        *guard.slot_mut(slot) = Some(proc_info);
        guard.save_to_disk();
    }
}

pub(crate) fn clear_tracked_if_pid(slot: TrackedSlot, pid: u32) {
    if let Ok(mut guard) = state_lock().lock() {
        let slot_ref = guard.slot_mut(slot);
        if slot_ref.as_ref().map(|t| t.pid) == Some(pid) {
            *slot_ref = None;
            guard.save_to_disk();
        }
    }
}

fn stop_tracked_slot(slot: TrackedSlot) -> bool {
    let entry = if let Ok(mut guard) = state_lock().lock() {
        let taken = guard.slot_mut(slot).take();
        if taken.is_some() {
            guard.save_to_disk();
        }
        taken
    } else {
        None
    };

    if let Some(tp) = entry
        && platform::verify_process_identity(tp.pid, &tp.exe_name, &tp.start_id) {
            platform::stop_process_tree(tp.pid);
            return true;
        }
    false
}

pub fn stop_tracked_backend() -> bool {
    super::speed::reset_backend_speed();
    stop_tracked_slot(TrackedSlot::Backend)
}

pub fn stop_tracked_frontend() -> bool {
    stop_tracked_slot(TrackedSlot::Frontend)
}

pub fn stop_tracked_mcpo() -> bool {
    stop_tracked_slot(TrackedSlot::Mcpo)
}

pub fn stop_tracked_rpc_server() -> bool {
    stop_tracked_slot(TrackedSlot::RpcServer)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompanionProbe {
    pub port: u16,
    pub process_name: String,
}

#[cfg(windows)]
pub fn snapshot_running_process_names() -> std::collections::HashSet<String> {
    use std::ffi::c_void;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE: *mut c_void = (-1isize) as *mut c_void;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    let mut names = std::collections::HashSet::new();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == INVALID_HANDLE {
        return names;
    }
    let mut entry = ProcessEntry32W {
        dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0u16; 260],
    };
    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            let len = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            if len > 0 {
                let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
                names.insert(name.to_ascii_lowercase());
            }
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        CloseHandle(snap);
    }
    names
}

#[cfg(target_os = "linux")]
pub fn snapshot_running_process_names() -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return names;
    };
    for ent in entries.flatten() {
        let fname = ent.file_name();
        let Some(s) = fname.to_str() else { continue };
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(comm) = std::fs::read_to_string(ent.path().join("comm")) {
            let t = comm.trim();
            if !t.is_empty() {
                names.insert(t.to_ascii_lowercase());
            }
        }
    }
    names
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn snapshot_running_process_names() -> std::collections::HashSet<String> {
    std::collections::HashSet::new()
}

pub fn poll_tracked_processes(companion_ports: &[u16]) -> ProcStatus {
    let probes: Vec<CompanionProbe> = companion_ports
        .iter()
        .map(|&port| CompanionProbe {
            port,
            process_name: String::new(),
        })
        .collect();
    poll_tracked_processes_with_probes(&probes)
}

pub fn poll_tracked_processes_with_probes(probes: &[CompanionProbe]) -> ProcStatus {
    let snapshot = state_lock()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    let check_alive = |opt: &Option<TrackedProc>| -> bool {
        opt.as_ref()
            .map(|tp| platform::is_pid_running_as(tp.pid, &tp.exe_name))
            .unwrap_or(false)
    };

    let backend_on = check_alive(&snapshot.backend);
    let frontend_on = check_alive(&snapshot.frontend);
    let mcpo_on = check_alive(&snapshot.mcpo);
    let rpc_server_on = check_alive(&snapshot.rpc_server);

    let mut pruned = false;
    if let Ok(mut guard) = state_lock().lock() {
        if !backend_on
            && let Some(snap) = snapshot.backend.as_ref()
            && guard.backend.as_ref().map(|t| t.pid) == Some(snap.pid)
        {
            guard.backend = None;
            pruned = true;
        }
        if !frontend_on
            && let Some(snap) = snapshot.frontend.as_ref()
            && guard.frontend.as_ref().map(|t| t.pid) == Some(snap.pid)
        {
            guard.frontend = None;
            pruned = true;
        }
        if !mcpo_on
            && let Some(snap) = snapshot.mcpo.as_ref()
            && guard.mcpo.as_ref().map(|t| t.pid) == Some(snap.pid)
        {
            guard.mcpo = None;
            pruned = true;
        }
        if !rpc_server_on
            && let Some(snap) = snapshot.rpc_server.as_ref()
            && guard.rpc_server.as_ref().map(|t| t.pid) == Some(snap.pid)
        {
            guard.rpc_server = None;
            pruned = true;
        }
        if pruned {
            guard.save_to_disk();
        }
    }

    let mut comp = [false; 8];
    let need_proc_snap = probes
        .iter()
        .take(8)
        .any(|p| !p.process_name.trim().is_empty());
    let running_procs = if need_proc_snap {
        snapshot_running_process_names()
    } else {
        std::collections::HashSet::new()
    };
    for (i, probe) in probes.iter().take(8).enumerate() {
        let by_port = probe.port > 0 && platform::is_port_open("127.0.0.1", probe.port);
        let p_name = probe.process_name.trim();
        let by_proc = !p_name.is_empty() && running_procs.contains(&p_name.to_ascii_lowercase());
        comp[i] = by_port || by_proc;
    }

    ProcStatus {
        llama: backend_on,
        owu: frontend_on,
        mcpo: mcpo_on,
        rpc_server: rpc_server_on,
        companion_running: comp,
    }
}

pub(crate) fn normalize_probe_host(host: &str) -> &str {
    let h = host.trim();
    if h.is_empty() || h == "0.0.0.0" || h == "::" || h == "[::]" {
        "127.0.0.1"
    } else {
        h
    }
}

pub(crate) fn wait_for_port_release(host: &str, port: u16, max_wait_ms: u64) {
    if port == 0 {
        return;
    }
    let deadline = Instant::now() + Duration::from_millis(max_wait_ms);
    while Instant::now() < deadline {
        if !platform::is_port_open(host, port) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

pub fn poll_processes_once(_backend_exes: &[String]) -> ProcStatus {
    poll_tracked_processes(&[])
}

pub fn poll_processes_full(
    _backend_exes: &[String],
    _frontend_exe: &str,
    companion_ports: &[u16],
) -> ProcStatus {
    poll_tracked_processes(companion_ports)
}

pub fn stop_process(exe_name: &str) {
    platform::stop_process_by_name(exe_name);
}

pub fn stop_all_backends(_backend_exes: &[String]) {
    stop_tracked_backend();
}

pub const RPC_PROBE_TIMEOUT_MS: u64 = 400;

pub fn probe_tcp_endpoint(endpoint: &str, timeout_ms: u64) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    let trimmed = endpoint.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Ok(addrs) = trimmed.to_socket_addrs() else {
        return false;
    };
    let timeout = Duration::from_millis(timeout_ms.max(10));
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod companion_probe_tests {
    use super::*;

    #[test]
    fn process_name_snapshot_detects_current_test_binary() {
        let exe_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_default();
        if exe_name.is_empty() {
            return;
        }
        let names = snapshot_running_process_names();
        let needle = if cfg!(target_os = "linux") {
            exe_name.chars().take(15).collect::<String>().to_ascii_lowercase()
        } else {
            exe_name.to_ascii_lowercase()
        };
        assert!(
            names.contains(&needle),
            "expected running process snapshot to contain '{needle}'"
        );
        assert!(!names.contains("definitely_missing_process_99999.exe"));
    }
}
