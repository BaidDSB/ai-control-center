//! MODULE: src/workers/lan.rs
//! OWNS: Worker 4 (`LanWorker`, Plus) polling Secondary `/status`, renewing RPC leases, and sending commands.
//! DEPENDS_ON: config::{NodeRole, SecondaryNodeConfig}, runtime::node_client, workers::types
//! INVARIANTS: Polls ONLY `control_port` (`11450`), NEVER `rpc_port` (`50052`); idles cleanly when Standalone.
//! TESTS: tests/workers_lan_tests.rs

use super::types::{LanCmd, LanEvent, WakeFn};
use crate::config::{NodeRole, SecondaryNodeConfig};
use crate::runtime::{
    fetch_secondary_status, post_secondary_peer, post_secondary_peer_load, post_secondary_rpc,
    post_secondary_rpc_lock, post_secondary_standby, test_dual_port_diag,
};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const LAN_POLL_MS: u64 = 2500;

/// Background `mpsc` worker handling all Primary -> Secondary HTTP control traffic (`Plus`).
pub struct LanWorker {
    cmd_tx: Sender<LanCmd>,
    evt_rx: Receiver<LanEvent>,
    handle: Option<JoinHandle<()>>,
}

impl LanWorker {
    pub fn spawn(initial: SecondaryNodeConfig, wake: Option<WakeFn>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<LanCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<LanEvent>();

        let handle = thread::spawn(move || {
            let mut sec = initial;
            let mut lock_rpc = false;
            let mut misses = 0u32;

            loop {
                match cmd_rx.recv_timeout(Duration::from_millis(LAN_POLL_MS)) {
                    Ok(LanCmd::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(LanCmd::UpdateConfig {
                        secondary,
                        lock_rpc: next_lock,
                    }) => {
                        let was_locked = lock_rpc;
                        sec = *secondary;
                        lock_rpc = next_lock;
                        if is_primary_ready(&sec) {
                            if !was_locked && lock_rpc {
                                let _ = post_secondary_rpc_lock(&sec, true, 15);
                                poll_and_emit(&sec, lock_rpc, &mut misses, &evt_tx, &wake);
                            } else if was_locked && !lock_rpc {
                                let _ = post_secondary_rpc_lock(&sec, false, 15);
                            }
                        }
                    }
                    Ok(LanCmd::SetStandby) => {
                        let res = post_secondary_standby(&sec);
                        emit_cmd_result(&evt_tx, &wake, res, "Secondary switched to Standby");
                        poll_and_emit(&sec, lock_rpc, &mut misses, &evt_tx, &wake);
                    }
                    Ok(LanCmd::SetPeer { model }) => {
                        let res = post_secondary_peer(&sec, model.as_deref());
                        emit_cmd_result(&evt_tx, &wake, res, "Secondary switched to Peer mode");
                        poll_and_emit(&sec, lock_rpc, &mut misses, &evt_tx, &wake);
                    }
                    Ok(LanCmd::SetRpc { backend }) => {
                        let res = post_secondary_rpc(&sec, backend);
                        emit_cmd_result(
                            &evt_tx,
                            &wake,
                            res,
                            &format!("Secondary switched to RPC ({})", backend.short_label()),
                        );
                        poll_and_emit(&sec, lock_rpc, &mut misses, &evt_tx, &wake);
                    }
                    Ok(LanCmd::PeerLoad { model }) => {
                        let res = post_secondary_peer_load(&sec, &model);
                        emit_cmd_result(
                            &evt_tx,
                            &wake,
                            res,
                            &format!("Requested Secondary Peer load: {model}"),
                        );
                    }
                    Ok(LanCmd::TestDualPort) => {
                        let diag = test_dual_port_diag(&sec);
                        let _ = evt_tx.send(LanEvent::DualPortTested(diag));
                        if let Some(cb) = &wake {
                            cb();
                        }
                    }
                    Ok(LanCmd::RefreshNow) | Err(RecvTimeoutError::Timeout) => {
                        if is_primary_ready(&sec) {
                            poll_and_emit(&sec, lock_rpc, &mut misses, &evt_tx, &wake);
                        }
                    }
                }
            }
        });

        Self {
            cmd_tx,
            evt_rx,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: LanCmd) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<LanEvent> {
        let mut out = Vec::new();
        while let Ok(e) = self.evt_rx.try_recv() {
            out.push(e);
        }
        out
    }

    pub fn recv_timeout(&self, dur: Duration) -> Option<LanEvent> {
        self.evt_rx.recv_timeout(dur).ok()
    }
}

impl Drop for LanWorker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(LanCmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn is_primary_ready(sec: &SecondaryNodeConfig) -> bool {
    sec.enabled
        && sec.role == NodeRole::Primary
        && !sec.host.trim().is_empty()
        && sec.control_port > 0
}

fn poll_and_emit(
    sec: &SecondaryNodeConfig,
    lock_rpc: bool,
    misses: &mut u32,
    evt_tx: &Sender<LanEvent>,
    wake: &Option<WakeFn>,
) {
    if lock_rpc {
        let _ = post_secondary_rpc_lock(sec, true, 15);
    }
    match fetch_secondary_status(sec) {
        Ok(payload) => {
            *misses = 0;
            let _ = evt_tx.send(LanEvent::StatusUpdated {
                online: true,
                payload: Some(payload),
                consecutive_misses: 0,
            });
        }
        Err(_) => {
            *misses = misses.saturating_add(1);
            let _ = evt_tx.send(LanEvent::StatusUpdated {
                online: false,
                payload: None,
                consecutive_misses: *misses,
            });
        }
    }
    if let Some(cb) = wake {
        cb();
    }
}

fn emit_cmd_result(
    evt_tx: &Sender<LanEvent>,
    wake: &Option<WakeFn>,
    res: Result<(), String>,
    ok_msg: &str,
) {
    let evt = match res {
        Ok(()) => LanEvent::CommandFinished {
            ok: true,
            message: ok_msg.to_string(),
        },
        Err(e) => LanEvent::CommandFinished {
            ok: false,
            message: e,
        },
    };
    let _ = evt_tx.send(evt);
    if let Some(cb) = wake {
        cb();
    }
}