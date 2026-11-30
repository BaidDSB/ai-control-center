use std::sync::Arc;
use super::console::{SharedConsole, SharedErrors, UiNotifier, UiNotifyTarget, spawn_pipe_reader};
use super::state::{
    active_backend_info, clear_tracked_if_pid, normalize_probe_host, probe_tcp_endpoint,
    record_tracked, stop_tracked_backend, stop_tracked_frontend, stop_tracked_mcpo,
    wait_for_port_release, TrackedMeta, TrackedProc, TrackedSlot, RPC_PROBE_TIMEOUT_MS,
};
use crate::config::{ModelProfile, ProfileRpcPolicy, RoutingSet, StackConfig};

#[derive(Clone, Debug, Default)]
pub struct LaunchOutcome {
    pub launched_profile_id: String,
    pub launched_profile_name: String,
    pub used_paired_fallback: bool,
    pub rpc_endpoint: Option<String>,
    pub rpc_note: Option<String>,
}

type ProfileRpcResolution<'a> = (&'a ModelProfile, Option<String>, bool, Option<String>);
type SetRpcResolution = (Option<bool>, Option<String>, Option<String>);

fn resolve_profile_rpc_for_launch<'a>(
    cfg: &'a StackConfig,
    profile: &'a ModelProfile,
    forced_rpc_online: Option<bool>,
) -> Result<ProfileRpcResolution<'a>, String> {
    if !profile.single.use_rpc {
        return Ok((profile, None, false, None));
    }
    let policy = cfg.effective_rpc_policy(&profile.single);
    let ep_opt = cfg.effective_rpc_for_profile(&profile.single, None);

    let reachable = match (ep_opt.as_deref(), forced_rpc_online) {
        (None, _) => false,
        (Some(_), Some(forced)) => forced,
        (Some(ep), None) => probe_tcp_endpoint(ep, RPC_PROBE_TIMEOUT_MS),
    };

    if reachable && let Some(ep) = ep_opt {
        return Ok((
            profile,
            Some(ep.clone()),
            false,
            Some(format!(
                "[RPC] {} probe OK ({ep}) -> pooling remote GPU VRAM",
                policy.short_label()
            )),
        ));
    }

    let ep_desc = ep_opt.as_deref().unwrap_or("unconfigured Secondary Node");
    match policy {
        ProfileRpcPolicy::Strict => Err(format!(
            "[RPC Strict] Profile '{}' requires {ep_desc}, which is offline ({RPC_PROBE_TIMEOUT_MS}ms probe) - launch blocked to prevent OOM.",
            profile.name
        )),
        ProfileRpcPolicy::PairedFallback => {
            if let Some(twin) = cfg.resolve_paired_fallback(profile) {
                Ok((
                    twin,
                    None,
                    true,
                    Some(format!(
                        "[RPC Paired] {ep_desc} unreachable - switched '{}' to paired local profile '{}'.",
                        profile.name, twin.name
                    )),
                ))
            } else {
                Ok((
                    profile,
                    None,
                    false,
                    Some(format!(
                        "[RPC Paired] {ep_desc} unreachable and no local twin is selected - falling back locally (--rpc stripped)."
                    )),
                ))
            }
        }
        ProfileRpcPolicy::Auto => Ok((
            profile,
            None,
            false,
            Some(format!(
                "[RPC] {ep_desc} unreachable ({RPC_PROBE_TIMEOUT_MS}ms probe) - Auto zero-wait fallback to local GPU/RAM."
            )),
        )),
    }
}

