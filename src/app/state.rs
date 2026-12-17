//! MODULE: src/app/state.rs
//! OWNS: `AppState` root store owning `AppConfig`, 4 typed `mpsc` workers, caches, and view state.
//! DEPENDS_ON: app::state_ops, config, gguf, plan, runtime, schema, workers, AppPatch
//! INVARIANTS: Strict `should_lock_secondary_rpc` locks ONLY active `llama_cpp`/`ik_llama` RPC sessions.
//! TESTS: tests/app_tests.rs

use super::actions::{AppPage, CodePreviewScope, RightDrawerTab};
use super::state_ops::{build_telemetry_target, load_help_map};
use crate::AppPatch;
use crate::config::{AppConfig, HelpMap, ModelProfile, RoutingMode, RoutingSet, load_config};
use crate::gguf::{GgufInfo, ModelCapabilities};
use crate::plan::set_launch_adapter;
use crate::runtime::{GpuVramInfo, ProcStatus, RunningModelInfo, RunningState};
use crate::schema::init_schema_store;
use crate::workers::{ProbeWorker, ProcessSupervisor, TelemetryWorker, WakeFn};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(feature = "plus")]
use crate::runtime::{NodeStatusPayload, SecondaryControlServer};
#[cfg(feature = "plus")]
use crate::workers::LanWorker;

pub const VRAM_HISTORY_CAP: usize = 24;
pub const RPC_PRELOAD_GRACE_SECS: u64 = 12;

/// Root state for AI Control Center v2.0.0 (framework-agnostic; read by pure UI views).
pub struct AppState {
    pub patch: AppPatch,
    pub config_dir: PathBuf,
    pub cfg: AppConfig,
    pub saved_cfg: AppConfig,

    // Live runtime telemetry & process state
    pub running: RunningState,
    pub procs: ProcStatus,
    pub gpu: GpuVramInfo,
    pub vram_history: VecDeque<f32>,
    pub shared_history: VecDeque<f32>,
    pub swap_running: Option<Vec<RunningModelInfo>>,
    pub rpc_online: Option<bool>,
    pub rpc_preload_grace_until: Option<Instant>,

    // Session & cached metadata (never queried inside render loop)
    pub session_initial_pid: HashMap<String, String>,
    pub gguf_cache: HashMap<String, (Option<GgufInfo>, ModelCapabilities)>,
    pub gguf_pending: HashSet<String>,
    pub scanned_models: HashMap<String, Vec<String>>,
    pub scanned_mmproj: Vec<String>,
    pub scanned_mtp: Vec<String>,
    pub help_map: HelpMap,

    // UI workspace state
    pub page: AppPage,
    pub nav_open: bool,
    pub edit_mode: bool,
    pub drawer_open: bool,
    pub drawer_tab: RightDrawerTab,
    pub code_scope: CodePreviewScope,
    pub show_engine_console: bool,
    pub show_frontend_console: bool,
    pub show_error_log: bool,
    pub show_all_options: bool,
    pub deck_ratio_daily: f32,
    pub deck_ratio_edit: f32,
    pub profile_search: String,
    pub inspector_search: String,
    pub status_msg: String,
    pub dual_port_summary: String,
    pub allow_close: bool,

    // 4 Typed mpsc workers
    pub wake: Option<WakeFn>,
    pub telemetry: TelemetryWorker,
    pub process: ProcessSupervisor,
    pub probe: ProbeWorker,

    #[cfg(feature = "plus")]
    pub lan: LanWorker,
    #[cfg(feature = "plus")]
    pub secondary_server: Option<SecondaryControlServer>,
    #[cfg(feature = "plus")]
    pub remote_online: bool,
    #[cfg(feature = "plus")]
    pub remote_status: Option<NodeStatusPayload>,
    #[cfg(feature = "plus")]
    pub lan_saw_remote_rpc: bool,
}

