//! MODULE: src/workers/telemetry.rs
//! OWNS: Worker 1 (`TelemetryWorker`) polling GPU Total/LLM/Shared VRAM, processes, and `/running`.
//! DEPENDS_ON: runtime, workers::types
//! INVARIANTS: 2500 ms tick; NEVER polls `ggml-rpc-server` port; discards stale pre-update snapshots.
//! TESTS: tests/workers_lan_tests.rs

use super::types::{TelemetryCmd, TelemetrySnapshot, TelemetryTarget, WakeFn};
use crate::runtime::{
    active_llm_process_tree_pids, poll_llama_slots_speed, poll_llama_swap_running, poll_llama_swap_slots_speed,
    poll_tracked_processes, probe_local_gpu_vram,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const POLL_INTERVAL_MS: u64 = 2500;

/// Background `mpsc` worker collecting GPU/RAM telemetry, process health, and `llama-swap` state.
pub struct TelemetryWorker {
    cmd_tx: Sender<(u64, TelemetryCmd)>,
    evt_rx: Receiver<(u64, TelemetrySnapshot)>,
    epoch: Arc<AtomicU64>,
    handle: Option<JoinHandle<()>>,
}

impl TelemetryWorker {
    pub fn spawn(initial: TelemetryTarget, wake: Option<WakeFn>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<(u64, TelemetryCmd)>();
        let (evt_tx, evt_rx) = mpsc::channel::<(u64, TelemetrySnapshot)>();
        let epoch = Arc::new(AtomicU64::new(0));
        let worker_epoch = Arc::clone(&epoch);

        let handle = thread::spawn(move || {
            let mut target = initial;
            let mut target_epoch = 0u64;
            let mut first_run = true;
            let mut repoll_now = false;

            loop {
                let should_poll = if first_run {
                    first_run = false;
                    true
                } else if repoll_now {
                    repoll_now = false;
                    true
                } else {
                    match cmd_rx.recv_timeout(Duration::from_millis(POLL_INTERVAL_MS)) {
                        Ok((_, TelemetryCmd::Shutdown)) | Err(RecvTimeoutError::Disconnected) => {
                            break;
                        }
                        Ok((g, TelemetryCmd::UpdateTarget(next))) => {
                            target = *next;
                            target_epoch = g;
                            false
                        }
                        Ok((_, TelemetryCmd::RefreshNow)) | Err(RecvTimeoutError::Timeout) => true,
                    }
                };

                // Drain queued updates/refreshes before probing
                let mut saw_refresh = false;
                while let Ok((g, msg)) = cmd_rx.try_recv() {
                    match msg {
                        TelemetryCmd::UpdateTarget(next) => {
                            target = *next;
                            target_epoch = g;
                        }
                        TelemetryCmd::Shutdown => return,
                        TelemetryCmd::RefreshNow => saw_refresh = true,
                    }
                }

                if !(should_poll || saw_refresh) {
                    continue;
                }

                // Wait briefly if a newer UpdateTarget is mid-flight so we never probe stale state
                while worker_epoch.load(Ordering::SeqCst) != target_epoch {
                    match cmd_rx.recv_timeout(Duration::from_millis(50)) {
                        Ok((g, TelemetryCmd::UpdateTarget(next))) => {
                            target = *next;
                            target_epoch = g;
                        }
                        Ok((_, TelemetryCmd::Shutdown)) | Err(RecvTimeoutError::Disconnected) => {
                            return;
                        }
                        Ok((_, TelemetryCmd::RefreshNow)) => {}
                        Err(RecvTimeoutError::Timeout) => break,
                    }
                }

                let snap = collect_snapshot(&mut target);
                if worker_epoch.load(Ordering::SeqCst) != target_epoch {
                    repoll_now = true;
                    continue;
                }
                if evt_tx.send((target_epoch, snap)).is_err() {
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
            epoch,
            handle: Some(handle),
        }
    }

    pub fn update_target(&self, target: TelemetryTarget) {
        let next_epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self
            .cmd_tx
            .send((next_epoch, TelemetryCmd::UpdateTarget(Box::new(target))));
    }

    pub fn refresh_now(&self) {
        let _ = self.cmd_tx.send((0, TelemetryCmd::RefreshNow));
    }

    /// Drains pending snapshots, returning the newest one matching the current target epoch.
    pub fn drain_latest(&self) -> Option<TelemetrySnapshot> {
        let cur_epoch = self.epoch.load(Ordering::SeqCst);
        let mut latest = None;
        while let Ok((g, s)) = self.evt_rx.try_recv() {
            if g == cur_epoch {
                latest = Some(s);
            }
        }
        latest
    }

    /// Blocking wait helper used by tests to assert initial snapshot arrival.
    pub fn recv_timeout(&self, dur: Duration) -> Option<TelemetrySnapshot> {
        let deadline = Instant::now() + dur;
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return None;
            }
            match self.evt_rx.recv_timeout(rem) {
                Ok((g, s)) if g == self.epoch.load(Ordering::SeqCst) => return Some(s),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
    }
}

impl Drop for TelemetryWorker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send((0, TelemetryCmd::Shutdown));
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

    let slots_speed = if procs.backend && target.api_port > 0 {
        if target.is_llama_swap {
            swap_running
                .as_ref()
                .and_then(|v| v.first())
                .and_then(|m| poll_llama_swap_slots_speed(&target.api_host, target.api_port, &m.model))
        } else {
            poll_llama_slots_speed(&target.api_host, target.api_port)
        }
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