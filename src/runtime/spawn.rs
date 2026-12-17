//! MODULE: src/runtime/spawn.rs
//! OWNS: Managed process spawning, pipe streaming, port-free guards, frontend/mcpo/companion launch & stoppers.
//! DEPENDS_ON: config::{AppConfig, CompanionService}, platform, runtime::state_file
//! INVARIANTS: Verifies PID + start_id before terminating; intentional stops never alert Error Log.
//! TESTS: tests/workers_lan_tests.rs

use super::state_file::{RunningState, TrackedProc, wait_for_port_release};
use crate::config::{AppConfig, CompanionService};
use crate::platform::{
    CommandExtPlatform, default_exe_name, get_process_start_id, is_port_open, normalize_probe_host,
    run_script_background, spawn_in_external_terminal, stop_process_tree, verify_process_identity,
};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

/// Callback invoked for every stdout/stderr line streamed from a managed process.
pub type LineSink = Arc<dyn Fn(String) + Send + Sync>;

static INTENTIONAL_STOP_PIDS: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();

fn mark_intentional_stop(pid: u32) {
    if pid == 0 {
        return;
    }
    if let Ok(mut set) = INTENTIONAL_STOP_PIDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        if set.len() > 64 {
            set.clear();
        }
        set.insert(pid);
    }
}

fn take_intentional_stop(pid: u32) -> bool {
    INTENTIONAL_STOP_PIDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .is_ok_and(|mut set| set.remove(&pid))
}

/// Managed process slot for targeted stop operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackedSlot {
    Backend,
    Frontend,
    Mcpo,
    RpcServer,
}

/// Bundled context keeping launcher signatures compact and borrow-safe.
pub struct LaunchContext<'a> {
    pub config_dir: &'a Path,
    pub cfg: &'a AppConfig,
    pub state: &'a mut RunningState,
    pub on_engine_line: LineSink,
    pub on_frontend_line: LineSink,
}

/// Ensures `host:port` is free (waiting up to 1.5 s if recently stopped) before spawning.
pub(super) fn ensure_port_free(host: &str, port: u16, service_name: &str) -> Result<(), String> {
    let probe_host = normalize_probe_host(host);
    if is_port_open(&probe_host, port) && !wait_for_port_release(&probe_host, port, 1500) {
        return Err(format!(
            "{service_name} port {port} is already in use by another process outside AI Control Center."
        ));
    }
    Ok(())
}

/// Spawns a child process either in an external terminal or piped into `sink`, returning its `TrackedProc`.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_managed(
    exe: &Path,
    work_dir: &Path,
    args: &[String],
    envs: &[(String, String)],
    external_console: bool,
    title: &str,
    sink: LineSink,
    mut meta: TrackedProc,
) -> Result<Option<TrackedProc>, String> {
    if external_console {
        spawn_in_external_terminal(title, exe, work_dir, args, envs)?;
        return Ok(None);
    }
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(work_dir)
        .no_window()
        .prepare_managed()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed spawning {}: {e}", exe.display()))?;
    let pid = child.id();
    meta.pid = pid;
    meta.exe_name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("engine")
        .to_string();
    meta.start_id = get_process_start_id(pid);

    if let Some(stdout) = child.stdout.take() {
        spawn_pipe_reader(stdout, sink.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_pipe_reader(stderr, sink.clone());
    }
    let exe_label = meta.exe_name.clone();
    thread::spawn(move || {
        if let Ok(status) = child.wait() {
            if take_intentional_stop(pid) {
                sink(format!("[{exe_label} STOPPED]"));
            } else {
                let code = status
                    .code()
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "signal".into());
                sink(format!("[{exe_label} EXITED] exit code: {code}"));
            }
        }
    });
    Ok(Some(meta))
}

fn spawn_pipe_reader<R: Read + Send + 'static>(reader: R, sink: LineSink) {
    thread::spawn(move || {
        let mut buf_reader = BufReader::new(reader);
        let mut raw = Vec::new();
        while let Ok(n) = buf_reader.read_until(b'\n', &mut raw) {
            if n == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&raw);
            sink(text.trim_end_matches(['\r', '\n']).to_string());
            raw.clear();
        }
    });
}

