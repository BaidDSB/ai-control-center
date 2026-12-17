//! MODULE: src/platform/process_win.rs
//! OWNS: Windows zero-spawn process snapshots, PID+start-time verification, and process-tree control.
//! DEPENDS_ON: std (kernel32 FFI + taskkill for tree termination)
//! INVARIANTS: Zero tasklist/powershell spawns during polling; PID 0 never verifies as running.
//! TESTS: tests/platform_tests.rs

use std::collections::HashSet;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

/// Extension methods for spawning hidden or detached processes cleanly on Windows.
pub trait CommandExtPlatform {
    fn no_window(&mut self) -> &mut Self;
    fn new_console(&mut self) -> &mut Self;
    fn prepare_managed(&mut self) -> &mut Self;
}

impl CommandExtPlatform for Command {
    fn no_window(&mut self) -> &mut Self {
        self.creation_flags(CREATE_NO_WINDOW)
    }

    fn new_console(&mut self) -> &mut Self {
        self.creation_flags(CREATE_NEW_CONSOLE)
    }

    fn prepare_managed(&mut self) -> &mut Self {
        self
    }
}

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

#[repr(C)]
#[derive(Default)]
struct FileTime {
    dw_low_date_time: u32,
    dw_high_date_time: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
    fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32)
        -> *mut c_void;
    fn GetProcessTimes(
        h_process: *mut c_void,
        lp_creation_time: *mut FileTime,
        lp_exit_time: *mut FileTime,
        lp_kernel_time: *mut FileTime,
        lp_user_time: *mut FileTime,
    ) -> i32;
    fn CloseHandle(h_object: *mut c_void) -> i32;
}

/// Captures `(pid, parent_pid, exe_name)` for every running Windows process with zero child spawns.
fn snapshot_processes() -> Vec<(u32, u32, String)> {
    let invalid = (-1isize) as *mut c_void;
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == invalid {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(256);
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
            let nul = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            let name = String::from_utf16_lossy(&entry.sz_exe_file[..nul]);
            out.push((entry.th32_process_id, entry.th32_parent_process_id, name));
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        CloseHandle(snap);
    }
    out
}

/// Case-insensitive executable name comparison that ignores optional `.exe` suffixes.
pub fn exe_name_matches(actual: &str, expected: &str) -> bool {
    let norm = |s: &str| {
        let base = s
            .trim()
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        base.strip_suffix(".exe").unwrap_or(&base).to_string()
    };
    let a = norm(actual);
    let e = norm(expected);
    !a.is_empty() && !e.is_empty() && a == e
}

/// Returns lowercased executable names for all currently running processes (zero spawns).
pub fn snapshot_running_process_names() -> HashSet<String> {
    snapshot_processes()
        .into_iter()
        .map(|(_, _, name)| name.to_ascii_lowercase())
        .collect()
}

/// Returns `(pid, parent_pid)` pairs for all running processes (used to walk LLM process trees).
pub fn snapshot_process_parent_pairs() -> Vec<(u32, u32)> {
    snapshot_processes()
        .into_iter()
        .map(|(pid, ppid, _)| (pid, ppid))
        .collect()
}

/// Returns true if `pid` is currently running and its executable name matches `expected_exe`.
pub fn is_pid_running_as(pid: u32, expected_exe: &str) -> bool {
    if pid == 0 || expected_exe.trim().is_empty() {
        return false;
    }
    snapshot_processes()
        .into_iter()
        .any(|(p, _, name)| p == pid && exe_name_matches(&name, expected_exe))
}

/// Returns the process creation timestamp (100-ns Win32 FILETIME ticks) to guard against PID reuse.
pub fn get_process_start_id(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return String::new();
    }
    let mut creation = FileTime::default();
    let mut exit = FileTime::default();
    let mut kernel = FileTime::default();
    let mut user = FileTime::default();
    let ok = unsafe {
        GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) != 0
    };
    unsafe {
        CloseHandle(handle);
    }
    if ok {
        let ticks =
            (u64::from(creation.dw_high_date_time) << 32) | u64::from(creation.dw_low_date_time);
        ticks.to_string()
    } else {
        String::new()
    }
}

/// Verifies both executable name and (when present) creation timestamp before trusting a saved PID.
pub fn verify_process_identity(pid: u32, expected_exe: &str, expected_start_id: &str) -> bool {
    if !is_pid_running_as(pid, expected_exe) {
        return false;
    }
    if expected_start_id.trim().is_empty() {
        return true;
    }
    get_process_start_id(pid) == expected_start_id.trim()
}

/// Terminates a tracked process and all of its child processes.
pub fn stop_process_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .no_window()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Stops all instances of an executable name (used strictly for opt-in Pre-RPC cleanup).
pub fn stop_process_by_name(name: &str) {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return;
    }
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/IM", trimmed])
        .no_window()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}