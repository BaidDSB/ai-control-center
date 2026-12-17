//! MODULE: src/app/reduce_launch.rs
//! OWNS: Reducer for Save, Schema Reload/Reset, Engine/Set Launches, Unload, Soft Unload & Stop All.
//! DEPENDS_ON: app::{actions, state}, config, runtime, schema, workers
//! INVARIANTS: Stop All closes both consoles; Auto-Wake/Standby applies strictly to llama_cpp/ik_llama RPC.
//! TESTS: tests/app_tests.rs

use super::actions::AppAction;
use super::state::AppState;
use crate::config::save_config;
use crate::runtime::{
    LaunchContext, TrackedSlot, launch_routing_set, launch_single_profile, soft_unload_llama_swap,
    stop_all_tracked, stop_slot, sync_live_llama_swap_yaml,
};
use crate::schema::{reload_schemas, reset_schemas_to_default};
use crate::workers::PipeStreamKind;

#[cfg(feature = "plus")]
use crate::config::{NodeRole, SecondaryMode};
#[cfg(feature = "plus")]
use crate::runtime::{fetch_secondary_status, post_secondary_rpc, probe_rpc_reachable};
#[cfg(feature = "plus")]
use crate::workers::LanCmd;

pub(super) fn handle_launch_action(state: &mut AppState, action: AppAction) {
    match action {
        AppAction::SaveConfig => save_and_sync(state),
        AppAction::ReloadSchemas => match reload_schemas(&state.config_dir) {
            Ok(n) => state.status_msg = format!("Reloaded engine_schemas.toml ({n} engines)."),
            Err(e) => {
                state.process.push_error(e.clone());
                state.status_msg = e;
            }
        },
        AppAction::ResetSchemas => match reset_schemas_to_default(&state.config_dir) {
            Ok(_) => {
                state.status_msg =
                    "Reset engine_schemas.toml to built-in defaults (backup saved).".to_string();
            }
            Err(e) => {
                state.process.push_error(e.clone());
                state.status_msg = e;
            }
        },
        AppAction::LaunchActiveSet => do_launch_active_set(state),
        AppAction::LaunchSelectedProfile => do_launch_selected_profile(state),
        AppAction::UnloadBackend => do_unload_backend(state),
        AppAction::SoftUnloadSwap => do_soft_unload_swap(state),
        AppAction::StopAll => {
            let had_rpc = backend_used_rpc(state) || secondary_is_in_rpc(state);
            stop_all_tracked(&state.config_dir, &state.cfg, &mut state.running);
            state.procs.backend = false;
            state.rpc_preload_grace_until = None;
            state.swap_running = None;
            state.show_engine_console = false;
            state.show_frontend_console = false;
            state.process.reset_backend_session();
            state.sync_worker_targets();
            maybe_auto_standby_secondary(state, had_rpc);
            state.telemetry.refresh_now();
            state.status_msg = "Stopped all tracked services and closed consoles.".to_string();
        }
        _ => {}
    }
}

fn save_and_sync(state: &mut AppState) {
    if let Err(e) = save_config(&state.config_dir, &state.cfg) {
        state.process.push_error(e.clone());
        state.status_msg = e;
        return;
    }
    state.saved_cfg = state.cfg.clone();
    state.ensure_secondary_server_lifecycle();
    state.sync_worker_targets();

    match sync_live_llama_swap_yaml(
        &state.config_dir,
        &state.cfg,
        &state.running,
        &state.session_initial_pid,
    ) {
        Ok(true) => state.status_msg = "Saved config.toml (Synced live llama-swap.yaml)".to_string(),
        Ok(false) => state.status_msg = "Saved config.toml".to_string(),
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = format!("Saved config.toml (live YAML sync failed: {e})");
        }
    }
}

fn do_launch_active_set(state: &mut AppState) {
    let Some(set) = state.selected_set().cloned() else {
        state.status_msg = "No Routing Set selected.".to_string();
        return;
    };
    let init_ov = state.session_initial_pid.get(&set.id).cloned();
    if let Some(init_pid) = set.effective_initial_pid(init_ov.as_deref())
        && let Some(init_prof) = state.cfg.find_profile(init_pid).cloned()
    {
        maybe_auto_wake_secondary(state, &init_prof);
    }

    let eng_sink = state.process.sink_for(PipeStreamKind::Engine);
    let fe_sink = state.process.sink_for(PipeStreamKind::Frontend);
    let mut ctx = LaunchContext {
        config_dir: &state.config_dir,
        cfg: &state.cfg,
        state: &mut state.running,
        on_engine_line: eng_sink,
        on_frontend_line: fe_sink,
    };

    match launch_routing_set(&mut ctx, &set, init_ov.as_deref(), None) {
        Ok(out) => {
            state.procs.backend = true;
            state.process.reset_backend_session();
            if out.rpc_endpoint.is_some() {
                state.rpc_online = Some(true);
                state.start_rpc_preload_grace();
            } else {
                if out.used_paired_twin {
                    state.rpc_online = Some(false);
                }
                state.rpc_preload_grace_until = None;
            }
            state.sync_worker_targets();
            state.telemetry.refresh_now();
            state.status_msg = format!("Launched {}", out.label);
        }
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = e;
        }
    }
}