/// Launches the configured chat frontend (Open WebUI or custom UI).
pub fn launch_frontend(ctx: &mut LaunchContext<'_>) -> Result<(), String> {
    let exe = ctx.cfg.frontend.effective_exe_path();
    if !exe.is_file() {
        return Err(format!("Frontend executable not found: {}", exe.display()));
    }
    stop_slot(ctx.config_dir, ctx.state, TrackedSlot::Frontend);
    ensure_port_free("127.0.0.1", ctx.cfg.frontend.port, ctx.cfg.frontend.effective_name())?;

    let work_dir = if ctx.cfg.frontend.work_dir.trim().is_empty() {
        exe.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
    } else {
        Path::new(ctx.cfg.frontend.work_dir.trim()).to_path_buf()
    };
    let args = ctx.cfg.frontend.effective_args();
    let envs = vec![
        ("PYTHONUNBUFFERED".to_string(), "1".to_string()),
        ("PYTHONIOENCODING".to_string(), "utf-8".to_string()),
        ("ENABLE_VERSION_UPDATE_CHECK".to_string(), "false".to_string()),
    ];
    let label = ctx.cfg.frontend.effective_name().to_string();
    let tracked = spawn_managed(
        &exe,
        &work_dir,
        &args,
        &envs,
        ctx.cfg.ui.use_external_consoles,
        &label,
        ctx.on_frontend_line.clone(),
        TrackedProc {
            label: label.clone(),
            ..TrackedProc::default()
        },
    )?;
    ctx.state.frontend = tracked;
    let _ = ctx.state.save(ctx.config_dir);
    Ok(())
}

/// Launches optional `mcpo` proxy (`Plus`).
pub fn launch_mcpo(config_dir: &Path, cfg: &AppConfig, state: &mut RunningState) -> Result<(), String> {
    let raw = cfg.plus.mcpo_exe.trim();
    let exe = if raw.is_empty() {
        Path::new(&default_exe_name("mcpo")).to_path_buf()
    } else {
        Path::new(raw).to_path_buf()
    };
    stop_slot(config_dir, state, TrackedSlot::Mcpo);
    ensure_port_free("127.0.0.1", cfg.plus.mcpo_port, "mcpo")?;

    let child = Command::new(&exe)
        .args(["--port", &cfg.plus.mcpo_port.to_string()])
        .no_window()
        .prepare_managed()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed starting mcpo: {e}"))?;
    let pid = child.id();
    state.mcpo = Some(TrackedProc {
        pid,
        exe_name: default_exe_name("mcpo"),
        start_id: get_process_start_id(pid),
        label: "mcpo".to_string(),
        ..TrackedProc::default()
    });
    let _ = state.save(config_dir);
    Ok(())
}

pub fn start_companion(svc: &CompanionService) -> Result<(), String> {
    run_script_background(&svc.start_cmd)
}

pub fn stop_companion(svc: &CompanionService) -> Result<(), String> {
    run_script_background(&svc.stop_cmd)
}

/// Stops one tracked process slot (verifying PID + start_id first) and updates `running_state.toml`.
pub fn stop_slot(config_dir: &Path, state: &mut RunningState, slot: TrackedSlot) -> bool {
    let target = match slot {
        TrackedSlot::Backend => state.backend.take(),
        TrackedSlot::Frontend => state.frontend.take(),
        TrackedSlot::Mcpo => state.mcpo.take(),
        TrackedSlot::RpcServer => state.rpc_server.take(),
    };
    let stopped = if let Some(p) = target {
        if verify_process_identity(p.pid, &p.exe_name, &p.start_id) {
            mark_intentional_stop(p.pid);
            stop_process_tree(p.pid);
            true
        } else {
            false
        }
    } else {
        false
    };
    let _ = state.save(config_dir);
    stopped
}

/// Stops all tracked processes and any configured companion services with stop scripts.
pub fn stop_all_tracked(config_dir: &Path, cfg: &AppConfig, state: &mut RunningState) {
    for slot in [
        TrackedSlot::Backend,
        TrackedSlot::Frontend,
        TrackedSlot::Mcpo,
        TrackedSlot::RpcServer,
    ] {
        stop_slot(config_dir, state, slot);
    }
    for svc in &cfg.plus.companion_services {
        if svc.enabled && !svc.stop_cmd.trim().is_empty() {
            let _ = stop_companion(svc);
        }
    }
}