fn resolve_set_rpc_for_launch(
    cfg: &StackConfig,
    linked: &[&ModelProfile],
    forced_rpc_online: Option<bool>,
) -> Result<SetRpcResolution, String> {
    let any_rpc = linked.iter().any(|p| p.single.use_rpc);
    if !any_rpc {
        return Ok((None, None, None));
    }

    let first_ep = linked
        .iter()
        .find_map(|p| cfg.effective_rpc_for_profile(&p.single, None));

    let reachable = match (first_ep.as_deref(), forced_rpc_online) {
        (None, _) => false,
        (Some(_), Some(forced)) => forced,
        (Some(ep), None) => probe_tcp_endpoint(ep, RPC_PROBE_TIMEOUT_MS),
    };

    if reachable && let Some(ep) = first_ep {
        return Ok((
            Some(true),
            Some(ep.clone()),
            Some(format!(
                "[RPC] Probe OK ({ep}) -> RPC enabled for marked profiles"
            )),
        ));
    }

    let ep_desc = first_ep.as_deref().unwrap_or("unconfigured Secondary Node");
    if let Some(strict_prof) = linked.iter().copied().find(|p| {
        p.single.use_rpc && cfg.effective_rpc_policy(&p.single) == ProfileRpcPolicy::Strict
    }) {
        return Err(format!(
            "[RPC Strict] Profile '{}' in Routing Set requires {ep_desc}, which is offline ({RPC_PROBE_TIMEOUT_MS}ms probe) - Routing Set launch blocked.",
            strict_prof.name
        ));
    }

    let mut paired_notes: Vec<String> = Vec::new();
    for p in linked {
        if p.single.use_rpc
            && cfg.effective_rpc_policy(&p.single) == ProfileRpcPolicy::PairedFallback
            && let Some(twin) = cfg.resolve_paired_fallback(p)
        {
            paired_notes.push(format!("{} -> {}", p.swap_model_id(), twin.name));
        }
    }

    let note = if !paired_notes.is_empty() {
        format!(
            "[RPC Paired] {ep_desc} unreachable - local twins active ({}).",
            paired_notes.join(", ")
        )
    } else if first_ep.is_none() {
        "[RPC] RPC-enabled profile(s) in set, but Secondary Node is disabled/empty - running locally."
            .to_string()
    } else {
        format!(
            "[RPC] {ep_desc} unreachable ({RPC_PROBE_TIMEOUT_MS}ms probe) - Auto zero-wait fallback to local GPU/RAM."
        )
    };
    Ok((Some(false), None, Some(note)))
}
use crate::platform::{self, CommandExtPlatform};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

pub fn sync_live_llama_swap_yaml(cfg: &StackConfig) -> Result<bool, String> {
    let empty = std::collections::HashMap::new();
    sync_live_llama_swap_yaml_with_overrides(cfg, &empty)
}

pub fn sync_live_llama_swap_yaml_with_overrides(
    cfg: &StackConfig,
    session_overrides: &std::collections::HashMap<String, String>,
) -> Result<bool, String> {
    let Some(info) = active_backend_info() else {
        return Ok(false);
    };
    if info.routing_mode != "llama_swap" || info.routing_set_id.is_empty() {
        return Ok(false);
    }
    if !platform::is_pid_running_as(info.pid, &info.exe_name) {
        return Ok(false);
    }
    let Some(set) = cfg.routing_sets.iter().find(|s| s.id == info.routing_set_id) else {
        return Ok(false);
    };
    if set.mode != "llama_swap" || set.profile_ids.is_empty() {
        return Ok(false);
    }
    let mut linked: Vec<&ModelProfile> = Vec::new();
    for pid in &set.profile_ids {
        let Some(p) = cfg.find_profile(pid) else {
            return Err(format!("linked profile '{pid}' missing"));
        };
        linked.push(p);
    }
    let forced_rpc = if info.rpc_endpoint.trim().is_empty() {
        None
    } else {
        Some(true)
    };
    let (rpc_reachable, _, _) = resolve_set_rpc_for_launch(cfg, &linked, forced_rpc)?;
    for p in &linked {
        let (eff_p, resolved_rpc, _) = cfg.resolve_slot_profile(p, rpc_reachable);
        let (cmd_check, _) = eff_p.build_swap_cmd_and_env_with_dirs(
            cfg.model_dirs(),
            &cfg.llama_dir,
            &cfg.saved_engines,
            resolved_rpc.as_deref(),
        );
        if !cmd_check.contains("${PORT}") {
            return Err(format!("profile '{}' is missing {{port}}/{{addr}}", eff_p.name));
        }
    }
    let init_pid = session_overrides.get(&set.id).map(|s| s.as_str());
    let yaml = cfg.build_routing_set_yaml_with_options(set, rpc_reachable, init_pid);
    fs::write(cfg.resolved_llama_swap_yaml_path(), yaml)
        .map_err(|e| format!("failed writing llama-swap.yaml: {e}"))?;
    Ok(true)
}

