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
    if !cfg.profile_needs_rpc(profile) {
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
    let any_rpc = linked.iter().any(|p| cfg.profile_needs_rpc(p));
    if !any_rpc {
        return Ok((None, None, None));
    }

    let first_ep = linked
        .iter()
        .filter(|p| cfg.profile_needs_rpc(p))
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
        cfg.profile_needs_rpc(p)
            && cfg.effective_rpc_policy(&p.single) == ProfileRpcPolicy::Strict
    }) {
        return Err(format!(
            "[RPC Strict] Profile '{}' in Routing Set requires {ep_desc}, which is offline ({RPC_PROBE_TIMEOUT_MS}ms probe) - Routing Set launch blocked.",
            strict_prof.name
        ));
    }

    let mut paired_notes: Vec<String> = Vec::new();
    for p in linked {
        if cfg.profile_needs_rpc(p)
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
        let (schema, _) = cfg.resolve_profile_engine_schema_and_probe(eff_p);
        let _ = crate::config::run_launch_adapter(cfg, eff_p, schema, "${PORT}", true, true)?;
        let (cmd_check, _, _) =
            cfg.build_swap_cmd_and_env_for_profile(eff_p, resolved_rpc.as_deref());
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
    if slot == TrackedSlot::Backend {
        super::speed::reset_backend_speed();
    }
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

    let port_s = eff_profile.port.to_string();
    let (schema, _) = cfg.resolve_profile_engine_schema_and_probe(eff_profile);
    let adapted =
        crate::config::run_launch_adapter(cfg, eff_profile, schema, &port_s, false, true)?;

    let (exe, work_dir, args, adapter_envs, adapter_note) = if let Some(plan) = adapted {
        (plan.exe, plan.work_dir, plan.args, plan.envs, plan.note)
    } else {
        (
            Path::new(engine_dir).join(engine_exe),
            Path::new(engine_dir).to_path_buf(),
            cfg.build_profile_launch_args(eff_profile, &port_s, resolved_rpc.as_deref()),
            Vec::new(),
            None,
        )
    };

    if !exe.exists() {
        return Err(format!(
            "Engine executable '{}' not found at {}",
            exe.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(engine_exe),
            exe.display()
        ));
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

    let disable_pinned = eff_profile.should_disable_cuda_pinned();
    let mut headers = vec![format!("[ENGINE] {engine_kind} -> {}", exe.display())];
    if let Some(note) = &adapter_note {
        headers.push(note.clone());
    }
    if let Some(note) = &rpc_note {
        headers.push(note.clone());
    }
    let extra_env_owned = cfg.resolve_profile_env_vars(eff_profile);
    let mut envs: Vec<(&str, &str)> = Vec::new();
    if disable_pinned {
        headers.push("[ENV] GGML_CUDA_NO_PINNED=1".to_string());
        envs.push(("GGML_CUDA_NO_PINNED", "1"));
    }
    for (k, v) in &adapter_envs {
        headers.push(format!("[ENV] {k}={v}"));
        envs.push((k.as_str(), v.as_str()));
    }
    for (k, v) in &extra_env_owned {
        if !envs.iter().any(|(ek, _)| ek == k) {
            headers.push(format!("[ENV] {k}={v}"));
            envs.push((k.as_str(), v.as_str()));
        }
    }
    let launch_exe_name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(engine_exe);
    headers.push(format!("[LAUNCH] {launch_exe_name} {}", args.join(" ")));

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
        &work_dir,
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
    let mut adapter_notes: Vec<String> = Vec::new();
    for p in &linked {
        let (eff_p, resolved_rpc, _) = cfg.resolve_slot_profile(p, rpc_reachable);
        let (schema, _) = cfg.resolve_profile_engine_schema_and_probe(eff_p);
        if let Some(plan) =
            crate::config::run_launch_adapter(cfg, eff_p, schema, "${PORT}", true, true)?
            && let Some(note) = plan.note
        {
            adapter_notes.push(note);
        }
        let (cmd_check, _, _) =
            cfg.build_swap_cmd_and_env_for_profile(eff_p, resolved_rpc.as_deref());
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
    for note in adapter_notes {
        headers.push(note);
    }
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

// =========================================================================
// ENGINE BINARY FLAG & VERSION PROBER (--help / --version, NON-BLOCKING)
// =========================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineProbeOutcome {
    pub family_id: String,
    pub version_id: String,
    pub detected_version: String,
    pub probed_flags: Vec<String>,
    pub error: Option<String>,
}

static PROBE_IN_FLIGHT: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
    std::sync::OnceLock::new();
static PROBE_OUTCOMES: std::sync::OnceLock<std::sync::Mutex<Vec<EngineProbeOutcome>>> =
    std::sync::OnceLock::new();

pub fn parse_probed_cli_flags(help_text: &str) -> Vec<String> {
    let mut set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for line in help_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        for (tok_idx, raw_tok) in trimmed.split_whitespace().enumerate() {
            let cleaned = raw_tok
                .trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '[' | ']' | '(' | ')' | '|' | '"' | '\''));
            let flag = cleaned.split('=').next().unwrap_or("");
            if let Some(rest) = flag.strip_prefix("--") {
                if rest.len() >= 2
                    && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                    && rest
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    set.insert(flag.to_string());
                }
            } else if let Some(rest) = flag.strip_prefix('-')
                && tok_idx <= 2
                && !rest.is_empty()
                && rest.len() <= 6
                && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && rest.chars().all(|c| c.is_ascii_alphanumeric())
            {
                set.insert(flag.to_string());
            }
        }
    }
    set.into_iter().collect()
}

