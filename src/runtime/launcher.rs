//! MODULE: src/runtime/launcher.rs
//! OWNS: Launching single profiles and Routing Sets (`llama-swap` / `models.ini`) plus live YAML sync.
//! DEPENDS_ON: config, plan, runtime::{rpc_worker, spawn, state_file}
//! INVARIANTS: Validates aux GGUFs, checks port free, and honors strict `llama_cpp`/`ik_llama` RPC gating.
//! TESTS: tests/workers_lan_tests.rs

use super::rpc_worker::probe_rpc_reachable;
use super::spawn::{LaunchContext, TrackedSlot, ensure_port_free, spawn_managed, stop_slot};
use super::state_file::{RunningState, TrackedProc};
use crate::config::{
    AppConfig, ModelProfile, ProfileRpcPolicy, RoutingMode, RoutingSet, resolve_aux_gguf_path,
};
use crate::plan::{
    PlanRequest, build_engine_plan, build_routing_set_ini, build_routing_set_yaml,
};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Summary returned to the app reducer after a successful backend launch.
#[derive(Debug, Clone, Default)]
pub struct LaunchOutcome {
    pub label: String,
    pub rpc_endpoint: Option<String>,
    pub used_paired_twin: bool,
    pub warnings: Vec<String>,
}

/// Validates enabled auxiliary `mmproj` and `MTP / Draft` files exist on disk before launch.
pub fn validate_profile_aux_files(cfg: &AppConfig, prof: &ModelProfile) -> Result<(), String> {
    let dirs = cfg.model_dirs();
    if prof.use_mmproj && !prof.mmproj_rel_path.trim().is_empty() {
        let p = resolve_aux_gguf_path(dirs.mmproj, dirs.models, &prof.mmproj_rel_path);
        if !p.is_file() {
            return Err(format!("mmproj file not found: {}", p.display()));
        }
    }
    if prof.use_mtp_draft && !prof.mtp_draft_rel_path.trim().is_empty() {
        let p = resolve_aux_gguf_path(dirs.mtp, dirs.models, &prof.mtp_draft_rel_path);
        if !p.is_file() {
            return Err(format!("MTP / Draft file not found: {}", p.display()));
        }
    }
    Ok(())
}

/// Launches a single `ModelProfile` directly on its configured host/port.
pub fn launch_single_profile(
    ctx: &mut LaunchContext<'_>,
    prof: &ModelProfile,
    forced_rpc: Option<bool>,
) -> Result<LaunchOutcome, String> {
    let rpc_ok = resolve_rpc_for_profile(ctx.cfg, prof, forced_rpc)?;
    let (eff, rpc_ep, used_twin) = ctx.cfg.resolve_slot_profile(prof, rpc_ok);
    validate_profile_aux_files(ctx.cfg, eff)?;

    let port_s = eff.port.to_string();
    let plan = build_engine_plan(ctx.cfg, eff, PlanRequest::direct_launch(&port_s, rpc_ok))?;
    if !plan.exe.is_file() {
        return Err(format!("Engine executable not found: {}", plan.exe.display()));
    }

    stop_slot(ctx.config_dir, ctx.state, TrackedSlot::Backend);
    let host = if eff.host.trim().is_empty() {
        &ctx.cfg.network.server_host
    } else {
        &eff.host
    };
    ensure_port_free(host, eff.port, "Backend")?;

    let label = eff.swap_model_id();
    (ctx.on_engine_line)(format!("[ACC] Launching {label} ({})", plan.exe.display()));
    let tracked = spawn_managed(
        &plan.exe,
        &plan.work_dir,
        &plan.args,
        &plan.envs,
        ctx.cfg.ui.use_external_consoles,
        &label,
        ctx.on_engine_line.clone(),
        TrackedProc {
            label: label.clone(),
            profile_id: eff.id.clone(),
            rpc_endpoint: rpc_ep.clone().unwrap_or_default(),
            ..TrackedProc::default()
        },
    )?;

    ctx.state.backend = tracked;
    let _ = ctx.state.save(ctx.config_dir);

    Ok(LaunchOutcome {
        label,
        rpc_endpoint: rpc_ep,
        used_paired_twin: used_twin,
        warnings: plan.note.into_iter().collect(),
    })
}

