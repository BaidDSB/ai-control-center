//! MODULE: src/app/reduce_services.rs
//! OWNS: Reducer for Frontend, `mcpo`, Companion Services, Quick Scripts, Browser links & OpenCode sync.
//! DEPENDS_ON: app::{actions, state}, config, platform, runtime, workers
//! INVARIANTS: Companion Services & Quick Scripts fail gracefully into `error_logs` without panicking.
//! TESTS: tests/app_tests.rs

use super::actions::AppAction;
use super::state::AppState;
use crate::config::{
    remove_routing_set_from_opencode, resolve_opencode_config_path, sync_routing_set_to_opencode,
};
use crate::platform::{open_url, run_script_in_terminal};
use crate::runtime::{
    LaunchContext, TrackedSlot, launch_frontend, launch_mcpo, llama_swap_ui_url, start_companion,
    stop_companion, stop_slot,
};
use crate::workers::PipeStreamKind;

pub(super) fn handle_service_action(state: &mut AppState, action: AppAction) {
    match action {
        AppAction::ToggleFrontend => do_toggle_frontend(state),
        AppAction::ToggleMcpo => do_toggle_mcpo(state),
        AppAction::ToggleCompanion(idx) => do_toggle_companion(state, idx),
        AppAction::RunQuickScript(idx) => {
            if let Some(sc) = state.cfg.plus.quick_scripts.get(idx) {
                match run_script_in_terminal(&sc.path) {
                    Ok(()) => state.status_msg = format!("Launched script: {}", sc.label),
                    Err(e) => {
                        state.process.push_error(e.clone());
                        state.status_msg = e;
                    }
                }
            }
        }
        AppAction::OpenFrontendBrowser => open_url(&state.cfg.frontend.effective_url()),
        AppAction::OpenSwapUi => {
            open_url(&llama_swap_ui_url(
                &state.cfg.network.server_host,
                state.cfg.network.server_port,
            ));
        }
        AppAction::SyncOpenCode => do_sync_opencode(state, true),
        AppAction::UnsyncOpenCode => do_sync_opencode(state, false),
        _ => {}
    }
}

fn do_toggle_frontend(state: &mut AppState) {
    if state.procs.frontend {
        stop_slot(&state.config_dir, &mut state.running, TrackedSlot::Frontend);
        state.sync_worker_targets();
        state.telemetry.refresh_now();
        state.status_msg = format!("Stopped {}.", state.cfg.frontend.effective_name());
        return;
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
    match launch_frontend(&mut ctx) {
        Ok(()) => {
            state.sync_worker_targets();
            state.telemetry.refresh_now();
            state.status_msg = format!("Started {}.", state.cfg.frontend.effective_name());
        }
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = e;
        }
    }
}

fn do_toggle_mcpo(state: &mut AppState) {
    if state.procs.mcpo {
        stop_slot(&state.config_dir, &mut state.running, TrackedSlot::Mcpo);
        state.status_msg = "Stopped mcpo.".to_string();
    } else if let Err(e) = launch_mcpo(&state.config_dir, &state.cfg, &mut state.running) {
        state.process.push_error(e.clone());
        state.status_msg = e;
    } else {
        state.status_msg = "Started mcpo.".to_string();
    }
    state.sync_worker_targets();
    state.telemetry.refresh_now();
}

fn do_toggle_companion(state: &mut AppState, idx: usize) {
    let Some(svc) = state.cfg.plus.companion_services.get(idx).cloned() else {
        return;
    };
    let is_up = state.procs.companion_running.get(idx).copied().unwrap_or(false);
    let res = if is_up {
        stop_companion(&svc)
    } else {
        start_companion(&svc)
    };
    match res {
        Ok(()) => {
            state.status_msg = format!(
                "{} {}",
                if is_up { "Stopping" } else { "Starting" },
                svc.name
            );
            state.telemetry.refresh_now();
        }
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = e;
        }
    }
}

fn do_sync_opencode(state: &mut AppState, add: bool) {
    let Some(set) = state.selected_set().cloned() else {
        state.status_msg = "No Routing Set selected.".to_string();
        return;
    };
    let Some(path) = resolve_opencode_config_path(&state.cfg) else {
        state.status_msg = "Could not resolve OpenCode config path.".to_string();
        return;
    };
    if add {
        match sync_routing_set_to_opencode(&path, &state.cfg, &set) {
            Ok(key) => state.status_msg = format!("Synced '{key}' to {}", path.display()),
            Err(e) => {
                state.process.push_error(e.clone());
                state.status_msg = e;
            }
        }
    } else {
        match remove_routing_set_from_opencode(&path, &set) {
            Ok(true) => state.status_msg = format!("Removed '{}' from OpenCode.", set.name),
            Ok(false) => state.status_msg = format!("'{}' was not in OpenCode config.", set.name),
            Err(e) => {
                state.process.push_error(e.clone());
                state.status_msg = e;
            }
        }
    }
}