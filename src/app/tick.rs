//! MODULE: src/app/tick.rs
//! OWNS: Per-frame non-blocking `tick_workers` pump, idle TTL unload, and event-driven RPC failover.
//! DEPENDS_ON: app::{reduce_lan, state}, config, runtime, workers
//! INVARIANTS: Non-blocking `try_recv` only; event-driven RPC failover never polls `ggml-rpc-server` periodically.
//! TESTS: tests/app_tests.rs

use super::state::AppState;
use crate::config::{ProfileRpcPolicy, RoutingMode};
use crate::runtime::{
    LaunchContext, TrackedSlot, launch_routing_set, launch_single_profile, probe_rpc_reachable,
    stop_slot,
};
use crate::workers::{PipeStreamKind, ProbeEvent, ProcessEvent};

/// Non-blocking per-frame worker pump draining all 4 `mpsc` channels into `AppState`.
pub fn tick_workers(state: &mut AppState) {
    // 1. Telemetry worker
    if let Some(snap) = state.telemetry.drain_latest() {
        let prev_backend_up = state.procs.backend;
        let prev_lock = state.should_lock_secondary_rpc();
        let prev_rpc_ep = state
            .running
            .backend
            .as_ref()
            .map(|b| b.rpc_endpoint.clone())
            .unwrap_or_default();

        state.gpu = snap.gpu;
        state.procs = snap.procs;
        state.swap_running = snap.swap_running;
        if let Some((pp, tg, busy)) = snap.slots_speed {
            state.process.ingest_slots_speed(pp, tg, busy);
        }
        state.running = snap.pruned_state;

        if state.should_lock_secondary_rpc() != prev_lock {
            state.sync_lan_target();
        }

        let shd_ratio = if state.gpu.shared_total_mib > 0 {
            (state.gpu.shared_used_mib as f32 / state.gpu.shared_total_mib as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        state.push_telemetry_sample(state.gpu.usage_ratio() as f32, shd_ratio);

        // Unexpected RPC backend exit triggers event-driven failover check
        if prev_backend_up && !state.procs.backend && !prev_rpc_ep.is_empty() {
            handle_rpc_disconnect(state, &prev_rpc_ep);
        }

        // Direct single-profile global auto-unload timer
        let is_direct = state
            .running
            .backend
            .as_ref()
            .is_some_and(|b| b.routing_mode != RoutingMode::LlamaSwap.as_str());
        let ttl = state.cfg.ui.effective_auto_unload_seconds();
        if state.procs.backend && is_direct && state.process.direct_idle_expired(ttl) {
            stop_slot(&state.config_dir, &mut state.running, TrackedSlot::Backend);
            state.process.reset_backend_session();
            state.sync_worker_targets();
            state.status_msg = "Auto-unloaded idle direct backend.".to_string();
        }
    }

    // 2. Process supervisor (console lines, live PP/TG, errors, RPC disconnect lines)
    let proc_events = state.process.drain_lines();
    for ev in proc_events {
        if let ProcessEvent::RpcDisconnectDetected(_) = ev
            && let Some(ep) = state
                .running
                .backend
                .as_ref()
                .map(|b| b.rpc_endpoint.clone())
                .filter(|s| !s.is_empty())
        {
            handle_rpc_disconnect(state, &ep);
        }
    }

    // 3. Probe worker (GGUF capabilities, model scans, engine --help, one-shot RPC)
    for ev in state.probe.drain_events() {
        match ev {
            ProbeEvent::GgufProbed { key, info, caps } => {
                state.gguf_pending.remove(&key);
                state.gguf_cache.insert(key, (info, caps));
            }
            ProbeEvent::ModelsScanned { tag, files } => match tag.as_str() {
                "mmproj" => state.scanned_mmproj = files,
                "mtp" => state.scanned_mtp = files,
                other => {
                    state.scanned_models.insert(other.to_string(), files);
                }
            },
            ProbeEvent::EngineProbed {
                family_id,
                version_id,
                result,
            } => match result {
                Ok(probed) => {
                    if let Some(fam) = state.cfg.engines.iter_mut().find(|f| f.id == family_id)
                        && let Some(ver) = fam.versions.iter_mut().find(|v| v.id == version_id)
                    {
                        ver.probed_version = probed.version_line;
                        ver.probed_flags = probed.flags;
                        state.status_msg = format!(
                            "Probed {} ({} flags).",
                            ver.label,
                            ver.probed_flags.len()
                        );
                    }
                }
                Err(e) => {
                    state.process.push_error(e.clone());
                    state.status_msg = e;
                }
            },
            ProbeEvent::RpcReachable { endpoint, online } => {
                state.rpc_online = Some(online);
                state.status_msg = format!(
                    "RPC {endpoint}: {}",
                    if online { "Online" } else { "Offline" }
                );
            }
        }
    }

    // 4. Plus LAN worker & Secondary server
    #[cfg(feature = "plus")]
    super::reduce_lan::tick_plus_lan(state);
}

/// Confirms a real RPC disconnect once and enforces `Strict`, `Auto`, or `PairedFallback`.
pub(super) fn handle_rpc_disconnect(state: &mut AppState, endpoint: &str) {
    if probe_rpc_reachable(endpoint) {
        return;
    }
    state.rpc_online = Some(false);
    let Some(active) = state.running.backend.clone() else {
        return;
    };
    let Some(prof) = state.cfg.find_profile(&active.profile_id).cloned() else {
        return;
    };
    if state.cfg.effective_rpc_policy(&prof) == ProfileRpcPolicy::Strict {
        stop_slot(&state.config_dir, &mut state.running, TrackedSlot::Backend);
        state.rpc_preload_grace_until = None;
        state.sync_worker_targets();
        let msg = format!("Strict RPC disconnect ({endpoint}) - backend stopped.");
        state.process.push_error(msg.clone());
        state.status_msg = msg;
        return;
    }

    let eng_sink = state.process.sink_for(PipeStreamKind::Engine);
    let fe_sink = state.process.sink_for(PipeStreamKind::Frontend);
    let res = if !active.routing_set_id.is_empty()
        && let Some(set) = state
            .cfg
            .routing_sets
            .iter()
            .find(|s| s.id == active.routing_set_id)
            .cloned()
    {
        let init_ov = state.session_initial_pid.get(&set.id).cloned();
        let mut ctx = LaunchContext {
            config_dir: &state.config_dir,
            cfg: &state.cfg,
            state: &mut state.running,
            on_engine_line: eng_sink,
            on_frontend_line: fe_sink,
        };
        launch_routing_set(&mut ctx, &set, init_ov.as_deref(), Some(false))
    } else {
        let mut ctx = LaunchContext {
            config_dir: &state.config_dir,
            cfg: &state.cfg,
            state: &mut state.running,
            on_engine_line: eng_sink,
            on_frontend_line: fe_sink,
        };
        launch_single_profile(&mut ctx, &prof, Some(false))
    };

    state.rpc_preload_grace_until = None;
    state.sync_worker_targets();
    match res {
        Ok(out) => {
            state.status_msg = format!("RPC disconnected - failed over locally to {}", out.label);
        }
        Err(e) => {
            state.process.push_error(e.clone());
            state.status_msg = e;
        }
    }
}