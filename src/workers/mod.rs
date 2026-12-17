//! MODULE: src/workers/mod.rs
//! OWNS: Four typed `std::sync::mpsc` background workers (Telemetry, Process, Probe, Plus LAN).
//! DEPENDS_ON: workers::{types, telemetry, process, probe, lan}
//! INVARIANTS: Clean Drop shutdown on every worker thread; zero `egui` dependency (uses `WakeFn`).
//! TESTS: tests/workers_lan_tests.rs

mod probe;
mod process;
mod telemetry;
mod types;

#[cfg(feature = "plus")]
mod lan;

pub use probe::ProbeWorker;
pub use process::ProcessSupervisor;
pub use telemetry::TelemetryWorker;
pub use types::{
    PipeStreamKind, ProbeCmd, ProbeEvent, ProcessEvent, TelemetryCmd, TelemetrySnapshot,
    TelemetryTarget, WakeFn,
};

#[cfg(feature = "plus")]
pub use lan::LanWorker;
#[cfg(feature = "plus")]
pub use types::{LanCmd, LanEvent};