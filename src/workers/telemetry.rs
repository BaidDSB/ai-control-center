//! MODULE: src/workers/telemetry.rs
//! OWNS: Worker 1 (`TelemetryWorker`) polling GPU Total/LLM/Shared VRAM, processes, and `/running`.
//! DEPENDS_ON: runtime, workers::types
//! INVARIANTS: 2500 ms tick; NEVER polls `ggml-rpc-server` port; exits cleanly on Drop.
//! TESTS: tests/workers_lan_tests.rs

use super::types::{TelemetryCmd, TelemetrySnapshot, TelemetryTarget, WakeFn};
use crate::runtime::{
    active_llm_process_tree_pids, poll_llama_slots_speed, poll_llama_swap_running,
    poll_tracked_processes, probe_local_gpu_vram,
};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const POLL_INTERVAL_MS: u64 = 2500;

/// Background `mpsc` worker collecting GPU/RAM telemetry, process health, and `llama-swap` state.
pub struct TelemetryWorker {
    cmd_tx: Sender<TelemetryCmd>,
    evt_rx: Receiver<TelemetrySnapshot>,
    handle: Option<JoinHandle<()>>,
}

impl TelemetryWorker {
    pub fn spawn(initial: TelemetryTarget, wake: Option<WakeFn>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<TelemetryCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<TelemetrySnapshot>();

        let handle = thread::spawn(move || {
            let mut target = initial;
            let mut first_run = true;

            loop {
                let should_poll = if first_run {
                    first_run = false;
                    true
                } else {
                    match cmd_rx.recv_timeout(Duration::from_millis(POLL_INTERVAL_MS)) {
                        Ok(TelemetryCmd::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                        Ok(TelemetryCmd::UpdateTarget(next)) => {
                            target = *next;
                            false
                        }
                        Ok(TelemetryCmd::RefreshNow) | Err(RecvTimeoutError::Timeout) => true,
                    }
                };

                // Drain any queued target updates before probing
                while let Ok(msg) = cmd_rx.try_recv() {
                    match msg {
                        TelemetryCmd::UpdateTarget(next) => target = *next,
                        TelemetryCmd::Shutdown => return,
                        TelemetryCmd::RefreshNow => {}
                    }
                }

                if !should_poll {
                    continue;
                }

                let snap = collect_snapshot(&mut target);
                if evt_tx.send(snap).is_err() {
                    break;
                }
                if let Some(cb) = &wake {
                    cb();
                }
            }
        });

        Self {
            cmd_tx,
            evt_rx,
            handle: Some(handle),
        }
    }

    pub fn update_target(&self, target: TelemetryTarget) {
        let _ = self.cmd_tx.send(TelemetryCmd::UpdateTarget(Box::new(target)));
    }

    pub fn refresh_now(&self) {
        let _ = self.cmd_tx.send(TelemetryCmd::RefreshNow);
    }

    /// Drains pending snapshots, returning the newest one if available.
    pub fn drain_latest(&self) -> Option<TelemetrySnapshot> {
        let mut latest = None;
        while let Ok(s) = self.evt_rx.try_recv() {
            latest = Some(s);
        }
        latest
    }

    /// Blocking wait helper used by tests to assert initial snapshot arrival.
    pub fn recv_timeout(&self, dur: Duration) -> Option<TelemetrySnapshot> {
        self.evt_rx.recv_timeout(dur).ok()
    }
}

impl Drop for TelemetryWorker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(TelemetryCmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn collect_snapshot(target: &mut TelemetryTarget) -> TelemetrySnapshot {
    let procs = poll_tracked_processes(&mut target.running_state, &target.companion_probes);
    let llm_pids = active_llm_process_tree_pids(&target.running_state);
    let gpu = probe_local_gpu_vram(&llm_pids);

    let swap_running = if procs.backend && target.is_llama_swap && target.api_port > 0 {
        poll_llama_swap_running(&target.api_host, target.api_port)
    } else {
        None
    };

    let slots_speed = if procs.backend && !target.is_llama_swap && target.api_port > 0 {
        poll_llama_slots_speed(&target.api_host, target.api_port)
    } else {
        None
    };

    TelemetrySnapshot {
        gpu,
        procs,
        swap_running,
        slots_speed,
        pruned_state: target.running_state.clone(),
    }
}