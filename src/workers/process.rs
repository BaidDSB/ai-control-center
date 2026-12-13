//! MODULE: src/workers/process.rs
//! OWNS: Worker 2 (`ProcessSupervisor`) draining piped console lines, speed updates, errors & idle TTL.
//! DEPENDS_ON: runtime::{ConsoleBuffer, LineSink, SpeedMetrics, SpeedTracker}, workers::types
//! INVARIANTS: All pipe writes arrive over `mpsc`; zero `Mutex` locks inside the UI render loop.
//! TESTS: tests/workers_lan_tests.rs

use super::types::{PipeStreamKind, ProcessEvent, WakeFn};
use crate::runtime::{
    ConsoleBuffer, LineSink, SpeedMetrics, SpeedTracker, is_critical_error_line,
    is_rpc_disconnect_line,
};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

/// Receives streamed process stdout/stderr lines over `mpsc`, maintaining console buffers,
/// live `PP / TG` speed tracking, critical error alerts, and direct-mode idle activity timestamps.
pub struct ProcessSupervisor {
    line_tx: Sender<(PipeStreamKind, String)>,
    line_rx: Receiver<(PipeStreamKind, String)>,
    wake: Option<WakeFn>,
    pub engine_console: ConsoleBuffer,
    pub frontend_console: ConsoleBuffer,
    pub speed: SpeedTracker,
    pub error_logs: Vec<String>,
    pub last_engine_activity: Option<Instant>,
}

impl ProcessSupervisor {
    pub fn new(wake: Option<WakeFn>) -> Self {
        let (line_tx, line_rx) = mpsc::channel();
        Self {
            line_tx,
            line_rx,
            wake,
            engine_console: ConsoleBuffer::default(),
            frontend_console: ConsoleBuffer::default(),
            speed: SpeedTracker::default(),
            error_logs: Vec::new(),
            last_engine_activity: None,
        }
    }

    /// Returns a `LineSink` closure safe to pass into `runtime::launcher` background threads.
    pub fn sink_for(&self, stream: PipeStreamKind) -> LineSink {
        let tx = self.line_tx.clone();
        let wake = self.wake.clone();
        Arc::new(move |line: String| {
            let _ = tx.send((stream, line));
            if let Some(cb) = &wake {
                cb();
            }
        })
    }

    /// Pushes a synthetic status/error notice directly into the engine console.
    pub fn push_engine_notice(&mut self, line: impl Into<String>) {
        self.engine_console.push_line(&line.into());
    }

    /// Records an actionable diagnostic message in `error_logs`.
    pub fn push_error(&mut self, err: impl Into<String>) {
        let msg = err.into();
        if self.error_logs.len() >= 200 {
            self.error_logs.remove(0);
        }
        self.error_logs.push(msg);
    }

    /// Resets speed metrics and activity timer when a backend stops or switches models.
    pub fn reset_backend_session(&mut self) {
        self.speed.reset();
        self.last_engine_activity = None;
    }

    /// Drains all queued console lines and returns high-level supervisor events for the app reducer.
    pub fn drain_lines(&mut self) -> Vec<ProcessEvent> {
        let mut events = Vec::new();
        while let Ok((stream, line)) = self.line_rx.try_recv() {
            match stream {
                PipeStreamKind::Engine => {
                    self.engine_console.push_line(&line);
                    self.last_engine_activity = Some(Instant::now());
                    if self.speed.ingest_line(&line) {
                        events.push(ProcessEvent::SpeedUpdated(self.speed.metrics));
                    }
                    if is_rpc_disconnect_line(&line) {
                        events.push(ProcessEvent::RpcDisconnectDetected(line.clone()));
                    }
                    if is_critical_error_line(&line) {
                        self.push_error(line.clone());
                        events.push(ProcessEvent::CriticalError(line));
                    }
                }
                PipeStreamKind::Frontend => {
                    self.frontend_console.push_line(&line);
                    if is_critical_error_line(&line) {
                        self.push_error(line.clone());
                        events.push(ProcessEvent::CriticalError(line));
                    }
                }
            }
        }
        events
    }

    /// Updates speed from `/slots` telemetry without clearing locked last-turn speeds.
    pub fn ingest_slots_speed(&mut self, pp: Option<f64>, tg: Option<f64>, busy: bool) {
        if busy {
            self.last_engine_activity = Some(Instant::now());
        }
        self.speed.update_from_slots(pp, tg, busy);
    }

    pub fn current_speed(&self) -> SpeedMetrics {
        self.speed.metrics
    }

    /// Returns true if a direct single-profile backend has exceeded `auto_unload_secs` of silence.
    pub fn direct_idle_expired(&self, auto_unload_secs: u32) -> bool {
        if auto_unload_secs == 0 {
            return false;
        }
        self.last_engine_activity
            .is_some_and(|t| t.elapsed().as_secs() >= u64::from(auto_unload_secs))
    }
}