fn extract_json_str_val(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut rest = json;
    while let Some(pos) = rest.find(&needle) {
        rest = &rest[pos + needle.len()..];
        let after_ws = rest.trim_start();
        let Some(after_colon) = after_ws.strip_prefix(':') else {
            continue;
        };
        let after_colon = after_colon.trim_start();
        if let Some(quoted) = after_colon.strip_prefix('"')
            && let Some(end) = quoted.find('"')
        {
            let val = quoted[..end].trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn read_build_json_version(dir: &Path) -> Option<String> {
    for fname in ["BUILD.json", "build.json"] {
        let p = dir.join(fname);
        if let Ok(raw) = fs::read_to_string(&p) {
            let ver = extract_json_str_val(&raw, "version")
                .or_else(|| extract_json_str_val(&raw, "engine_version"));
            if let Some(v) = ver {
                let v_fmt = if v.starts_with('v') || v.starts_with('V') {
                    v
                } else {
                    format!("v{v}")
                };
                if let Some(cuda) = extract_json_str_val(&raw, "cuda") {
                    return Some(format!("{v_fmt} (CUDA {cuda})"));
                }
                if let Some(backend) = extract_json_str_val(&raw, "backend") {
                    return Some(format!("{v_fmt} ({backend})"));
                }
                return Some(v_fmt);
            }
        }
    }
    None
}

fn find_q4_lite_companion_version(engine_dir: &Path) -> Option<String> {
    let terminal = engine_dir.parent()?;
    let q4_eng_root = terminal.join("shapes").join("q4_lite").join("engine");
    let entries = fs::read_dir(&q4_eng_root).ok()?;
    let mut best: Option<String> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir()
            && let Some(v) = read_build_json_version(&p)
        {
            let short = v.split_whitespace().next().unwrap_or(&v).to_string();
            best = Some(short);
        }
    }
    best
}

fn detect_folder_version_tag(dir: &Path) -> Option<String> {
    let name = dir.file_name()?.to_string_lossy();
    let lower = name.to_ascii_lowercase();
    // llama-b12359-... -> b12359
    for part in lower.split(['-', '_', ' ']) {
        if let Some(rest) = part.strip_prefix('b')
            && rest.len() >= 4
            && rest.chars().all(|c| c.is_ascii_digit())
        {
            return Some(format!("b{rest}"));
        }
        if let Some(rest) = part.strip_prefix('v')
            && rest.contains('.')
            && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
        {
            return Some(format!("v{rest}"));
        }
    }
    None
}

pub fn detect_engine_version_from_files(exe_path: &Path) -> String {
    let Some(dir) = exe_path.parent() else {
        return String::new();
    };
    if let Some(v) = read_build_json_version(dir) {
        return v;
    }
    for vf in ["VERSION", "VERSION.txt", "version.txt"] {
        let vp = dir.join(vf);
        if let Ok(raw) = fs::read_to_string(&vp)
            && let Some(first) = raw.lines().map(str::trim).find(|l| !l.is_empty())
        {
            let mut s = first.to_string();
            if s.len() > 48 {
                s.truncate(45);
                s.push_str("...");
            }
            return s;
        }
    }
    if let Some(tag) = detect_folder_version_tag(dir) {
        return tag;
    }
    if let Some(par) = dir.parent()
        && let Some(tag) = detect_folder_version_tag(par)
    {
        return tag;
    }
    String::new()
}

static DISK_VER_CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
    std::sync::OnceLock::new();

pub fn clear_disk_version_cache() {
    if let Some(m) = DISK_VER_CACHE.get()
        && let Ok(mut g) = m.lock()
    {
        g.clear();
    }
}

/// Fast non-spawning version check (BUILD.json / VERSION / folder tag + Strata q4_lite companion).
pub fn quick_disk_engine_version(dir_path: &str, exe_name: &str, model_rel_path: &str) -> String {
    let dir_t = dir_path.trim();
    let exe_t = exe_name.trim();
    if dir_t.is_empty() && exe_t.is_empty() {
        return String::new();
    }
    let model_lc = model_rel_path.to_ascii_lowercase();
    let is_q4_model = model_lc.contains("qwen4") || model_lc.contains("trunk40");
    let cache_key = format!("{dir_t}|{exe_t}|{is_q4_model}");
    let cache = DISK_VER_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = cache.lock()
        && let Some(hit) = g.get(&cache_key)
    {
        return hit.clone();
    }

    let exe_path = if dir_t.is_empty() {
        std::path::PathBuf::from(exe_t)
    } else {
        Path::new(dir_t).join(exe_t)
    };
    let mut ver = if exe_path.exists() {
        detect_engine_version_from_files(&exe_path)
    } else {
        String::new()
    };
    if is_q4_model
        && exe_t.eq_ignore_ascii_case("strata.exe")
        && let Some(dir) = exe_path.parent()
        && let Some(q4v) = find_q4_lite_companion_version(dir)
    {
        if ver.is_empty() {
            ver = format!("q4_lite {q4v}");
        } else if !ver.contains("q4_lite") {
            ver = format!("{ver} · q4_lite {q4v}");
        }
    }
    if let Ok(mut g) = cache.lock() {
        g.insert(cache_key, ver.clone());
    }
    ver
}

/// Resolves the best display version string for any profile (probed version + disk fallback + q4_lite companion).
pub fn resolve_display_engine_version(
    probed_version: &str,
    dir_path: &str,
    exe_name: &str,
    model_rel_path: &str,
) -> String {
    let base = probed_version.trim();
    let disk = quick_disk_engine_version(dir_path, exe_name, model_rel_path);
    if base.is_empty() {
        return disk;
    }
    let model_lc = model_rel_path.to_ascii_lowercase();
    if (model_lc.contains("qwen4") || model_lc.contains("trunk40"))
        && exe_name.trim().eq_ignore_ascii_case("strata.exe")
        && !base.contains("q4_lite")
        && let Some(idx) = disk.find("q4_lite ")
    {
        return format!("{base} · {}", &disk[idx..]);
    }
    base.to_string()
}

pub fn parse_probed_version_line(version_text: &str) -> String {
    let mut fallback = String::new();
    for line in version_text.lines() {
        let t = crate::runtime::strip_ansi_codes(line);
        let t = t.trim();
        if t.is_empty() {
            continue;
        }
        let low = t.to_ascii_lowercase();
        // Skip GPU/backend init chatter & error/usage lines
        if low.starts_with("ggml_")
            || low.starts_with("device ")
            || low.starts_with("load_backend")
            || low.starts_with("register_backend")
            || low.starts_with("strata:")
            || low.starts_with("strata ")
            || low.starts_with("usage:")
            || low.starts_with("error")
            || low.starts_with("warning")
            || low.starts_with("unknown")
            || low.starts_with("unrecognized")
            || low.starts_with("built with")
        {
            continue;
        }
        // Prefer llama.cpp / ik_llama `version: 12359 (abcdef12)` line
        if let Some(rest) = low.strip_prefix("version:") {
            let trimmed_orig = t[t.len() - rest.len()..].trim();
            let first_tok = trimmed_orig.split_whitespace().next().unwrap_or("");
            let formatted = if !first_tok.is_empty() && first_tok.chars().all(|c| c.is_ascii_digit()) {
                format!("b{trimmed_orig}")
            } else {
                trimmed_orig.to_string()
            };
            let mut out = formatted;
            if out.len() > 64 {
                out.truncate(61);
                out.push_str("...");
            }
            return out;
        }
        if fallback.is_empty() && t.chars().any(|c| c.is_ascii_digit()) {
            let mut out = t.to_string();
            if out.len() > 64 {
                out.truncate(61);
                out.push_str("...");
            }
            fallback = out;
        }
    }
    fallback
}

fn collect_probe_dll_dirs(exe: &Path) -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let Some(exe_dir) = exe.parent() else {
        return dirs;
    };
    dirs.push(exe_dir.to_path_buf());
    if let Some(term_dir) = exe_dir.parent() {
        for sib in ["engine", "engine-poly"] {
            let cand = term_dir.join(sib);
            if cand.is_dir() && !dirs.contains(&cand) {
                dirs.push(cand);
            }
        }
        // Discover venv NVIDIA CUDA DLL folders (Strata / PolyStrata / Basalt)
        let mut roots = vec![term_dir.to_path_buf()];
        if let Some(p2) = term_dir.parent() {
            roots.push(p2.to_path_buf());
        }
        for root in roots {
            let nv_dir = root.join(".venv").join("Lib").join("site-packages").join("nvidia");
            if let Ok(entries) = fs::read_dir(&nv_dir) {
                for ent in entries.flatten() {
                    let bin_dir = ent.path().join("bin");
                    if bin_dir.is_dir() && !dirs.contains(&bin_dir) {
                        dirs.push(bin_dir);
                    }
                }
            }
        }
    }
    dirs
}

fn run_short_probe_cmd(exe: &Path, work_dir: Option<&Path>, args: &[&str], timeout_ms: u64) -> Result<String, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .no_window();
    if let Some(wd) = work_dir
        && wd.is_dir()
    {
        cmd.current_dir(wd);
    }
    let extra_dirs = collect_probe_dll_dirs(exe);
    if !extra_dirs.is_empty() {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let env_key = if cfg!(windows) { "PATH" } else { "LD_LIBRARY_PATH" };
        let existing = std::env::var(env_key).unwrap_or_default();
        let prefix = extra_dirs
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join(sep);
        let merged = if existing.is_empty() {
            prefix
        } else {
            format!("{prefix}{sep}{existing}")
        };
        cmd.env(env_key, merged);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn {}: {e}", exe.display()))?;

    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    let t_out = thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut p) = out_pipe {
            let _ = std::io::Read::read_to_string(&mut p, &mut buf);
        }
        buf
    });
    let t_err = thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut p) = err_pipe {
            let _ = std::io::Read::read_to_string(&mut p, &mut buf);
        }
        buf
    });

    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(35));
            }
            Err(_) => break,
        }
    }

    let mut combined = t_out.join().unwrap_or_default();
    let err_s = t_err.join().unwrap_or_default();
    if !err_s.is_empty() {
        combined.push('\n');
        combined.push_str(&err_s);
    }
    Ok(combined)
}

