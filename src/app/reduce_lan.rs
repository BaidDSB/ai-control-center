//! MODULE: src/app/reduce_lan.rs
//! OWNS: Plus LAN action reducer, Primary `LanWorker` event drain, and Secondary command executor.
//! DEPENDS_ON: app::{actions, state, tick}, config, runtime, workers
//! INVARIANTS: Secondary executes local & remote mode switches via one path; publishes `llm_vram_mib` always and `PP/TG` strictly in Peer mode.
//! TESTS: tests/app_tests.rs

use super::actions::AppAction;
use super::state::AppState;

#[cfg(feature = "plus")]
use super::tick::handle_rpc_disconnect;
#[cfg(feature = "plus")]
use crate::config::{NodeRole, SecondaryMode};
#[cfg(feature = "plus")]
use crate::runtime::{
    LaunchContext, NodeControlAction, NodeStatusPayload, launch_routing_set, launch_rpc_server,
    stop_secondary_worker, trigger_peer_upstream_load,
};
#[cfg(feature = "plus")]
use crate::workers::{LanCmd, LanEvent, PipeStreamKind};

pub(super) fn handle_lan_action(state: &mut AppState, action: AppAction) {
    #[cfg(feature = "plus")]
    {
        if state.cfg.secondary.role == NodeRole::Secondary {
            let locked = state
                .secondary_server
                .as_ref()
                .is_some_and(|s| s.is_rpc_locked());
            match action {
                AppAction::LanSetStandby => {
                    if locked {
                        state.status_msg =
                            "Secondary is RPC-locked by Primary (use Force Unlock in Edit Mode)."
                                .to_string();
                    } else {
                        execute_secondary_action(state, NodeControlAction::SetStandby);
                    }
                }
                AppAction::LanSetPeer(model) => {
                    if locked {
                        state.status_msg =
                            "Secondary is RPC-locked by Primary (use Force Unlock in Edit Mode)."
                                .to_string();
                    } else {
                        execute_secondary_action(state, NodeControlAction::SetPeer { model });
                    }
                }
                AppAction::LanSetRpc(backend) => {
                    if locked
                        && state.procs.rpc_server
                        && state.cfg.secondary.active_rpc_backend != backend
                    {
                        state.status_msg =
                            "Secondary is RPC-locked by Primary (use Force Unlock in Edit Mode)."
                                .to_string();
                    } else {
                        execute_secondary_action(
                            state,
                            NodeControlAction::SetRpc {
                                backend: Some(backend),
                            },
                        );
                    }
                }
                AppAction::LanPeerLoad(model) => {
                    execute_secondary_action(state, NodeControlAction::PeerLoad { model });
                }
                AppAction::LanForceUnlock => {
                    if let Some(srv) = &state.secondary_server {
                        srv.force_unlock();
                        state.status_msg = "Forced Secondary RPC lock release.".to_string();
                    }
                }
                _ => {}
            }
            return;
        }

        match action {
            AppAction::LanSetStandby => state.lan.send(LanCmd::SetStandby),
            AppAction::LanSetPeer(model) => state.lan.send(LanCmd::SetPeer { model }),
            AppAction::LanSetRpc(backend) => state.lan.send(LanCmd::SetRpc { backend }),
            AppAction::LanPeerLoad(model) => state.lan.send(LanCmd::PeerLoad { model }),
            AppAction::LanTestDualPort => {
                state.dual_port_summary = "Testing Control + RPC ports...".to_string();
                state.lan.send(LanCmd::TestDualPort);
            }
            AppAction::LanForceUnlock => {
                if let Some(srv) = &state.secondary_server {
                    srv.force_unlock();
                    state.status_msg = "Forced Secondary RPC lock release.".to_string();
                }
            }
            _ => {}
        }
    }
    #[cfg(not(feature = "plus"))]
    {
        let _ = action;
        state.status_msg = "LAN orchestration requires AI Control Center Plus.".to_string();
    }
}

