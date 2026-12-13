//! MODULE: src/platform/process_unix.rs
//! OWNS: Linux/Unix `/proc` process snapshots, PID+starttime verification, and process-group control.
//! DEPENDS_ON: std
//! INVARIANTS: Rejects zombie ('Z') processes; handles Linux 15-char `/proc/<pid>/comm` truncation.
//! TESTS: tests/platform_tests.rs

use std::collections::HashSet;
use std::fs;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// Extension methods for spawning managed processes cleanly on Unix/Linux.
pub trait CommandExtPlatform {
    fn no_window(&mut self) -> &mut Self;
    fn new_console(&mut self) -> &mut Self;
    fn prepare_managed(&mut self) -> &mut Self;
}

impl CommandExtPlatform for Command {
    fn no_window(&mut self) -> &mut Self {
        self
    }

    fn new_console(&mut self) -> &mut Self {
        self
    }

    fn prepare_managed(&mut self) -> &mut Self {
        self.process_group(0)
    }
}

/// Case-insensitive executable comparison stripping `.exe` and tolerating Linux 15-char `comm` truncation.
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
    if a.is_empty() || e.is_empty() {
        return false;
    }
    if a == e {
        return true;
    }
    a.len() == 15 && e.starts_with(&a)
}

/// Parses `(state_char, ppid, starttime)` from `/proc/<pid>/stat`.
fn parse_proc_stat(pid: u32) -> Option<(char, u32, String)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rparen = stat.rfind(')')?;
    let after = stat.get(rparen + 2..)?;
    let mut fields = after.split_whitespace();
    let state = fields.next()?.chars().next()?;
    let ppid = fields.next()?.parse::<u32>().ok()?;
    // Field 22 (`starttime`) is 19 tokens after `state` (index 19 from `after` start -> nth(17) after ppid)
    let starttime = fields.nth(17)?.to_string();
    Some((state, ppid, starttime))
}

/// Returns lowercased process names from `/proc/<pid>/comm`.
pub fn snapshot_running_process_names() -> HashSet<String> {
    let mut out = HashSet::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return out;
    };
    for ent in entries.flatten() {
        let fname = ent.file_name();
        if fname.to_str().is_some_and(|s| s.parse::<u32>().is_ok())
            && let Ok(comm) = fs::read_to_string(ent.path().join("comm"))
        {
            let clean = comm.trim().to_ascii_lowercase();
            if !clean.is_empty() {
                out.insert(clean);
            }
        }
    }
    out
}

/// Returns `(pid, parent_pid)` pairs for all running processes.
pub fn snapshot_process_parent_pairs() -> Vec<(u32, u32)> {
    let mut pairs = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return pairs;
    };
    for ent in entries.flatten() {
        let fname = ent.file_name();
        if let Some(pid) = fname.to_str().and_then(|s| s.parse::<u32>().ok())
            && let Some((_, ppid, _)) = parse_proc_stat(pid)
        {
            pairs.push((pid, ppid));
        }
    }
    pairs
}

/// Returns true if `pid` is alive (non-zombie) and matches `expected_exe` via `comm` or `cmdline`.
pub fn is_pid_running_as(pid: u32, expected_exe: &str) -> bool {
    if pid == 0 || expected_exe.trim().is_empty() {
        return false;
    }
    let Some((state, _, _)) = parse_proc_stat(pid) else {
        return false;
    };
    if state == 'Z' {
        return false;
    }
    if let Ok(comm) = fs::read_to_string(format!("/proc/{pid}/comm"))
        && exe_name_matches(&comm, expected_exe)
    {
        return true;
    }
    if let Ok(bytes) = fs::read(format!("/proc/{pid}/cmdline")) {
        for arg in bytes.split(|&b| b == 0).take(3) {
            let s = String::from_utf8_lossy(arg);
            if exe_name_matches(&s, expected_exe) {
                return true;
            }
        }
    }
    false
}

/// Returns Linux `/proc/<pid>/stat` field 22 (`starttime`) to guard against PID recycling.
pub fn get_process_start_id(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    parse_proc_stat(pid).map(|(_, _, st)| st).unwrap_or_default()
}

/// Verifies both executable name and (when present) start timestamp before trusting a saved PID.
pub fn verify_process_identity(pid: u32, expected_exe: &str, expected_start_id: &str) -> bool {
    if !is_pid_running_as(pid, expected_exe) {
        return false;
    }
    if expected_start_id.trim().is_empty() {
        return true;
    }
    get_process_start_id(pid) == expected_start_id.trim()
}

/// Terminates the managed process group (`-pid`) with SIGTERM, then SIGKILL after 300 ms.
pub fn stop_process_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    let pgid = format!("-{pid}");
    let _ = Command::new("kill")
        .args(["-TERM", &pgid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    thread::sleep(Duration::from_millis(300));
    let _ = Command::new("kill")
        .args(["-KILL", &pgid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Stops processes by name (used strictly for opt-in Pre-RPC cleanup).
pub fn stop_process_by_name(name: &str) {
    let clean = name
        .trim()
        .strip_suffix(".exe")
        .unwrap_or(name.trim());
    if clean.is_empty() {
        return;
    }
    let _ = Command::new("pkill")
        .args(["-TERM", "-f", clean])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    thread::sleep(Duration::from_millis(250));
    let _ = Command::new("pkill")
        .args(["-KILL", "-f", clean])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}