pub fn collect_backend_exes(cfg: &StackConfig) -> Vec<String> {
    let mut exes: Vec<String> = vec![
        platform::default_exe_name("llama-swap"),
        platform::default_exe_name("llama-server"),
    ];
    let mut push_unique = |name: &str| {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        if !exes.iter().any(|e| e.eq_ignore_ascii_case(trimmed)) {
            exes.push(trimmed.to_string());
        }
    };
    if let Some(fname) = Path::new(&cfg.llama_swap_exe)
        .file_name()
        .and_then(|s| s.to_str())
    {
        push_unique(fname);
    }
    for eng in &cfg.saved_engines {
        push_unique(&eng.exe_name);
    }
    for grp in &cfg.groups {
        for prof in &grp.profiles {
            push_unique(prof.effective_engine_exe());
        }
    }
    exes
}

#[allow(clippy::too_many_arguments)]
fn spawn_monitored(
    exe: &Path,
    work_dir: &Path,
    args: &[String],
    extra_envs: &[(&str, &str)],
    use_external_cmd: bool,
    header_lines: &[String],
    tag: &'static str,
    slot: TrackedSlot,
    meta: TrackedMeta,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<(), String> {
    let exe_name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("engine")
        .to_string();
    let mut cmd = Command::new(exe);
    cmd.current_dir(work_dir).args(args);
    for (k, v) in extra_envs {
        cmd.env(k, v);
    }
    platform::prepare_managed_command(&mut cmd);

    if use_external_cmd {
        let child = cmd
            .new_console()
            .spawn()
            .map_err(|e| format!("Failed starting {exe_name}: {e}"))?;
        let pid = child.id();
        let start_id = platform::get_process_start_id(pid);
        record_tracked(
            slot,
            TrackedProc {
                pid,
                exe_name,
                start_id,
                label: meta.label,
                routing_set_id: meta.routing_set_id,
                routing_mode: meta.routing_mode,
                profile_id: meta.profile_id,
                rpc_endpoint: meta.rpc_endpoint,
            },
        );
        return Ok(());
    }

    if let Ok(mut c) = console.lock() {
        c.push("================================================================".to_string());
        for line in header_lines {
            c.push(line.clone());
        }
        c.push("================================================================".to_string());
    }

    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .no_window()
        .spawn()
        .map_err(|e| format!("Failed starting {exe_name}: {e}"))?;

    let pid = child.id();
    let start_id = platform::get_process_start_id(pid);
    record_tracked(
        slot,
        TrackedProc {
            pid,
            exe_name: exe_name.clone(),
            start_id,
            label: meta.label,
            routing_set_id: meta.routing_set_id,
            routing_mode: meta.routing_mode,
            profile_id: meta.profile_id,
            rpc_endpoint: meta.rpc_endpoint,
        },
    );

    if let Some(stdout) = child.stdout.take() {
        spawn_pipe_reader(
            stdout,
            "",
            tag,
            Arc::clone(&console),
            Arc::clone(&errors),
            Arc::clone(&notify),
        );
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_pipe_reader(
            stderr,
            "",
            tag,
            Arc::clone(&console),
            Arc::clone(&errors),
            Arc::clone(&notify),
        );
    }

    let wait_console = Arc::clone(&console);
    let wait_notify = Arc::clone(&notify);
    thread::spawn(move || {
        let status = child.wait();
        clear_tracked_if_pid(slot, pid);
        if let Ok(mut c) = wait_console.lock() {
            match status {
                Ok(s) => c.push(format!("[{exe_name} EXITED] {s}")),
                Err(e) => c.push(format!("[{exe_name} WAIT ERROR] {e}")),
            }
        }
        wait_notify(UiNotifyTarget::Both);
    });

    notify(UiNotifyTarget::Console);
    Ok(())
}

pub fn launch_single_profile(
    cfg: &StackConfig,
    profile: &ModelProfile,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<(), String> {
    launch_single_profile_detailed(cfg, profile, None, console, errors, notify).map(|_| ())
}

pub fn launch_single_profile_detailed(
    cfg: &StackConfig,
    profile: &ModelProfile,
    forced_rpc_online: Option<bool>,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<LaunchOutcome, String> {
    let (eff_profile, resolved_rpc, used_twin, rpc_note) =
        resolve_profile_rpc_for_launch(cfg, profile, forced_rpc_online)?;

    let engine_kind = eff_profile.effective_engine_kind();
    let engine_dir = eff_profile.effective_engine_dir(&cfg.llama_dir);
    let engine_exe = eff_profile.effective_engine_exe();
    let exe = Path::new(engine_dir).join(engine_exe);

    if !exe.exists() {
        return Err(format!(
            "Engine executable '{engine_exe}' not found at {}",
            exe.display()
        ));
    }
    let model_path = Path::new(&cfg.models_dir).join(&eff_profile.single.model_rel_path);
    if !model_path.exists() {
        return Err(format!("Model file not found: {}", model_path.display()));
    }
    if eff_profile.single.use_mmproj && !eff_profile.single.mmproj_rel_path.trim().is_empty() {
        let mm_path = crate::config::resolve_aux_gguf_path(
            cfg.effective_mmproj_dir(),
            &cfg.models_dir,
            &eff_profile.single.mmproj_rel_path,
        );
        if !mm_path.exists() {
            return Err(format!("mmproj file not found: {}", mm_path.display()));
        }
    }
    if eff_profile.single.is_mtp_draft_enabled()
        && !eff_profile.single.mtp_draft_model_rel.trim().is_empty()
    {
        let mtp_path = crate::config::resolve_aux_gguf_path(
            cfg.effective_mtp_dir(),
            &cfg.models_dir,
            &eff_profile.single.mtp_draft_model_rel,
        );
        if !mtp_path.exists() {
            return Err(format!("MTP / draft file not found: {}", mtp_path.display()));
        }
    }

    let stopped_prev = stop_tracked_backend();
    let probe_host = normalize_probe_host(&cfg.server_host);
    if stopped_prev {
        wait_for_port_release(probe_host, eff_profile.port, 1500);
    }
    if eff_profile.port > 0 && platform::is_port_open(probe_host, eff_profile.port) {
        return Err(format!(
            "Port {} is already in use by another process outside AI Control Center. Stop that server or change this profile's Direct Port.",
            eff_profile.port
        ));
    }

    let args = eff_profile.build_llama_args_with_dirs(cfg.model_dirs(), resolved_rpc.as_deref());
    let disable_pinned = eff_profile.should_disable_cuda_pinned();
    let mut headers = vec![format!("[ENGINE] {engine_kind} -> {}", exe.display())];
    if let Some(note) = &rpc_note {
        headers.push(note.clone());
    }
    let mut envs: Vec<(&str, &str)> = Vec::new();
    if disable_pinned {
        headers.push("[ENV] GGML_CUDA_NO_PINNED=1".to_string());
        envs.push(("GGML_CUDA_NO_PINNED", "1"));
    }
    headers.push(format!("[LAUNCH] {engine_exe} {}", args.join(" ")));

    let label = cfg
        .find_profile_with_group(&eff_profile.id)
        .map(|(g, _)| {
            format!(
                "{} -> {} [{}]",
                g.model_title,
                eff_profile.name,
                eff_profile.engine_badge_name()
            )
        })
        .unwrap_or_else(|| format!("{} [{}]", eff_profile.name, eff_profile.engine_badge_name()));

    spawn_monitored(
        &exe,
        Path::new(engine_dir),
        &args,
        &envs,
        cfg.use_external_cmd_windows,
        &headers,
        "ENGINE",
        TrackedSlot::Backend,
        TrackedMeta {
            label,
            routing_set_id: String::new(),
            routing_mode: String::new(),
            profile_id: eff_profile.id.clone(),
            rpc_endpoint: resolved_rpc.clone().unwrap_or_default(),
        },
        console,
        errors,
        notify,
    )?;

    Ok(LaunchOutcome {
        launched_profile_id: eff_profile.id.clone(),
        launched_profile_name: eff_profile.name.clone(),
        used_paired_fallback: used_twin,
        rpc_endpoint: resolved_rpc,
        rpc_note,
    })
}

pub fn launch_routing_set(
    cfg: &StackConfig,
    set: &RoutingSet,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<(), String> {
    launch_routing_set_with_initial(cfg, set, None, console, errors, notify)
}

pub fn launch_routing_set_with_initial(
    cfg: &StackConfig,
    set: &RoutingSet,
    initial_profile_id: Option<&str>,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<(), String> {
    launch_routing_set_detailed(cfg, set, initial_profile_id, None, console, errors, notify)
        .map(|_| ())
}

pub fn launch_routing_set_detailed(
    cfg: &StackConfig,
    set: &RoutingSet,
    initial_profile_id: Option<&str>,
    forced_rpc_online: Option<bool>,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<LaunchOutcome, String> {
    if set.profile_ids.is_empty() {
        return Err(format!(
            "Routing Set '{}' has no linked model profiles.",
            set.name
        ));
    }

    let mut linked: Vec<&ModelProfile> = Vec::new();
    for pid in &set.profile_ids {
        let Some(p) = cfg.find_profile(pid) else {
            return Err(format!("Linked profile '{pid}' no longer exists."));
        };
        linked.push(p);
    }

    let (rpc_reachable, active_rpc_ep, rpc_note) =
        resolve_set_rpc_for_launch(cfg, &linked, forced_rpc_online)?;

    let mut effective_linked: Vec<&ModelProfile> = Vec::with_capacity(linked.len());
    let mut any_paired_fallback = false;
    for p in &linked {
        let (eff_p, _, used_twin) = cfg.resolve_slot_profile(p, rpc_reachable);
        if used_twin {
            any_paired_fallback = true;
        }
        let model_path = Path::new(&cfg.models_dir).join(&eff_p.single.model_rel_path);
        if !model_path.exists() {
            return Err(format!(
                "Model file for '{}' not found: {}",
                eff_p.name,
                model_path.display()
            ));
        }
        if eff_p.single.use_mmproj && !eff_p.single.mmproj_rel_path.trim().is_empty() {
            let mm_path = crate::config::resolve_aux_gguf_path(
                cfg.effective_mmproj_dir(),
                &cfg.models_dir,
                &eff_p.single.mmproj_rel_path,
            );
            if !mm_path.exists() {
                return Err(format!(
                    "mmproj file for '{}' not found: {}",
                    eff_p.name,
                    mm_path.display()
                ));
            }
        }
        if eff_p.single.is_mtp_draft_enabled() && !eff_p.single.mtp_draft_model_rel.trim().is_empty() {
            let mtp_path = crate::config::resolve_aux_gguf_path(
                cfg.effective_mtp_dir(),
                &cfg.models_dir,
                &eff_p.single.mtp_draft_model_rel,
            );
            if !mtp_path.exists() {
                return Err(format!(
                    "MTP / draft file for '{}' not found: {}",
                    eff_p.name,
                    mtp_path.display()
                ));
            }
        }
        effective_linked.push(eff_p);
    }

    let stopped_prev = stop_tracked_backend();
    let probe_host = normalize_probe_host(&cfg.server_host);
    if stopped_prev {
        wait_for_port_release(probe_host, cfg.server_port, 1500);
    }
    if cfg.server_port > 0 && platform::is_port_open(probe_host, cfg.server_port) {
        return Err(format!(
            "API port {} is already in use by another process outside AI Control Center. Stop that server or change the API port in Setup.",
            cfg.server_port
        ));
    }

    let meta = TrackedMeta {
        label: format!("Routing Set: {} [{}]", set.name, set.mode),
        routing_set_id: set.id.clone(),
        routing_mode: set.mode.clone(),
        profile_id: String::new(),
        rpc_endpoint: active_rpc_ep.clone().unwrap_or_default(),
    };

    let eff_init_pid = set.effective_initial_pid(initial_profile_id);
    let eff_init_slot = eff_init_pid
        .and_then(|pid| linked.iter().copied().find(|p| p.id == pid))
        .unwrap_or(linked[0]);
    let (eff_init_prof, _, _) = cfg.resolve_slot_profile(eff_init_slot, rpc_reachable);

    if set.mode == "llama_ini" {
        if effective_linked
            .iter()
            .any(|p| p.effective_engine_kind() == "custom")
        {
            return Err("Native models.ini mode only supports llama.cpp profiles. Switch set mode to 'llama_swap' for custom / mixed engines.".to_string());
        }
        let engine_dir = eff_init_prof.effective_engine_dir(&cfg.llama_dir);
        let engine_exe = eff_init_prof.effective_engine_exe();
        let exe = Path::new(engine_dir).join(engine_exe);
        if !exe.exists() {
            return Err(format!(
                "Engine executable '{engine_exe}' not found at {}",
                exe.display()
            ));
        }
        let ini = cfg.build_routing_set_ini_with_options(set, rpc_reachable, initial_profile_id);
        fs::write(cfg.resolved_router_ini_path(), ini)
            .map_err(|e| format!("Failed writing models.ini: {e}"))?;

        let mut args = vec![
            "--models-preset".to_string(),
            cfg.resolved_router_ini_path(),
            "--models-max".to_string(),
            "1".to_string(),
        ];
        if set.no_models_autoload {
            args.push("--no-models-autoload".to_string());
        }
        args.extend([
            "--host".to_string(),
            cfg.server_host.trim().to_string(),
            "--port".to_string(),
            cfg.server_port.to_string(),
        ]);
        let disable_pinned = effective_linked
            .iter()
            .any(|p| p.should_disable_cuda_pinned());
        let mut envs: Vec<(&str, &str)> = Vec::new();
        if disable_pinned {
            envs.push(("GGML_CUDA_NO_PINNED", "1"));
        }
        let mut headers = vec![format!(
            "[ROUTING SET (models.ini)] {} ({} models | 1st: {})",
            set.name,
            linked.len(),
            eff_init_prof.swap_model_id()
        )];
        if let Some(note) = &rpc_note {
            headers.push(note.clone());
        }
        headers.push(format!("[LAUNCH] {engine_exe} {}", args.join(" ")));
        spawn_monitored(
            &exe,
            Path::new(engine_dir),
            &args,
            &envs,
            cfg.use_external_cmd_windows,
            &headers,
            "ENGINE",
            TrackedSlot::Backend,
            meta,
            console,
            errors,
            notify,
        )?;
        return Ok(LaunchOutcome {
            launched_profile_id: eff_init_prof.id.clone(),
            launched_profile_name: eff_init_prof.swap_model_id(),
            used_paired_fallback: any_paired_fallback,
            rpc_endpoint: active_rpc_ep,
            rpc_note,
        });
    }

    // Default: Multi-Engine Routing via llama-swap
    let swap_exe = Path::new(&cfg.llama_swap_exe);
    let swap_name = swap_exe
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("llama-swap");
    if !swap_exe.exists() {
        return Err(format!("{swap_name} not found at {}", swap_exe.display()));
    }
    for p in &linked {
        let (eff_p, resolved_rpc, _) = cfg.resolve_slot_profile(p, rpc_reachable);
        let (cmd_check, _) = eff_p.build_swap_cmd_and_env_with_dirs(
            cfg.model_dirs(),
            &cfg.llama_dir,
            &cfg.saved_engines,
            resolved_rpc.as_deref(),
        );
        if !cmd_check.contains("${PORT}") {
            return Err(format!(
                "Profile '{}' uses a custom engine with no launch flags. Set Custom Flags on the profile (or Default Args on the engine) including {{model}} and {{port}}/{{addr}} (e.g. serve --model {{model}} --ctx {{ctx}} --addr {{addr}}).",
                eff_p.name
            ));
        }
    }
    let yaml = cfg.build_routing_set_yaml_with_options(set, rpc_reachable, initial_profile_id);
    fs::write(cfg.resolved_llama_swap_yaml_path(), yaml)
        .map_err(|e| format!("Failed writing llama-swap.yaml: {e}"))?;

    let listen = format!("{}:{}", cfg.server_host.trim(), cfg.server_port);
    let args = vec![
        "-config".to_string(),
        cfg.resolved_llama_swap_yaml_path(),
        "-listen".to_string(),
        listen.clone(),
        "-watch-config".to_string(),
    ];
    let work_dir = swap_exe.parent().unwrap_or_else(|| Path::new("."));
    let mut headers = vec![format!(
        "[ROUTING SET (llama-swap)] {} ({} models on http://{}/v1 | preload: {})",
        set.name,
        linked.len(),
        listen,
        eff_init_prof.swap_model_id()
    )];
    if let Some(note) = &rpc_note {
        headers.push(note.clone());
    }
    for warn in cfg.detect_rpc_peer_collisions(set) {
        headers.push(format!("[WARN] {warn}"));
    }
    headers.push(format!("[LAUNCH] {swap_name} {}", args.join(" ")));
    spawn_monitored(
        swap_exe,
        work_dir,
        &args,
        &[],
        cfg.use_external_cmd_windows,
        &headers,
        "SWAP",
        TrackedSlot::Backend,
        meta,
        console,
        errors,
        notify,
    )?;

    Ok(LaunchOutcome {
        launched_profile_id: eff_init_prof.id.clone(),
        launched_profile_name: eff_init_prof.swap_model_id(),
        used_paired_fallback: any_paired_fallback,
        rpc_endpoint: active_rpc_ep,
        rpc_note,
    })
}

pub fn launch_open_webui(
    cfg: &StackConfig,
    console: SharedConsole,
    errors: SharedErrors,
    notify: UiNotifier,
) -> Result<(), String> {
    let fe_name = cfg.effective_frontend_name().to_string();
    let exe = cfg.effective_frontend_exe_path();
    let exe_name = cfg.effective_frontend_exe_name();
    if !exe.exists() {
        return Err(format!("{fe_name} executable not found at {}", exe.display()));
    }
    let work_dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| Path::new(&cfg.owu_scripts_dir).to_path_buf());
    let args = cfg.effective_frontend_args();

    let stopped_prev = stop_tracked_frontend();
    if stopped_prev {
        wait_for_port_release("127.0.0.1", cfg.owu_port, 1500);
    }
    if cfg.owu_port > 0 && platform::is_port_open("127.0.0.1", cfg.owu_port) {
        return Err(format!(
            "Frontend port {} is already in use by another process outside AI Control Center.",
            cfg.owu_port
        ));
    }

    let headers = vec![format!("[LAUNCH] {exe_name} {}", args.join(" "))];
    let envs = [("PYTHONUNBUFFERED", "1"), ("PYTHONIOENCODING", "utf-8")];

    spawn_monitored(
        &exe,
        &work_dir,
        &args,
        &envs,
        cfg.use_external_cmd_windows,
        &headers,
        "FE",
        TrackedSlot::Frontend,
        TrackedMeta {
            label: fe_name,
            ..Default::default()
        },
        console,
        errors,
        notify,
    )
}

pub fn launch_mcpo(cfg: &StackConfig) -> Result<(), String> {
    let mcpo_exe = platform::default_exe_name("mcpo");
    let exe = Path::new(&cfg.owu_scripts_dir).join(&mcpo_exe);
    if !exe.exists() {
        return Err(format!("{mcpo_exe} not found at {}", exe.display()));
    }

    let stopped_prev = stop_tracked_mcpo();
    if stopped_prev {
        wait_for_port_release("127.0.0.1", cfg.mcpo_port, 1500);
    }
    if cfg.mcpo_port > 0 && platform::is_port_open("127.0.0.1", cfg.mcpo_port) {
        return Err(format!(
            "mcpo port {} is already in use by another process outside AI Control Center.",
            cfg.mcpo_port
        ));
    }

    let mut cmd = Command::new(&exe);
    cmd.current_dir(&cfg.owu_scripts_dir).args([
        "--port",
        &cfg.mcpo_port.to_string(),
        "--server-type",
        "streamable-http",
        "--",
        cfg.mcpo_url.trim(),
    ]);
    platform::prepare_managed_command(&mut cmd);

    let child = cmd
        .new_console()
        .spawn()
        .map_err(|e| format!("Failed starting mcpo: {e}"))?;
    let pid = child.id();
    let start_id = platform::get_process_start_id(pid);
    record_tracked(
        TrackedSlot::Mcpo,
        TrackedProc {
            pid,
            exe_name: mcpo_exe,
            start_id,
            label: "mcpo".to_string(),
            routing_set_id: String::new(),
            routing_mode: String::new(),
            profile_id: String::new(),
            rpc_endpoint: String::new(),
        },
    );
    Ok(())
}

pub fn start_companion_service(svc: &crate::config::CompanionService) -> Result<(), String> {
    if svc.start_cmd.trim().is_empty() {
        return Err(format!("No start script configured for '{}'.", svc.name));
    }
    platform::run_script_background(&svc.start_cmd)
}

pub fn stop_companion_service(svc: &crate::config::CompanionService) -> Result<(), String> {
    if svc.stop_cmd.trim().is_empty() {
        return Err(format!("No stop script configured for '{}'.", svc.name));
    }
    platform::run_script_background(&svc.stop_cmd)
}

pub fn run_bat_file(bat_path: &str) -> Result<(), String> {
    platform::run_script_in_terminal(bat_path)
}

pub fn copy_to_clipboard(text: &str) -> bool {
    platform::copy_to_clipboard(text)
}

pub fn read_from_clipboard() -> Option<String> {
    platform::read_from_clipboard()
}

pub fn open_text_in_notepad(filename: &str, text: &str) {
    platform::open_text_in_editor(filename, text);
}

pub fn open_existing_file_in_notepad(file_path: &str) {
    platform::open_existing_file_in_editor(file_path);
}