/// Launches a Routing Set (`llama-swap` or `models.ini`) with full pre-launch validation.
pub fn launch_routing_set(
    ctx: &mut LaunchContext<'_>,
    set: &RoutingSet,
    session_initial_pid: Option<&str>,
    forced_rpc: Option<bool>,
) -> Result<LaunchOutcome, String> {
    let init_pid = set
        .effective_initial_pid(session_initial_pid)
        .ok_or_else(|| format!("Routing Set '{}' has no linked profiles.", set.name))?;
    let init_prof = ctx
        .cfg
        .find_profile(init_pid)
        .ok_or_else(|| format!("Startup profile '{init_pid}' not found."))?;

    let rpc_ok = resolve_rpc_for_profile(ctx.cfg, init_prof, forced_rpc)?;
    let (eff_init, active_rpc, used_twin) = ctx.cfg.resolve_slot_profile(init_prof, rpc_ok);

    for pid in &set.profile_ids {
        if let Some(p) = ctx.cfg.find_profile(pid) {
            let (ep, _, _) = ctx.cfg.resolve_slot_profile(p, rpc_ok);
            validate_profile_aux_files(ctx.cfg, ep)?;
        }
    }

    let warnings = ctx.cfg.detect_rpc_peer_collisions(set);
    for w in &warnings {
        (ctx.on_engine_line)(format!("[WARN] {w}"));
    }

    stop_slot(ctx.config_dir, ctx.state, TrackedSlot::Backend);
    ensure_port_free(&ctx.cfg.network.server_host, ctx.cfg.network.server_port, "Router")?;

    let (exe, work_dir, args, envs) = match set.mode {
        RoutingMode::LlamaSwap => {
            let swap_exe = Path::new(ctx.cfg.paths.llama_swap_exe.trim()).to_path_buf();
            if !swap_exe.is_file() {
                return Err(format!("llama-swap executable not found: {}", swap_exe.display()));
            }
            let yaml =
                build_routing_set_yaml(ctx.cfg, set, rpc_ok, session_initial_pid, true)?;
            let yaml_path =
                AppConfig::resolve_config_relative(ctx.config_dir, &ctx.cfg.paths.llama_swap_yaml);
            fs::write(&yaml_path, yaml)
                .map_err(|e| format!("Failed writing {}: {e}", yaml_path.display()))?;
            let listen = format!("{}:{}", ctx.cfg.network.server_host, ctx.cfg.network.server_port);
            let wdir = swap_exe.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
            let a = vec![
                "-config".to_string(),
                yaml_path.to_string_lossy().into_owned(),
                "-listen".to_string(),
                listen,
                "-watch-config".to_string(),
            ];
            (swap_exe, wdir, a, Vec::new())
        }
        RoutingMode::LlamaIni => {
            let ini = build_routing_set_ini(ctx.cfg, set, rpc_ok, session_initial_pid)?;
            let ini_path =
                AppConfig::resolve_config_relative(ctx.config_dir, &ctx.cfg.paths.router_ini);
            fs::write(&ini_path, ini)
                .map_err(|e| format!("Failed writing {}: {e}", ini_path.display()))?;
            let plan = build_engine_plan(
                ctx.cfg,
                eff_init,
                PlanRequest::direct_launch(&ctx.cfg.network.server_port.to_string(), rpc_ok),
            )?;
            let a = vec![
                "--models-preset".to_string(),
                ini_path.to_string_lossy().into_owned(),
                "--models-max".to_string(),
                "1".to_string(),
                "--host".to_string(),
                ctx.cfg.network.server_host.clone(),
                "--port".to_string(),
                ctx.cfg.network.server_port.to_string(),
            ];
            (plan.exe, plan.work_dir, a, plan.envs)
        }
    };

    let label = format!("{} - {}", set.name, eff_init.swap_model_id());
    (ctx.on_engine_line)(format!("[ACC] Launching Routing Set: {label}"));
    let tracked = spawn_managed(
        &exe,
        &work_dir,
        &args,
        &envs,
        ctx.cfg.ui.use_external_consoles,
        &label,
        ctx.on_engine_line.clone(),
        TrackedProc {
            label: label.clone(),
            routing_set_id: set.id.clone(),
            routing_mode: set.mode.as_str().to_string(),
            profile_id: eff_init.id.clone(),
            rpc_endpoint: active_rpc.clone().unwrap_or_default(),
            ..TrackedProc::default()
        },
    )?;

    ctx.state.backend = tracked;
    let _ = ctx.state.save(ctx.config_dir);

    Ok(LaunchOutcome {
        label,
        rpc_endpoint: active_rpc,
        used_paired_twin: used_twin,
        warnings,
    })
}

/// Rewrites `llama-swap.yaml` on disk if a `llama-swap` Routing Set is currently live.
pub fn sync_live_llama_swap_yaml(
    config_dir: &Path,
    cfg: &AppConfig,
    state: &RunningState,
    session_overrides: &HashMap<String, String>,
) -> Result<bool, String> {
    let Some(b) = state.backend.as_ref() else {
        return Ok(false);
    };
    if b.routing_mode != RoutingMode::LlamaSwap.as_str() || b.routing_set_id.is_empty() {
        return Ok(false);
    }
    let Some(set) = cfg.routing_sets.iter().find(|s| s.id == b.routing_set_id) else {
        return Ok(false);
    };
    let forced_rpc = if b.rpc_endpoint.is_empty() {
        None
    } else {
        Some(true)
    };
    let init_ov = session_overrides.get(&set.id).map(String::as_str);
    let yaml = build_routing_set_yaml(cfg, set, forced_rpc, init_ov, false)?;
    let yaml_path = AppConfig::resolve_config_relative(config_dir, &cfg.paths.llama_swap_yaml);
    fs::write(&yaml_path, yaml)
        .map_err(|e| format!("Failed syncing {}: {e}", yaml_path.display()))?;
    Ok(true)
}

fn resolve_rpc_for_profile(
    cfg: &AppConfig,
    prof: &ModelProfile,
    forced_rpc: Option<bool>,
) -> Result<Option<bool>, String> {
    if !cfg.profile_needs_rpc(prof) {
        return Ok(None);
    }
    let Some(ep) = cfg.secondary.rpc_endpoint() else {
        return Ok(Some(false));
    };
    let ok = forced_rpc.unwrap_or_else(|| probe_rpc_reachable(&ep));
    if !ok && cfg.effective_rpc_policy(prof) == ProfileRpcPolicy::Strict {
        return Err(format!(
            "Strict RPC policy: Secondary RPC endpoint {ep} is unreachable."
        ));
    }
    Ok(Some(ok))
}