pub fn probe_engine_binary_sync(dir_path: &str, exe_name: &str) -> Result<(String, Vec<String>), String> {
    let exe_trim = exe_name.trim();
    if exe_trim.is_empty() {
        return Err("Engine executable name is empty.".to_string());
    }
    let dir_trim = dir_path.trim();
    let exe_path = if dir_trim.is_empty() {
        std::path::PathBuf::from(exe_trim)
    } else {
        Path::new(dir_trim).join(exe_trim)
    };
    if !exe_path.exists() {
        return Err(format!("Engine binary not found: {}", exe_path.display()));
    }
    let wd = exe_path.parent();

    let help_main = run_short_probe_cmd(&exe_path, wd, &["--help"], 4500)?;
    let mut flags = parse_probed_cli_flags(&help_main);

    // Subcommand-style CLIs (e.g., RustingStrata, Basalt) expose serving flags under `serve --help`
    let mentions_serve = help_main.contains("\n  serve ") || help_main.contains("serve       ");
    if (flags.len() < 8 || mentions_serve)
        && let Ok(help_serve) = run_short_probe_cmd(&exe_path, wd, &["serve", "--help"], 4500)
    {
        let mut merged: std::collections::BTreeSet<String> = flags.into_iter().collect();
        for f in parse_probed_cli_flags(&help_serve) {
            merged.insert(f);
        }
        flags = merged.into_iter().collect();
    }

    // Detect version: prefer BUILD.json for Strata/PolyStrata, else --version with disk/folder fallback
    let disk_ver = detect_engine_version_from_files(&exe_path);
    let cli_ver = run_short_probe_cmd(&exe_path, wd, &["--version"], 2500)
        .ok()
        .map(|s| parse_probed_version_line(&s))
        .unwrap_or_default();

    let exe_lc = exe_trim.to_ascii_lowercase();
    let ver_str = if exe_lc.starts_with("strata") && !disk_ver.is_empty() {
        disk_ver
    } else if !cli_ver.is_empty() {
        cli_ver
    } else {
        disk_ver
    };

    Ok((ver_str, flags))
}