impl AppState {
    /// Initializes schemas, config, persisted PID re-attach, help.md, and all background workers.
    pub fn init(patch: AppPatch, config_dir: PathBuf, wake: Option<WakeFn>) -> Self {
        set_launch_adapter(patch.launch_adapter_fn);
        let _ = init_schema_store(&config_dir);

        let (mut cfg, load_note) =
            load_config(&config_dir, patch.default_config_fn, patch.post_load_fn);
        if cfg.secondary.host.trim().is_empty()
            && let Some(def_ep) = patch.default_rpc_endpoint.as_deref()
            && let Some((h, p_s)) = def_ep.rsplit_once(':')
            && !h.trim().is_empty()
            && h != "127.0.0.1"
        {
            cfg.secondary.host = h.trim().to_string();
            if let Ok(port) = p_s.parse::<u16>() {
                cfg.secondary.rpc_port = port;
            }
        }
        let saved_cfg = cfg.clone();

        let mut running = RunningState::load(&config_dir);
        if running.prune_dead() {
            let _ = running.save(&config_dir);
        }

        let help_map = load_help_map(&config_dir, &cfg, &patch);
        let initial_target = build_telemetry_target(&cfg, &running);
        let telemetry = TelemetryWorker::spawn(initial_target, wake.clone());
        let process = ProcessSupervisor::new(wake.clone());
        let probe = ProbeWorker::spawn(wake.clone());

        #[cfg(feature = "plus")]
        let lan = LanWorker::spawn(cfg.secondary.clone(), wake.clone());

        let mut st = Self {
            patch,
            config_dir,
            cfg,
            saved_cfg,
            running,
            procs: ProcStatus::default(),
            gpu: GpuVramInfo::default(),
            vram_history: VecDeque::with_capacity(VRAM_HISTORY_CAP),
            shared_history: VecDeque::with_capacity(VRAM_HISTORY_CAP),
            swap_running: None,
            rpc_online: None,
            rpc_preload_grace_until: None,
            session_initial_pid: HashMap::new(),
            gguf_cache: HashMap::new(),
            gguf_pending: HashSet::new(),
            scanned_models: HashMap::new(),
            scanned_mmproj: Vec::new(),
            scanned_mtp: Vec::new(),
            help_map,
            page: AppPage::Dashboard,
            nav_open: false,
            edit_mode: false,
            drawer_open: false,
            drawer_tab: RightDrawerTab::CodeYaml,
            code_scope: CodePreviewScope::ProfileCli,
            show_engine_console: false,
            show_frontend_console: false,
            show_error_log: false,
            show_all_options: false,
            deck_ratio_daily: 0.34,
            deck_ratio_edit: 0.42,
            profile_search: String::new(),
            inspector_search: String::new(),
            status_msg: load_note.unwrap_or_else(|| "Ready".to_string()),
            dual_port_summary: String::new(),
            allow_close: false,
            wake,
            telemetry,
            process,
            probe,
            #[cfg(feature = "plus")]
            lan,
            #[cfg(feature = "plus")]
            secondary_server: None,
            #[cfg(feature = "plus")]
            remote_online: false,
            #[cfg(feature = "plus")]
            remote_status: None,
            #[cfg(feature = "plus")]
            lan_saw_remote_rpc: false,
        };

        st.trigger_initial_scans();
        st.ensure_secondary_server_lifecycle();
        st
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.cfg != self.saved_cfg
    }

    pub fn effective_title(&self) -> String {
        let user = self.cfg.ui.app_title.trim();
        if !user.is_empty() && user != "AI Control Center" {
            return user.to_string();
        }
        self.patch
            .app_title
            .clone()
            .unwrap_or_else(|| "AI Control Center".to_string())
    }

    pub fn selected_set(&self) -> Option<&RoutingSet> {
        self.cfg.routing_sets.get(self.cfg.selected_set_idx)
    }

    pub fn selected_profile(&self) -> Option<&ModelProfile> {
        self.cfg
            .groups
            .get(self.cfg.selected_group_idx)
            .and_then(|g| g.profiles.get(self.cfg.selected_profile_idx))
    }

    pub fn selected_profile_mut(&mut self) -> Option<&mut ModelProfile> {
        self.cfg
            .groups
            .get_mut(self.cfg.selected_group_idx)
            .and_then(|g| g.profiles.get_mut(self.cfg.selected_profile_idx))
    }

    /// True if an active `llama_cpp` / `ik_llama` RPC session is currently loaded or in preload grace.
    pub fn should_lock_secondary_rpc(&self) -> bool {
        let Some(b) = self.running.backend.as_ref() else {
            return false;
        };
        if !self.procs.backend || b.rpc_endpoint.is_empty() {
            return false;
        }
        let in_grace = self
            .rpc_preload_grace_until
            .is_some_and(|until| Instant::now() < until);
        if in_grace {
            return true;
        }
        if b.routing_mode == RoutingMode::LlamaSwap.as_str() {
            let Some(models) = self.swap_running.as_ref() else {
                return false;
            };
            models.iter().any(|m| {
                self.cfg
                    .groups
                    .iter()
                    .flat_map(|g| g.profiles.iter())
                    .find(|p| p.swap_model_id().eq_ignore_ascii_case(&m.model))
                    .is_some_and(|p| self.cfg.profile_needs_rpc(p))
            })
        } else {
            true
        }
    }

    pub fn start_rpc_preload_grace(&mut self) {
        self.rpc_preload_grace_until =
            Some(Instant::now() + Duration::from_secs(RPC_PRELOAD_GRACE_SECS));
    }

    pub fn push_telemetry_sample(&mut self, vram_ratio: f32, shared_ratio: f32) {
        if self.vram_history.len() >= VRAM_HISTORY_CAP {
            self.vram_history.pop_front();
        }
        self.vram_history.push_back(vram_ratio.clamp(0.0, 1.0));
        if self.shared_history.len() >= VRAM_HISTORY_CAP {
            self.shared_history.pop_front();
        }
        self.shared_history.push_back(shared_ratio.clamp(0.0, 1.0));
    }
}