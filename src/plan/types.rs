//! MODULE: src/plan/types.rs
//! OWNS: Core `EnginePlan`, `PlanRequest`, and Tier-3 `LaunchAdapterFn` hook types.
//! DEPENDS_ON: config::{AppConfig, ModelProfile}, schema::EngineSchema
//! INVARIANTS: `PlanRequest` keeps launch-time stripping separate from editable Manual Templates.
//! TESTS: tests/plan_tests.rs

use crate::config::{AppConfig, ModelProfile};
use crate::schema::EngineSchema;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Options controlling how `build_engine_plan` resolves ports, RPC fallback, and sidecar files.
#[derive(Debug, Clone, Copy)]
pub struct PlanRequest<'a> {
    pub port_token: &'a str,
    pub rpc_reachable: Option<bool>,
    pub for_swap: bool,
    pub for_launch: bool,
    pub prepare_files: bool,
}

impl<'a> PlanRequest<'a> {
    pub fn direct_preview(port_token: &'a str) -> Self {
        Self {
            port_token,
            rpc_reachable: None,
            for_swap: false,
            for_launch: false,
            prepare_files: false,
        }
    }

    pub fn direct_launch(port_token: &'a str, rpc_reachable: Option<bool>) -> Self {
        Self {
            port_token,
            rpc_reachable,
            for_swap: false,
            for_launch: true,
            prepare_files: true,
        }
    }

    pub fn swap_entry(rpc_reachable: Option<bool>, prepare_files: bool) -> Self {
        Self {
            port_token: "${PORT}",
            rpc_reachable,
            for_swap: true,
            for_launch: true,
            prepare_files,
        }
    }
}

/// Resolved launch specification produced by the unified `EnginePlan` pipeline.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnginePlan {
    pub exe: PathBuf,
    pub work_dir: PathBuf,
    pub args: Vec<String>,
    pub envs: Vec<(String, String)>,
    pub check_endpoint: Option<String>,
    pub rpc_endpoint: Option<String>,
    pub note: Option<String>,
}

/// Return type for Tier-3 custom launch adapters (e.g. Personal PolyStrata/Strata JSON wrappers).
#[derive(Debug, Clone)]
pub struct AdaptedLaunchPlan {
    pub exe: PathBuf,
    pub work_dir: PathBuf,
    pub args: Vec<String>,
    pub envs: Vec<(String, String)>,
    pub check_endpoint: Option<String>,
    pub note: Option<String>,
}

/// Hook function signature registered via `AppPatch::launch_adapter_fn`.
pub type LaunchAdapterFn = fn(
    cfg: &AppConfig,
    prof: &ModelProfile,
    schema: &EngineSchema,
    req: PlanRequest<'_>,
) -> Result<Option<AdaptedLaunchPlan>, String>;

static LAUNCH_ADAPTER: OnceLock<Mutex<Option<LaunchAdapterFn>>> = OnceLock::new();

pub fn set_launch_adapter(adapter: Option<LaunchAdapterFn>) {
    let lock = LAUNCH_ADAPTER.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = adapter;
    }
}

pub fn run_launch_adapter(
    cfg: &AppConfig,
    prof: &ModelProfile,
    schema: &EngineSchema,
    req: PlanRequest<'_>,
) -> Result<Option<AdaptedLaunchPlan>, String> {
    let adapter = LAUNCH_ADAPTER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| *g);
    match adapter {
        Some(f) => f(cfg, prof, schema, req),
        None => Ok(None),
    }
}