fn do_launch_selected_profile(state: &mut AppState) {
    let Some(prof) = state.selected_profile().cloned() else {
        state.status_msg = "No Model Profile selected.".to_string();
        return;
    };
    maybe_auto_wake_secondary(state, &prof);

    let eng_sink = state.process.sink_for(PipeStreamKind::Engine);
    let fe_sink = state.process.sink_for(PipeStreamKind::Frontend);
    let mut ctx = LaunchContext {
        config_dir: &state.config_dir,
        cfg: &state.cfg,
        state: &mut state.running,
        on_engine_line: eng_sink,
        on_frontend_line: fe_sink,
    };

    match launch_single_profile(&mut ctx, &prof, None) {
        Ok(out) => {
            state.procs.backend = true;
            state.process.reset_backend_session();
            if out.rpc_endpoint.is_some() {
                state.rpc_online = Some(true);
                state.start_rpc_preload_grace();
            } else {
                if out.used_paired_twin {
                    state.rpc_online = Some(false);
                }
                state.rpc_preload_grace_until = None;
            }
            state.sync_worker_targets();
            state.telemetry.refresh_now();
            state.status_msg = format!("Launched {}", out.label);
        }
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = e;
        }
    }
}

fn do_unload_backend(state: &mut AppState) {
    let had_rpc = backend_used_rpc(state) || secondary_is_in_rpc(state);
    stop_slot(&state.config_dir, &mut state.running, TrackedSlot::Backend);
    state.procs.backend = false;
    state.rpc_preload_grace_until = None;
    state.swap_running = None;
    state.process.reset_backend_session();
    state.sync_worker_targets();
    maybe_auto_standby_secondary(state, had_rpc);
    state.telemetry.refresh_now();
    state.status_msg = "Unloaded backend and freed VRAM.".to_string();
}

fn do_soft_unload_swap(state: &mut AppState) {
    let had_rpc = backend_used_rpc(state) || secondary_is_in_rpc(state);
    match soft_unload_llama_swap(&state.cfg.network.server_host, state.cfg.network.server_port) {
        Ok(msg) => {
            state.rpc_preload_grace_until = None;
            state.swap_running = Some(Vec::new());
            state.process.reset_backend_session();
            state.sync_worker_targets();
            maybe_auto_standby_secondary(state, had_rpc);
            state.telemetry.refresh_now();
            state.status_msg = msg;
        }
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = e;
        }
    }
}

fn backend_used_rpc(state: &AppState) -> bool {
    state
        .running
        .backend
        .as_ref()
        .is_some_and(|b| !b.rpc_endpoint.is_empty())
}

#[cfg(feature = "plus")]
fn secondary_is_in_rpc(state: &AppState) -> bool {
    state
        .remote_status
        .as_ref()
        .is_some_and(|st| st.mode == SecondaryMode::Rpc)
}

#[cfg(not(feature = "plus"))]
fn secondary_is_in_rpc(_state: &AppState) -> bool {
    false
}

#[cfg(feature = "plus")]
fn maybe_auto_wake_secondary(state: &mut AppState, prof: &crate::config::ModelProfile) {
    if !state.cfg.profile_needs_rpc(prof)
        || state.cfg.secondary.role != NodeRole::Primary
        || !state.remote_online
    {
        return;
    }
    let want_backend = state.cfg.rpc_backend_for_profile(prof);
    let rpc_ep = state.cfg.secondary.rpc_endpoint();
    let already_ready = state
        .remote_status
        .as_ref()
        .is_some_and(|st| st.mode == SecondaryMode::Rpc && st.rpc_backend == want_backend);

    if !already_ready && post_secondary_rpc(&state.cfg.secondary, want_backend).is_err() {
        return;
    }

    let max_polls = if already_ready { 20 } else { 50 };
    for _ in 0..max_polls {
        let mode_ok = already_ready
            || fetch_secondary_status(&state.cfg.secondary)
                .ok()
                .map(|st| {
                    let ok = st.mode == SecondaryMode::Rpc && st.rpc_backend == want_backend;
                    state.remote_status = Some(st);
                    ok
                })
                .unwrap_or(false);
        if mode_ok && rpc_ep.as_deref().is_none_or(probe_rpc_reachable) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

#[cfg(not(feature = "plus"))]
fn maybe_auto_wake_secondary(_state: &mut AppState, _prof: &crate::config::ModelProfile) {}

#[cfg(feature = "plus")]
fn maybe_auto_standby_secondary(state: &mut AppState, had_rpc: bool) {
    if had_rpc && state.cfg.secondary.role == NodeRole::Primary && state.remote_online {
        state.lan.send(LanCmd::SetStandby);
    }
}

#[cfg(not(feature = "plus"))]
fn maybe_auto_standby_secondary(_state: &mut AppState, _had_rpc: bool) {}