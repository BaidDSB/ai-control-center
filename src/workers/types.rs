//! MODULE: src/workers/types.rs
//! OWNS: Typed `mpsc` command and event messages for all 4 background workers.
//! DEPENDS_ON: config, gguf, runtime
//! INVARIANTS: All messages are `Send + 'static` and GUI-framework agnostic.
//! TESTS: tests/workers_lan_tests.rs

use crate::gguf::{GgufInfo, ModelCapabilities};
use crate::runtime::{
    CompanionProbe, EngineProbeResult, GpuVramInfo, ProcStatus, RunningModelInfo, RunningState,
    SpeedMetrics,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Optional repaint trigger provided by the UI shell when a worker posts fresh data.
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

/// Parameters passed to `TelemetryWorker` whenever config or running processes change.
#[derive(Debug, Clone, Default)]
pub struct TelemetryTarget {
    pub api_host: String,
    pub api_port: u16,
    pub is_llama_swap: bool,
    pub running_state: RunningState,
    pub companion_probes: Vec<CompanionProbe>,
}

/// Commands sent from UI/App to `TelemetryWorker`.
#[derive(Debug, Clone)]
pub enum TelemetryCmd {
    UpdateTarget(Box<TelemetryTarget>),
    RefreshNow,
    Shutdown,
}

/// Periodic snapshot emitted by `TelemetryWorker`.
#[derive(Debug, Clone, Default)]
pub struct TelemetrySnapshot {
    pub gpu: GpuVramInfo,
    pub procs: ProcStatus,
    pub swap_running: Option<Vec<RunningModelInfo>>,
    pub slots_speed: Option<(Option<f64>, Option<f64>, bool)>,
    pub pruned_state: RunningState,
}

/// Identifies which console stream produced a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeStreamKind {
    Engine,
    Frontend,
}

/// Events emitted by `ProcessSupervisor` when draining pipe lines.
#[derive(Debug, Clone, PartialEq)]
pub enum ProcessEvent {
    CriticalError(String),
    RpcDisconnectDetected(String),
    SpeedUpdated(SpeedMetrics),
}

/// Async probe commands sent to `ProbeWorker`.
#[derive(Debug, Clone)]
pub enum ProbeCmd {
    ProbeGguf {
        key: String,
        models_dir: String,
        rel_path: String,
    },
    ScanModels {
        tag: String,
        dir: String,
        exts: Vec<String>,
    },
    ProbeEngine {
        family_id: String,
        version_id: String,
        exe_path: PathBuf,
    },
    ProbeRpcOnce {
        endpoint: String,
    },
    Shutdown,
}

/// Results emitted by `ProbeWorker`.
#[derive(Debug, Clone)]
pub enum ProbeEvent {
    GgufProbed {
        key: String,
        info: Option<GgufInfo>,
        caps: ModelCapabilities,
    },
    ModelsScanned {
        tag: String,
        files: Vec<String>,
    },
    EngineProbed {
        family_id: String,
        version_id: String,
        result: Result<EngineProbeResult, String>,
    },
    RpcReachable {
        endpoint: String,
        online: bool,
    },
}

#[cfg(feature = "plus")]
#[derive(Debug, Clone)]
pub enum LanCmd {
    UpdateConfig {
        secondary: Box<crate::config::SecondaryNodeConfig>,
        lock_rpc: bool,
    },
    SetStandby,
    SetPeer {
        model: Option<String>,
    },
    SetRpc {
        backend: crate::config::RpcBackendKind,
    },
    PeerLoad {
        model: String,
    },
    TestDualPort,
    RefreshNow,
    Shutdown,
}

#[cfg(feature = "plus")]
#[derive(Debug, Clone)]
pub enum LanEvent {
    StatusUpdated {
        online: bool,
        payload: Option<crate::runtime::NodeStatusPayload>,
        consecutive_misses: u32,
    },
    CommandFinished {
        ok: bool,
        message: String,
    },
    DualPortTested(crate::runtime::DualPortDiag),
}