#[cfg(feature = "plus")]
fn execute_secondary_action(state: &mut AppState, act: NodeControlAction) {
    match act {
        NodeControlAction::SetStandby => {
            stop_secondary_worker(&state.config_dir, &mut state.running);
            state.procs.backend = false;
            state.procs.rpc_server = false;
            state.sync_worker_targets();
            state.status_msg = "Secondary switched to Standby.".to_string();
        }
        NodeControlAction::SetPeer { model } => {
            stop_secondary_worker(&state.config_dir, &mut state.running);
            state.procs.rpc_server = false;
            if let Some(set) = state.selected_set().cloned() {
                let mut peer_cfg = state.cfg.clone();
                let bind = state.cfg.secondary.bind_ip.trim();
                peer_cfg.network.server_host = if bind.is_empty() {
                    "0.0.0.0".to_string()
                } else {
                    bind.to_string()
                };
                if state.cfg.secondary.peer_port > 0 {
                    peer_cfg.network.server_port = state.cfg.secondary.peer_port;
                }
                let peer_port = peer_cfg.network.server_port;
                let eng_sink = state.process.sink_for(PipeStreamKind::Engine);
                let fe_sink = state.process.sink_for(PipeStreamKind::Frontend);
                let mut ctx = LaunchContext {
                    config_dir: &state.config_dir,
                    cfg: &peer_cfg,
                    state: &mut state.running,
                    on_engine_line: eng_sink,
                    on_frontend_line: fe_sink,
                };
                match launch_routing_set(&mut ctx, &set, None, Some(false)) {
                    Ok(_) => {
                        state.procs.backend = true;
                        if let Some(m) = model {
                            let _ = trigger_peer_upstream_load("127.0.0.1", peer_port, &m);
                        }
                        state.status_msg = format!("Secondary Peer active (:{peer_port}).");
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        state.process.push_error(msg.clone());
                        state.status_msg = msg;
                    }
                }
                state.sync_worker_targets();
            } else {
                state.status_msg = "No Routing Set available for Secondary Peer mode.".to_string();
            }
        }
        NodeControlAction::SetRpc { backend } => {
            let kind = backend.unwrap_or(state.cfg.secondary.active_rpc_backend);
            state.cfg.secondary.active_rpc_backend = kind;
            match launch_rpc_server(
                &state.config_dir,
                &state.cfg.secondary,
                kind,
                &mut state.running,
            ) {
                Ok(_) => {
                    state.procs.backend = false;
                    state.procs.rpc_server = true;
                    state.sync_worker_targets();
                    state.status_msg = format!("Secondary RPC active ({}).", kind.short_label());
                }
                Err(e) => {
                    state.process.push_error(e.clone());
                    state.status_msg = e;
                }
            }
        }
        NodeControlAction::PeerLoad { model } => {
            let p = if state.cfg.secondary.peer_port > 0 {
                state.cfg.secondary.peer_port
            } else {
                state.cfg.network.server_port
            };
            let _ = trigger_peer_upstream_load("127.0.0.1", p, &model);
        }
    }
}

#[cfg(feature = "plus")]
pub(super) fn tick_plus_lan(state: &mut AppState) {
    // Primary side: drain LanWorker events
    for ev in state.lan.drain_events() {
        match ev {
            LanEvent::StatusUpdated {
                online,
                payload,
                consecutive_misses,
            } => {
                state.remote_online = online;
                if let Some(st) = &payload
                    && st.mode == SecondaryMode::Rpc
                {
                    state.lan_saw_remote_rpc = true;
                    state.rpc_online = Some(true);
                }
                state.remote_status = payload;
                if consecutive_misses >= 2
                    && state.lan_saw_remote_rpc
                    && let Some(ep) = state
                        .running
                        .backend
                        .as_ref()
                        .map(|b| b.rpc_endpoint.clone())
                        .filter(|s| !s.is_empty())
                {
                    state.lan_saw_remote_rpc = false;
                    handle_rpc_disconnect(state, &ep);
                }
            }
            LanEvent::CommandFinished { ok, message } => {
                if !ok {
                    state.process.push_error(message.clone());
                }
                state.status_msg = message;
            }
            LanEvent::DualPortTested(diag) => {
                state.dual_port_summary = diag.summary.clone();
                state.status_msg = diag.summary;
            }
        }
    }

    // Secondary side: execute queued Primary commands & refresh published /status
    if state.cfg.secondary.role != NodeRole::Secondary {
        return;
    }
    let actions = state
        .secondary_server
        .as_ref()
        .map(|s| s.drain_actions())
        .unwrap_or_default();

    for act in actions {
        execute_secondary_action(state, act);
    }

    if let Some(srv) = &state.secondary_server {
        let mode = if state.procs.rpc_server {
            SecondaryMode::Rpc
        } else if state.procs.backend {
            SecondaryMode::Peer
        } else {
            SecondaryMode::Standby
        };
        let speed = state.process.current_speed();
        let (pp_tps, tg_tps) = if mode == SecondaryMode::Peer {
            (speed.pp_tps, speed.tg_tps)
        } else {
            (None, None)
        };
        let loaded_alias = state
            .swap_running
            .as_ref()
            .and_then(|v| v.first())
            .map(|m| m.model.clone())
            .unwrap_or_default();
        let available_aliases = state
            .selected_set()
            .map(|s| {
                s.profile_ids
                    .iter()
                    .filter_map(|pid| state.cfg.find_profile(pid).map(|p| p.swap_model_id()))
                    .collect()
            })
            .unwrap_or_default();

        srv.update_status(NodeStatusPayload {
            mode,
            vram_used_mib: state.gpu.pooled_used_mib(),
            vram_total_mib: state.gpu.pooled_total_mib(),
            llm_vram_mib: state.gpu.llm_vram_mib,
            shared_used_mib: state.gpu.shared_used_mib,
            shared_total_mib: state.gpu.shared_total_mib,
            gpu_name: state.gpu.name.clone(),
            loaded_model_alias: loaded_alias,
            available_aliases,
            rpc_locked: srv.is_rpc_locked(),
            peer_port: state.cfg.secondary.peer_port,
            rpc_port: state.cfg.secondary.rpc_port,
            rpc_backend: state.cfg.secondary.active_rpc_backend,
            available_rpc_backends: state.cfg.secondary.available_rpc_backends(),
            pp_tps,
            tg_tps,
        });
    }
}