pub fn is_engine_probe_in_flight(version_id: &str) -> bool {
    PROBE_IN_FLIGHT
        .get()
        .and_then(|m| m.lock().ok())
        .map(|s| s.contains(version_id))
        .unwrap_or(false)
}

pub fn drain_engine_probe_outcomes() -> Vec<EngineProbeOutcome> {
    if let Some(cell) = PROBE_OUTCOMES.get()
        && let Ok(mut q) = cell.lock()
    {
        std::mem::take(&mut *q)
    } else {
        Vec::new()
    }
}

pub fn trigger_engine_probe_async(
    family_id: String,
    version_id: String,
    dir_path: String,
    exe_name: String,
    notify: UiNotifier,
) {
    let inflight = PROBE_IN_FLIGHT.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    if let Ok(mut guard) = inflight.lock()
        && !guard.insert(version_id.clone())
    {
        return;
    }
    thread::spawn(move || {
        let outcome = match probe_engine_binary_sync(&dir_path, &exe_name) {
            Ok((ver, flags)) => EngineProbeOutcome {
                family_id,
                version_id: version_id.clone(),
                detected_version: ver,
                probed_flags: flags,
                error: None,
            },
            Err(e) => EngineProbeOutcome {
                family_id,
                version_id: version_id.clone(),
                detected_version: String::new(),
                probed_flags: Vec::new(),
                error: Some(e),
            },
        };
        if let Ok(mut guard) = PROBE_IN_FLIGHT
            .get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
            .lock()
        {
            guard.remove(&version_id);
        }
        if let Ok(mut q) = PROBE_OUTCOMES
            .get_or_init(|| std::sync::Mutex::new(Vec::new()))
            .lock()
        {
            q.push(outcome);
        }
        notify(UiNotifyTarget::Root);
    });
}