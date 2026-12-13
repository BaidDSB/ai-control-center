mod console;
mod drawer;
mod fonts;
mod header;
mod inspector;
mod nav;
mod setup;
mod sidebar;
pub(crate) mod theme;
mod tray;
mod widgets;

use crate::config::{
    parse_help_markdown, parse_help_markdown_str, scan_gguf_models, GgufInfo, HelpMap, StackConfig,
    ThemeMode,
};
use crate::{platform, runtime, AppPatch};
use console::{console_notifier, llama_vp_id, owu_vp_id, render_console_viewport};
use drawer::{render_right_drawer, CodePreviewScope, RightDrawerTab};
use eframe::egui;
use fonts::semibold_family;
use inspector::{render_advanced_inspector, render_schema_spec_inspector, render_spec_inspector};
use nav::{format_mm_ss, render_hamburger_drawer, AppView, AutoUnloadDraft, NavRailInput};
use setup::{render_engines_setup, render_lan_nodes_setup, render_paths_setup};
use widgets::{
    elevated_card, fluent_setting_row, ghost_badge, push_telemetry_sample, segmented_toggle,
};

use runtime::{
    active_backend_info, init_running_state, launch_routing_set_detailed,
    launch_single_profile_detailed, poll_tracked_processes_with_probes, stop_tracked_backend,
    sync_live_llama_swap_yaml_with_overrides, ConsoleBuffer, ProcStatus, SharedConsole, SharedErrors,
};
use sidebar::{render_model_groups_accordion, render_routing_sets_card, SidebarDrafts};
use std::collections::HashMap;
use std::fs;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use theme::{
    apply_app_theme, contrast_on, engine_badge_color_for, file_dialog_in, palette_for,
    pasteable_singleline, themed_card,
};
use tray::{TrayAction, TrayController};

fn load_window_icon(icon_path: &str, embedded: Option<&[u8]>) -> Option<egui::IconData> {
    let bytes = fs::read(icon_path.trim())
        .ok()
        .or_else(|| embedded.map(|b| b.to_vec()))?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

#[derive(Clone, Debug)]
enum ActiveRpcKind {
    Single {
        profile_id: String,
        profile_name: String,
        policy: crate::config::ProfileRpcPolicy,
    },
    RoutingSet {
        set_id: String,
        set_name: String,
        has_strict: bool,
        has_paired: bool,
    },
}

#[derive(Clone, Debug)]
struct ActiveRpcSession {
    endpoint: String,
    kind: ActiveRpcKind,
}

#[cfg(feature = "plus")]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PrimaryLanTarget {
    host: String,
    control_port: u16,
    token: String,
    want_rpc_lock: bool,
}

struct ControlCenterApp {
    patch: AppPatch,
    cfg: StackConfig,
    saved_cfg: StackConfig,
    scanned_models: Vec<String>,
    scanned_mmproj: Vec<String>,
    scanned_mtp: Vec<String>,
    gguf_cache: HashMap<String, GgufInfo>,
    help_map: HelpMap,
    sidebar_drafts: SidebarDrafts,
    session_initial_pid: HashMap<String, String>,

    loaded_label: Option<String>,
    shared_status: Arc<Mutex<ProcStatus>>,
    shared_comp_ports: Arc<Mutex<Vec<crate::runtime::CompanionProbe>>>,
    shared_telemetry: Arc<Mutex<crate::runtime::TelemetrySnapshot>>,
    shared_api_target: Arc<Mutex<(String, u16)>>,
    shared_rpc_target: Arc<Mutex<Option<String>>>,
    rpc_checking: Arc<AtomicBool>,
    shared_probe_note: Arc<Mutex<Option<String>>>,
    active_rpc_session: Option<ActiveRpcSession>,
    #[cfg(feature = "plus")]
    rpc_session_initial_uses_rpc: bool,
    #[cfg(feature = "plus")]
    rpc_preload_grace_until: Option<std::time::Instant>,
    rpc_console_cursor: u64,
    llama_console: SharedConsole,
    owu_console: SharedConsole,
    show_llama_console: Arc<AtomicBool>,
    show_owu_console: Arc<AtomicBool>,
    error_logs: SharedErrors,

    active_view: AppView,
    nav_expanded: bool,
    auto_unload_draft: AutoUnloadDraft,
    backend_last_activity: Option<std::time::Instant>,
    idle_console_cursor: u64,
    show_error_log: bool,
    show_plain_hints: bool,
    last_tele_seq: u64,
    telemetry_density: widgets::TelemetryDensity,
    vram_history: Vec<f32>,
    shared_history: Vec<f32>,
    #[cfg(feature = "plus")]
    remote_vram_history: Vec<f32>,
    #[cfg(feature = "plus")]
    remote_shared_history: Vec<f32>,
    show_tools_menu: bool,
    #[cfg(feature = "plus")]
    show_services_menu: bool,
    right_drawer: Option<RightDrawerTab>,
    code_scope: CodePreviewScope,
    live_code_select_mode: bool,
    copied_code_at: f64,
    inspector_search: String,
    deck_ratio_daily: f32,
    deck_ratio_edit: f32,
    edit_mode: bool,
    applied_theme_sig: (ThemeMode, [u8; 3], bool),
    status_msg: String,
    tray: TrayController,
    allow_close: bool,
    #[cfg(feature = "plus")]
    shared_lan_target: Arc<Mutex<Option<PrimaryLanTarget>>>,
    #[cfg(feature = "plus")]
    shared_remote_status: Arc<Mutex<Option<crate::runtime::NodeStatusPayload>>>,
    #[cfg(feature = "plus")]
    lan_cmd_busy: Arc<AtomicBool>,
    #[cfg(feature = "plus")]
    lan_reload_pending: bool,
    #[cfg(feature = "plus")]
    last_synced_lan_target: Option<PrimaryLanTarget>,
    #[cfg(feature = "plus")]
    lan_session_saw_remote_rpc: bool,
    #[cfg(feature = "plus")]
    secondary_state: Arc<Mutex<crate::runtime::SecondaryControlState>>,
    #[cfg(feature = "plus")]
    secondary_server: Option<crate::runtime::SecondaryControlServer>,
    #[cfg(feature = "plus")]
    secondary_server_sig: Option<(String, u16)>,
    #[cfg(feature = "plus")]
    active_secondary_rpc_backend: crate::config::RpcBackendKind,
}

impl ControlCenterApp {
    fn load_help_with_fallback(path: &str, embedded: Option<&'static str>) -> HelpMap {
        let resolved = StackConfig::resolve_config_relative(path);
        let from_disk = parse_help_markdown(&resolved);
        if !from_disk.is_empty() {
            from_disk
        } else if let Some(emb) = embedded {
            parse_help_markdown_str(emb)
        } else {
            from_disk
        }
    }

    fn new(ctx: egui::Context, patch: AppPatch) -> Self {
        fonts::install_fonts(&ctx);
        let mut cfg = StackConfig::load_with_hooks(
            patch.default_config_fn,
            patch.legacy_migrator_fn,
            patch.post_load_fn,
        );
        if cfg.secondary_node.host.trim().is_empty()
            && let Some(ep) = patch.default_rpc_endpoint.as_deref()
                && let Some((host, port)) = crate::config::SecondaryNodeConfig::parse_host_port(ep) {
                    cfg.secondary_node.host = host;
                    cfg.secondary_node.rpc_port = port;
                }
        let sys_light = platform::detect_system_prefers_light();
        cfg.theme_mode = cfg.effective_theme_mode(sys_light);
        cfg.accent_rgb = cfg.accent_for_theme(cfg.theme_mode);
        let saved_cfg = cfg.clone();
        let scanned_models = scan_gguf_models(&cfg.models_dir);
        let scanned_mmproj = scan_gguf_models(cfg.effective_mmproj_dir());
        let scanned_mtp = scan_gguf_models(cfg.effective_mtp_dir());
        let help_map = Self::load_help_with_fallback(&cfg.help_md_path, patch.embedded_help_md);
        let _ = init_running_state();
     let init_comp_ports: Vec<crate::runtime::CompanionProbe> = cfg
         .companion_services
         .iter()
         .map(|s| crate::runtime::CompanionProbe {
             port: s.check_port,
             process_name: s.check_process.clone(),
         })
         .collect();
     let initial = poll_tracked_processes_with_probes(&init_comp_ports);
     let loaded_label = if initial.llama {
         active_backend_info()
             .map(|t| t.label)
             .filter(|s| !s.trim().is_empty())
             .or_else(|| Some(format!("Active Engine (:{})", cfg.server_port)))
     } else {
         None
     };

     let init_rpc_ep = cfg.secondary_node.rpc_endpoint();
     let init_probe_ep = if initial.llama {
         None
     } else {
         init_rpc_ep.as_deref()
     };
     let mut init_telemetry = crate::runtime::poll_telemetry_with_rpc(
         &cfg.server_host,
         cfg.server_port,
         initial.llama,
         init_probe_ep,
     );
     if initial.llama && init_rpc_ep.is_some() {
         init_telemetry.rpc_endpoint = init_rpc_ep.clone();
         init_telemetry.rpc_online = active_backend_info()
             .filter(|info| !info.rpc_endpoint.trim().is_empty())
             .map(|_| true);
     }
     let init_rpc_ep_for_bg = init_rpc_ep.clone();
     let shared_status = Arc::new(Mutex::new(initial));
     let shared_comp_ports = Arc::new(Mutex::new(init_comp_ports));
     let shared_telemetry = Arc::new(Mutex::new(init_telemetry));
     let shared_api_target = Arc::new(Mutex::new((cfg.server_host.clone(), cfg.server_port)));
     let shared_rpc_target = Arc::new(Mutex::new(init_rpc_ep));
     let rpc_checking = Arc::new(AtomicBool::new(false));
     let shared_probe_note: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
     #[cfg(feature = "plus")]
     let shared_lan_target: Arc<Mutex<Option<PrimaryLanTarget>>> = Arc::new(Mutex::new(None));
     #[cfg(feature = "plus")]
     let shared_remote_status: Arc<Mutex<Option<crate::runtime::NodeStatusPayload>>> =
         Arc::new(Mutex::new(None));
     #[cfg(feature = "plus")]
     let lan_cmd_busy = Arc::new(AtomicBool::new(false));
     #[cfg(feature = "plus")]
     let (bg_lan_target, bg_remote_status) = (
         Arc::clone(&shared_lan_target),
         Arc::clone(&shared_remote_status),
     );
     let (bg_status, bg_ports, bg_tele, bg_api, bg_rpc, bg_ctx) = (
         Arc::clone(&shared_status),
         Arc::clone(&shared_comp_ports),
         Arc::clone(&shared_telemetry),
         Arc::clone(&shared_api_target),
         Arc::clone(&shared_rpc_target),
         ctx.clone(),
     );

     thread::spawn(move || {
         let mut seq: u64 = 0;
         let mut last_probed_rpc: Option<String> = init_rpc_ep_for_bg;
         let mut slots_unsupported_key: Option<String> = None;
         let mut last_slot_active = false;
         let mut last_api_host = String::from("127.0.0.1");
         let mut last_api_port = 8080u16;
         let mut last_swap_active_model: Option<String> = None;
         let mut last_backend_on = false;
         let mut sub_ticks: u8 = 0;
         #[cfg(feature = "plus")]
         let mut lan_misses: u8 = 0;
         loop {
             let fast_mode = last_backend_on
                 && (last_slot_active || crate::runtime::is_backend_speed_active());
             if fast_mode && sub_ticks < 4 {
                 thread::sleep(Duration::from_millis(500));
                 sub_ticks += 1;
                 let slot_key = last_swap_active_model
                     .clone()
                     .unwrap_or_else(|| format!("direct:{last_api_port}"));
                 if slots_unsupported_key.as_deref() != Some(slot_key.as_str()) {
                     match crate::runtime::poll_llama_slots(
                         &last_api_host,
                         last_api_port,
                         last_swap_active_model.as_deref(),
                     ) {
                         crate::runtime::SlotsPollResult::Ok(slots) => {
                             last_slot_active = slots.iter().any(|s| s.is_processing);
                             if crate::runtime::update_backend_speed_from_slots(&slots) {
                                 bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                                 bg_ctx.request_repaint_of(llama_vp_id());
                             }
                         }
                         crate::runtime::SlotsPollResult::Unsupported => {
                             slots_unsupported_key = Some(slot_key);
                             last_slot_active = false;
                         }
                         crate::runtime::SlotsPollResult::Unreachable => {
                             last_slot_active = false;
                         }
                     }
                 }
                 continue;
             }

             if !fast_mode {
                 thread::sleep(Duration::from_millis(2500));
             } else {
                 thread::sleep(Duration::from_millis(500));
             }
             sub_ticks = 0;
             seq = seq.wrapping_add(1);
             let probes = bg_ports.lock().map(|g| g.clone()).unwrap_or_default();
             let latest = poll_tracked_processes_with_probes(&probes);
             last_backend_on = latest.llama;
             if let Ok(mut guard) = bg_status.lock() {
                 *guard = latest;
             }
             let (api_host, api_port) = bg_api
                 .lock()
                 .map(|g| g.clone())
                 .unwrap_or_else(|_| ("127.0.0.1".to_string(), 8080));
             last_api_host = api_host.clone();
             last_api_port = api_port;
             let rpc_ep = bg_rpc.lock().map(|g| g.clone()).unwrap_or(None);
             // Never periodically TCP-probe ggml-rpc-server (it logs/interrupts single-client RPC sessions).
             // Only auto-probe once when idle and the configured endpoint itself changes.
             let probe_now = if !latest.llama && rpc_ep != last_probed_rpc {
                 last_probed_rpc = rpc_ep.clone();
                 rpc_ep.as_deref()
             } else {
                 None
             };
             let mut snap = crate::runtime::poll_telemetry_with_rpc(
                 &api_host,
                 api_port,
                 latest.llama,
                 probe_now,
             );
             snap.poll_seq = seq;

             // Sync active model name & optional /slots mid-stream polling (only when backend is running)
             if !latest.llama {
                 if last_slot_active || last_swap_active_model.is_some() {
                     crate::runtime::reset_backend_speed();
                 }
                 last_slot_active = false;
                 last_swap_active_model = None;
                 slots_unsupported_key = None;
             } else {
                 let swap_model = if snap.swap_reachable {
                     snap.running_models.first().map(|m| m.model.clone())
                 } else {
                     None
                 };
                 if snap.swap_reachable {
                     crate::runtime::set_backend_speed_model(
                         swap_model.as_deref().unwrap_or(""),
                     );
                 }
                 last_swap_active_model = swap_model.clone();
                 let should_poll_slots = !snap.swap_reachable || swap_model.is_some();
                 if should_poll_slots {
                     let slot_key = swap_model
                         .clone()
                         .unwrap_or_else(|| format!("direct:{api_port}"));
                     if slots_unsupported_key.as_deref() != Some(slot_key.as_str()) {
                         match crate::runtime::poll_llama_slots(
                             &api_host,
                             api_port,
                             swap_model.as_deref(),
                         ) {
                             crate::runtime::SlotsPollResult::Ok(slots) => {
                                 last_slot_active = slots.iter().any(|s| s.is_processing);
                                 if crate::runtime::update_backend_speed_from_slots(&slots) {
                                     bg_ctx.request_repaint_of(llama_vp_id());
                                 }
                             }
                             crate::runtime::SlotsPollResult::Unsupported => {
                                 slots_unsupported_key = Some(slot_key);
                                 last_slot_active = false;
                             }
                             crate::runtime::SlotsPollResult::Unreachable => {
                                 last_slot_active = false;
                             }
                         }
                     }
                 } else {
                     last_slot_active = false;
                 }
             }

             if let Ok(mut guard) = bg_tele.lock() {
                 if probe_now.is_none() {
                     if rpc_ep.is_none() {
                         snap.rpc_endpoint = None;
                         snap.rpc_online = None;
                         last_probed_rpc = None;
                     } else if guard.rpc_endpoint == rpc_ep {
                         snap.rpc_endpoint = guard.rpc_endpoint.clone();
                         snap.rpc_online = guard.rpc_online;
                     } else {
                         snap.rpc_endpoint = rpc_ep;
                         snap.rpc_online = None;
                     }
                 }
                 *guard = snap;
             }

             #[cfg(feature = "plus")]
             {
                 let target = bg_lan_target.lock().ok().and_then(|g| g.clone());
                 if let Some(t) = target {
                     match crate::runtime::fetch_secondary_status(&t.host, t.control_port, &t.token, 550) {
                         Ok(st) => {
                             lan_misses = 0;
                             let is_rpc = st.mode == crate::config::SecondaryMode::Rpc;
                             if let Ok(mut rg) = bg_remote_status.lock() {
                                 *rg = Some(st);
                             }
                             if let Ok(mut tg) = bg_tele.lock()
                                 && tg.rpc_endpoint.is_some()
                             {
                                 tg.rpc_online = Some(is_rpc);
                             }
                             if t.want_rpc_lock {
                                 let _ = crate::runtime::post_secondary_rpc_lock(
                                     &t.host,
                                     t.control_port,
                                     &t.token,
                                     true,
                                     10,
                                     450,
                                 );
                             }
                         }
                         Err(_) => {
                             lan_misses = lan_misses.saturating_add(1);
                             if lan_misses >= 2 {
                                 if let Ok(mut rg) = bg_remote_status.lock() {
                                     *rg = None;
                                 }
                                 if let Ok(mut tg) = bg_tele.lock()
                                     && tg.rpc_endpoint.is_some()
                                 {
                                     tg.rpc_online = Some(false);
                                 }
                             }
                         }
                     }
                 } else {
                     lan_misses = 0;
                     if let Ok(mut rg) = bg_remote_status.lock() {
                         *rg = None;
                     }
                 }
             }

             bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
         }
     });

     let sig = (cfg.theme_mode, cfg.accent_rgb, false);
     let ready_msg = format!(
         "{} Ready — pick a Routing Set on top, or browse Model Families -> Sub-Profiles below.",
         patch.effective_version()
     );
     let tray_tip = format!(
         "{} {}",
         effective_app_title(&cfg, &patch),
         patch.effective_version()
     );
     let tray = TrayController::start(ctx.clone(), tray_tip);
     let auto_unload_draft =
         AutoUnloadDraft::from_config(cfg.auto_unload_enabled, cfg.auto_unload_seconds);
     let backend_last_activity = if initial.llama {
         Some(std::time::Instant::now())
     } else {
         None
     };
     Self {
         patch,
         cfg,
         saved_cfg,
         scanned_models,
         scanned_mmproj,
         scanned_mtp,
         gguf_cache: HashMap::new(),
         help_map,
         sidebar_drafts: SidebarDrafts::new(),
         session_initial_pid: HashMap::new(),
         loaded_label,
         shared_status,
         shared_comp_ports,
         shared_telemetry,
         shared_api_target,
         shared_rpc_target,
         rpc_checking,
         shared_probe_note,
         active_rpc_session: None,
         #[cfg(feature = "plus")]
         rpc_session_initial_uses_rpc: false,
         #[cfg(feature = "plus")]
         rpc_preload_grace_until: None,
         rpc_console_cursor: 0,
         llama_console: Arc::new(Mutex::new(ConsoleBuffer::default())),
         owu_console: Arc::new(Mutex::new(ConsoleBuffer::default())),
         show_llama_console: Arc::new(AtomicBool::new(false)),
         show_owu_console: Arc::new(AtomicBool::new(false)),
         error_logs: Arc::new(Mutex::new(Vec::new())),
         active_view: AppView::Dashboard,
         nav_expanded: false,
         auto_unload_draft,
         backend_last_activity,
         idle_console_cursor: 0,
         show_error_log: false,
         show_plain_hints: true,
         last_tele_seq: 0,
         telemetry_density: widgets::TelemetryDensity::Full,
         vram_history: Vec::with_capacity(24),
         shared_history: Vec::with_capacity(24),
         #[cfg(feature = "plus")]
         remote_vram_history: Vec::with_capacity(24),
         #[cfg(feature = "plus")]
         remote_shared_history: Vec::with_capacity(24),
         show_tools_menu: false,
         #[cfg(feature = "plus")]
         show_services_menu: false,
         right_drawer: None,
         code_scope: CodePreviewScope::RoutingSet,
         live_code_select_mode: false,
         copied_code_at: -10.0,
         inspector_search: String::new(),
         deck_ratio_daily: 0.34,
         deck_ratio_edit: 0.42,
         edit_mode: false,
         applied_theme_sig: sig,
         status_msg: ready_msg,
         tray,
         allow_close: false,
         #[cfg(feature = "plus")]
         shared_lan_target,
         #[cfg(feature = "plus")]
         shared_remote_status,
         #[cfg(feature = "plus")]
         lan_cmd_busy,
         #[cfg(feature = "plus")]
         lan_reload_pending: false,
         #[cfg(feature = "plus")]
         last_synced_lan_target: None,
         #[cfg(feature = "plus")]
         lan_session_saw_remote_rpc: false,
         #[cfg(feature = "plus")]
         secondary_state: Arc::new(Mutex::new(crate::runtime::SecondaryControlState::default())),
         #[cfg(feature = "plus")]
         secondary_server: None,
         #[cfg(feature = "plus")]
         secondary_server_sig: None,
         #[cfg(feature = "plus")]
         active_secondary_rpc_backend: crate::config::RpcBackendKind::default(),
     }
 }

 fn sync_backend_exes(&self) {
     if let Ok(mut g) = self.shared_comp_ports.lock() {
         *g = self
             .cfg
             .companion_services
             .iter()
             .map(|s| crate::runtime::CompanionProbe {
                 port: s.check_port,
                 process_name: s.check_process.clone(),
             })
             .collect();
     }
     if let Ok(mut g) = self.shared_api_target.lock() {
         *g = (self.cfg.server_host.clone(), self.cfg.server_port);
     }
     if let Ok(mut g) = self.shared_rpc_target.lock() {
         *g = self.cfg.secondary_node.rpc_endpoint();
     }
 }

 fn reload_help(&mut self) {
     self.help_map =
         Self::load_help_with_fallback(&self.cfg.help_md_path, self.patch.embedded_help_md);
     self.status_msg = format!("Reloaded help notes from {}", self.cfg.help_md_path);
 }

 fn push_error(&mut self, err: String) {
     let num = if let Ok(mut logs) = self.error_logs.lock() {
         let n = logs.len() + 1;
         logs.push(format!("[ERR #{n}] {err}"));
         n
     } else {
         1
     };
     self.show_error_log = true;
     self.status_msg = format!("Error #{num} logged — open Error Log below.");
 }

 fn save_now(&mut self, note: &str) {
     self.sync_backend_exes();
     match self.cfg.save() {
         Ok(()) => {
             self.saved_cfg = self.cfg.clone();
             match sync_live_llama_swap_yaml_with_overrides(&self.cfg, &self.session_initial_pid) {
                 Ok(true) => {
                     self.status_msg = format!("{note} (Synced live llama-swap.yaml)");
                 }
                 Ok(false) => {
                     self.status_msg = note.to_string();
                 }
                 Err(e) => {
                     self.status_msg = format!("{note} (Live YAML sync skipped: {e})");
                 }
             }
         }
         Err(e) => self.push_error(format!("Config save failed: {e}")),
     }
 }

    fn current_procs(&self) -> ProcStatus {
        self.shared_status.lock().map(|g| *g).unwrap_or_default()
    }

    fn set_procs(&self, s: ProcStatus) {
        if let Ok(mut g) = self.shared_status.lock() {
            *g = s;
        }
    }

    pub(super) fn current_telemetry(&self) -> crate::runtime::TelemetrySnapshot {
        self.shared_telemetry
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub(super) fn active_session_initial_pid(&self, set_id: &str) -> Option<&str> {
        self.session_initial_pid.get(set_id).map(|s| s.as_str())
    }

    pub(super) fn stop_all_services(
        &mut self,
        ctx: &egui::Context,
        procs: &mut ProcStatus,
        msg: &str,
    ) {
        stop_tracked_backend();
        runtime::stop_tracked_rpc_server();
        runtime::stop_tracked_frontend();
        runtime::stop_tracked_mcpo();
        if cfg!(feature = "plus") {
            for (ci, svc) in self.cfg.companion_services.iter().enumerate() {
                if svc.enabled
                    && ci < procs.companion_running.len()
                    && procs.companion_running[ci]
                {
                    let _ = runtime::stop_companion_service(svc);
                }
            }
        }
        if self
            .show_llama_console
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            ctx.send_viewport_cmd_to(llama_vp_id(), egui::ViewportCommand::Close);
            ctx.request_repaint_of(llama_vp_id());
        }
        if self
            .show_owu_console
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            ctx.send_viewport_cmd_to(owu_vp_id(), egui::ViewportCommand::Close);
            ctx.request_repaint_of(owu_vp_id());
        }
        self.loaded_label = None;
        self.backend_last_activity = None;
        #[cfg(feature = "plus")]
        {
            self.lan_session_saw_remote_rpc = false;
        }
        self.clear_active_rpc_session();
        if let Ok(mut g) = self.shared_telemetry.lock() {
            g.running_models.clear();
            g.swap_reachable = false;
        }
        *procs = ProcStatus::default();
        self.set_procs(*procs);
        self.status_msg = msg.to_string();
    }

    pub(super) fn has_active_rpc_session(&self) -> bool {
        self.active_rpc_session.is_some()
    }

    pub(super) fn clear_active_rpc_session(&mut self) {
        self.active_rpc_session = None;
        #[cfg(feature = "plus")]
        {
            self.rpc_session_initial_uses_rpc = false;
            self.rpc_preload_grace_until = None;
        }
        self.rpc_console_cursor = self
            .llama_console
            .lock()
            .map(|c| c.total_lines)
            .unwrap_or(0);
    }

    fn set_cached_rpc_online(&self, ep: Option<String>, online: Option<bool>) {
        if let Ok(mut g) = self.shared_telemetry.lock() {
            g.rpc_endpoint = ep;
            g.rpc_online = online;
        }
    }

    pub(super) fn record_single_rpc_session(
        &mut self,
        profile: &crate::config::ModelProfile,
        rpc_endpoint: Option<&str>,
    ) {
        if !self.cfg.profile_needs_rpc(profile) {
            self.clear_active_rpc_session();
            return;
        }
        #[cfg(feature = "plus")]
        {
            self.rpc_session_initial_uses_rpc = rpc_endpoint.is_some();
            self.rpc_preload_grace_until = None;
        }
        self.rpc_console_cursor = self
            .llama_console
            .lock()
            .map(|c| c.total_lines)
            .unwrap_or(0);
        if let Some(ep) = rpc_endpoint {
            self.set_cached_rpc_online(Some(ep.to_string()), Some(true));
            self.active_rpc_session = Some(ActiveRpcSession {
                endpoint: ep.to_string(),
                kind: ActiveRpcKind::Single {
                    profile_id: profile.id.clone(),
                    profile_name: profile.name.clone(),
                    policy: self.cfg.effective_rpc_policy(&profile.single),
                },
            });
        } else {
            if profile.single.use_rpc
                && let Some(cfg_ep) = self.cfg.secondary_node.rpc_endpoint()
            {
                self.set_cached_rpc_online(Some(cfg_ep), Some(false));
            }
            self.active_rpc_session = None;
        }
    }

    pub(super) fn record_set_rpc_session(
        &mut self,
        set: &crate::config::RoutingSet,
        rpc_endpoint: Option<&str>,
    ) {
        self.rpc_console_cursor = self
            .llama_console
            .lock()
            .map(|c| c.total_lines)
            .unwrap_or(0);
        #[cfg(feature = "plus")]
        {
            let init_pid = self.active_session_initial_pid(&set.id).map(str::to_string);
            let init_uses_rpc = set
                .effective_initial_pid(init_pid.as_deref())
                .and_then(|pid| self.cfg.find_profile(pid))
                .is_some_and(|p| self.cfg.profile_needs_rpc(p));
            self.rpc_session_initial_uses_rpc = init_uses_rpc && rpc_endpoint.is_some();
            self.rpc_preload_grace_until = if self.rpc_session_initial_uses_rpc {
                Some(std::time::Instant::now() + Duration::from_secs(12))
            } else {
                None
            };
        }
        if let Some(ep) = rpc_endpoint {
            self.set_cached_rpc_online(Some(ep.to_string()), Some(true));
            let mut has_strict = false;
            let mut has_paired = false;
            for pid in &set.profile_ids {
                if let Some(p) = self.cfg.find_profile(pid)
                    && self.cfg.profile_needs_rpc(p)
                {
                    match self.cfg.effective_rpc_policy(&p.single) {
                        crate::config::ProfileRpcPolicy::Strict => has_strict = true,
                        crate::config::ProfileRpcPolicy::PairedFallback => has_paired = true,
                        crate::config::ProfileRpcPolicy::Auto => {}
                    }
                }
            }
            self.active_rpc_session = Some(ActiveRpcSession {
                endpoint: ep.to_string(),
                kind: ActiveRpcKind::RoutingSet {
                    set_id: set.id.clone(),
                    set_name: set.name.clone(),
                    has_strict,
                    has_paired,
                },
            });
        } else {
            let any_rpc = set
                .profile_ids
                .iter()
                .filter_map(|pid| self.cfg.find_profile(pid))
                .any(|p| p.single.use_rpc);
            if any_rpc
                && let Some(cfg_ep) = self.cfg.secondary_node.rpc_endpoint()
            {
                self.set_cached_rpc_online(Some(cfg_ep), Some(false));
            }
            self.active_rpc_session = None;
        }
    }

    fn is_rpc_disconnect_line(line: &str) -> bool {
        let low = line.to_ascii_lowercase();
        if low.starts_with("[rpc") {
            return false;
        }
        let mentions_rpc = low.contains("rpc") || low.contains("ggml_backend_rpc");
        let mentions_sock_err = low.contains("failed to connect")
            || low.contains("cannot connect")
            || low.contains("connection refused")
            || low.contains("connection reset")
            || low.contains("broken pipe")
            || low.contains("recv failed")
            || low.contains("send failed")
            || low.contains("failed to send")
            || low.contains("failed to recv")
            || low.contains("socket error")
            || low.contains("peer closed")
            || low.contains("disconnected");
        (mentions_rpc && mentions_sock_err)
            || low.contains("failed to connect to rpc")
            || low.contains("ggml_backend_rpc: failed")
    }

    fn handle_mid_session_rpc_monitor(
        &mut self,
        ctx: &egui::Context,
        procs: &mut ProcStatus,
    ) {
        // Rehydrate active RPC session if the app restarted while an RPC engine was already running
        if procs.llama
            && self.active_rpc_session.is_none()
            && let Some(info) = active_backend_info()
            && !info.rpc_endpoint.trim().is_empty()
        {
            if !info.routing_set_id.is_empty() {
                if let Some(set) = self
                    .cfg
                    .routing_sets
                    .iter()
                    .find(|s| s.id == info.routing_set_id)
                    .cloned()
                {
                    self.record_set_rpc_session(&set, Some(&info.rpc_endpoint));
                }
            } else if !info.profile_id.is_empty()
                && let Some(prof) = self.cfg.find_profile(&info.profile_id).cloned()
            {
                self.record_single_rpc_session(&prof, Some(&info.rpc_endpoint));
            }
        }

        let Some(session) = self.active_rpc_session.clone() else {
            return;
        };

        // Event-driven disconnect detection: inspect only new backend console lines or unexpected exit.
        // Never periodically poll ggml-rpc-server while a model is loading or running.
        let mut saw_rpc_error = false;
        if let Ok(console) = self.llama_console.lock()
            && console.total_lines > self.rpc_console_cursor
        {
            let delta = (console.total_lines - self.rpc_console_cursor) as usize;
            let take_n = delta.min(console.lines.len());
            let start_idx = console.lines.len().saturating_sub(take_n);
            for line in console.lines.iter().skip(start_idx) {
                if Self::is_rpc_disconnect_line(line) {
                    saw_rpc_error = true;
                    break;
                }
            }
            self.rpc_console_cursor = console.total_lines;
        }

        #[cfg(feature = "plus")]
        let lan_rpc_dropped = if self.cfg.secondary_node.role == crate::config::NodeRole::Primary {
            let remote_in_rpc = self
                .shared_remote_status
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.mode == crate::config::SecondaryMode::Rpc))
                .unwrap_or(false);
            if remote_in_rpc {
                self.lan_session_saw_remote_rpc = true;
                false
            } else {
                self.lan_session_saw_remote_rpc
            }
        } else {
            false
        };
        #[cfg(not(feature = "plus"))]
        let lan_rpc_dropped = false;

        let unexpected_exit = !procs.llama;
        if !saw_rpc_error && !unexpected_exit && !lan_rpc_dropped {
            return;
        }

        // Single confirmation probe only AFTER an actual error or unexpected exit
        let still_online = crate::runtime::probe_tcp_endpoint(
            &session.endpoint,
            crate::runtime::RPC_PROBE_TIMEOUT_MS,
        );
        if still_online {
            if unexpected_exit {
                self.clear_active_rpc_session();
            }
            return;
        }

        self.set_cached_rpc_online(Some(session.endpoint.clone()), Some(false));
        self.clear_active_rpc_session();
        let ep = session.endpoint;

            match session.kind {
                ActiveRpcKind::Single {
                    profile_id,
                    profile_name,
                    policy,
                } => match policy {
                    crate::config::ProfileRpcPolicy::Strict => {
                        stop_tracked_backend();
                        self.loaded_label = None;
                        procs.llama = false;
                        self.set_procs(*procs);
                        let msg = format!(
                            "Unloaded '{profile_name}': RPC node {ep} disconnected (Strict policy)."
                        );
                        self.push_error(msg.clone());
                        self.status_msg = msg;
                    }
                    crate::config::ProfileRpcPolicy::PairedFallback
                    | crate::config::ProfileRpcPolicy::Auto => {
                        if let Some(prof) = self.cfg.find_profile(&profile_id).cloned() {
                            match launch_single_profile_detailed(
                                &self.cfg,
                                &prof,
                                Some(false),
                                Arc::clone(&self.llama_console),
                                Arc::clone(&self.error_logs),
                                console_notifier(ctx.clone(), llama_vp_id()),
                            ) {
                                Ok(out) => {
                                    self.loaded_label = Some(format!(
                                        "{} [Local Failover]",
                                        out.launched_profile_name
                                    ));
                                    procs.llama = true;
                                    self.set_procs(*procs);
                                    self.status_msg = if out.used_paired_fallback {
                                        format!(
                                            "RPC node {ep} disconnected — failed over '{profile_name}' to paired local twin '{}'.",
                                            out.launched_profile_name
                                        )
                                    } else {
                                        format!(
                                            "RPC node {ep} disconnected — reloaded '{profile_name}' locally (--rpc stripped)."
                                        )
                                    };
                                }
                                Err(e) => {
                                    stop_tracked_backend();
                                    self.loaded_label = None;
                                    procs.llama = false;
                                    self.set_procs(*procs);
                                    self.push_error(format!(
                                        "RPC node {ep} disconnected and local failover failed: {e}"
                                    ));
                                }
                            }
                        } else {
                            stop_tracked_backend();
                            self.loaded_label = None;
                            procs.llama = false;
                            self.set_procs(*procs);
                            self.status_msg =
                                format!("Unloaded '{profile_name}': RPC node {ep} disconnected.");
                        }
                    }
                },
                ActiveRpcKind::RoutingSet {
                    set_id,
                    set_name,
                    has_strict,
                    has_paired,
                } => {
                    if has_strict {
                        stop_tracked_backend();
                        self.loaded_label = None;
                        procs.llama = false;
                        self.set_procs(*procs);
                        let msg = format!(
                            "Unloaded Routing Set '{set_name}': RPC node {ep} disconnected (Strict RPC profile in set)."
                        );
                        self.push_error(msg.clone());
                        self.status_msg = msg;
                    } else if let Some(set) =
                        self.cfg.routing_sets.iter().find(|s| s.id == set_id).cloned()
                    {
                        let init_pid = self
                            .active_session_initial_pid(&set.id)
                            .map(str::to_string);
                        match launch_routing_set_detailed(
                            &self.cfg,
                            &set,
                            init_pid.as_deref(),
                            Some(false),
                            Arc::clone(&self.llama_console),
                            Arc::clone(&self.error_logs),
                            console_notifier(ctx.clone(), llama_vp_id()),
                        ) {
                            Ok(_) => {
                                self.loaded_label = Some(format!(
                                    "Routing Set: {} [{} \u{2022} Local Failover]",
                                    set.name, set.mode
                                ));
                                procs.llama = true;
                                self.set_procs(*procs);
                                self.status_msg = if has_paired {
                                    format!(
                                        "RPC node {ep} disconnected — reloaded '{set_name}' with paired local twins."
                                    )
                                } else {
                                    format!(
                                        "RPC node {ep} disconnected — reloaded '{set_name}' locally (--rpc stripped)."
                                    )
                                };
                            }
                            Err(e) => {
                                stop_tracked_backend();
                                self.loaded_label = None;
                                procs.llama = false;
                                self.set_procs(*procs);
                                self.push_error(format!(
                                    "RPC node {ep} disconnected and set failover failed: {e}"
                                ));
                            }
                        }
                    }
                }
        }
    }

    fn handle_direct_auto_unload(&mut self, procs: &mut ProcStatus) -> Option<u32> {
        if !procs.llama {
            self.backend_last_activity = None;
            return None;
        }
        let cur_lines = self
            .llama_console
            .lock()
            .map(|c| c.total_lines)
            .unwrap_or(self.idle_console_cursor);
        let now = std::time::Instant::now();
        if self.backend_last_activity.is_none() || cur_lines != self.idle_console_cursor {
            self.idle_console_cursor = cur_lines;
            self.backend_last_activity = Some(now);
        }

        // llama-swap natively enforces per-model `ttl:` while keeping the router alive.
        let is_llama_swap = active_backend_info()
            .map(|info| info.routing_mode == "llama_swap")
            .unwrap_or(false);
        if is_llama_swap || self.cfg.use_external_cmd_windows {
            return None;
        }

        let limit_secs = self.cfg.effective_auto_unload_seconds();
        if limit_secs == 0 {
            return None;
        }

        let elapsed = self
            .backend_last_activity
            .map(|t| now.saturating_duration_since(t).as_secs())
            .unwrap_or(0);
        if elapsed >= u64::from(limit_secs) {
            stop_tracked_backend();
            self.loaded_label = None;
            self.clear_active_rpc_session();
            self.backend_last_activity = None;
            procs.llama = false;
            self.set_procs(*procs);
            self.status_msg = format!(
                "Auto-unloaded engine after {} idle.",
                format_mm_ss(limit_secs)
            );
            return None;
        }
        Some(limit_secs.saturating_sub(elapsed as u32))
    }

    pub(super) fn trigger_soft_unload(&mut self, source_tag: &str) {
        match runtime::soft_unload_llama_swap(&self.cfg.server_host, self.cfg.server_port) {
            Ok(()) => {
                #[cfg(feature = "plus")]
                {
                    self.rpc_preload_grace_until = None;
                }
                if let Ok(mut g) = self.shared_telemetry.lock() {
                    g.running_models.clear();
                }
                self.status_msg = format!("Sent Soft Unload{source_tag} — VRAM freeing.");
            }
            Err(e) => self.push_error(format!("Soft Unload{source_tag} failed: {e}")),
        }
    }

    pub(super) fn trigger_rpc_probe(&mut self, ctx: &egui::Context) {
        let Some(ep) = self.cfg.secondary_node.rpc_endpoint() else {
            self.status_msg =
                "Secondary RPC is not configured — enable and set Host/Port in Edit Mode -> SETUP."
                    .to_string();
            return;
        };
        if self
            .rpc_checking
            .swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            return;
        }
        if let Ok(mut g) = self.shared_rpc_target.lock() {
            *g = Some(ep.clone());
        }
        let label = self.cfg.secondary_node.label.trim().to_string();
        let display_name = if label.is_empty() {
            "Secondary Node".to_string()
        } else {
            label
        };
        self.status_msg = format!("Probing RPC on {display_name} ({ep})...");

        let tele = Arc::clone(&self.shared_telemetry);
        let checking = Arc::clone(&self.rpc_checking);
        let note_slot = Arc::clone(&self.shared_probe_note);
        let repaint_ctx = ctx.clone();

        thread::spawn(move || {
            let ok = runtime::probe_tcp_endpoint(&ep, 350);
            if let Ok(mut g) = tele.lock() {
                g.rpc_endpoint = Some(ep.clone());
                g.rpc_online = Some(ok);
            }
            let msg = if ok {
                format!("RPC Online — {display_name} ({ep}) is reachable.")
            } else {
                format!("RPC Offline — {display_name} ({ep}) unreachable (350ms probe).")
            };
            if let Ok(mut n) = note_slot.lock() {
                *n = Some(msg);
            }
            checking.store(false, std::sync::atomic::Ordering::Relaxed);
            repaint_ctx.request_repaint_of(egui::ViewportId::ROOT);
        });
    }
}

impl eframe::App for ControlCenterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let want_sig = (self.cfg.theme_mode, self.cfg.accent_rgb, self.edit_mode);
        if want_sig != self.applied_theme_sig {
            apply_app_theme(
                ui.ctx(),
                self.cfg.theme_mode,
                self.cfg.accent_rgb,
                self.edit_mode,
            );
            self.applied_theme_sig = want_sig;
        }

        let pal = palette_for(self.cfg.theme_mode, self.cfg.accent_rgb, self.edit_mode);
        let is_light = self.cfg.theme_mode == ThemeMode::Light;

        // SEPARATE NATIVE CONSOLE VIEWPORTS
        render_console_viewport(
            ui.ctx(),
            llama_vp_id(),
            "Engine / llama-swap — Live Console",
            pal.accent,
            Arc::clone(&self.show_llama_console),
            Arc::clone(&self.llama_console),
            Arc::clone(&self.shared_status),
            true,
        );
        render_console_viewport(
            ui.ctx(),
            owu_vp_id(),
            "Open WebUI — Live Console",
            egui::Color32::from_rgb(52, 211, 153),
            Arc::clone(&self.show_owu_console),
            Arc::clone(&self.owu_console),
            Arc::clone(&self.shared_status),
            false,
        );

        if let Ok(mut note) = self.shared_probe_note.lock()
            && let Some(msg) = note.take()
        {
            self.status_msg = msg;
        }

        // Auto-probe all configured engine binaries once on startup so version badges stay fresh after updates
        static STARTUP_ENGINE_PROBE_DONE: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if !STARTUP_ENGINE_PROBE_DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let bg_ctx = ui.ctx().clone();
            let notify: crate::runtime::UiNotifier = std::sync::Arc::new(move |_| {
                bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
            });
            for fam in &self.cfg.engine_families {
                for ver in &fam.versions {
                    let exists = if ver.dir_path.trim().is_empty() {
                        std::path::Path::new(ver.exe_name.trim()).exists()
                    } else {
                        std::path::Path::new(ver.dir_path.trim())
                            .join(ver.exe_name.trim())
                            .exists()
                    };
                    if exists {
                        crate::runtime::trigger_engine_probe_async(
                            fam.id.clone(),
                            ver.id.clone(),
                            ver.dir_path.clone(),
                            ver.exe_name.clone(),
                            Arc::clone(&notify),
                        );
                    }
                }
            }
        }

        // Drain completed engine probes globally (works from both Setup and Profile Inspector)
        for res in crate::runtime::drain_engine_probe_outcomes() {
            if let Some(err) = res.error {
                self.status_msg = format!("Engine version check failed: {err}");
            } else {
                let flag_n = res.probed_flags.len();
                let mut label_for_msg = res.version_id.clone();
                if let Some(ver) = self
                    .cfg
                    .find_engine_version_mut(&res.family_id, &res.version_id)
                {
                    label_for_msg = ver.version_label.clone();
                    ver.detected_version = res.detected_version.clone();
                    ver.probed_flags = res.probed_flags.clone();
                }
                if let Some(sver) = self
                    .saved_cfg
                    .find_engine_version_mut(&res.family_id, &res.version_id)
                {
                    sver.detected_version = res.detected_version.clone();
                    sver.probed_flags = res.probed_flags;
                }
                let ver_tag = if res.detected_version.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", res.detected_version)
                };
                self.status_msg = format!("Checked '{label_for_msg}' — {flag_n} flags{ver_tag}");
            }
        }

        let mut procs = self.current_procs();
        if !procs.llama {
            self.loaded_label = None;
        }
        self.handle_mid_session_rpc_monitor(ui.ctx(), &mut procs);
        let direct_idle_rem = self.handle_direct_auto_unload(&mut procs);

        #[cfg(feature = "plus")]
        self.sync_lan_orchestration(ui.ctx(), &mut procs);

        // SYSTEM TRAY ACTIONS & CLOSE-TO-TRAY INTERCEPT
        for action in self.tray.poll_actions() {
            match action {
                TrayAction::Show => {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::OpenBrowser => {
                    platform::open_url(&self.cfg.effective_frontend_url());
                }
                TrayAction::SoftUnload => {
                    self.trigger_soft_unload(" via tray");
                }
                TrayAction::StopAll => {
                    self.stop_all_services(
                        ui.ctx(),
                        &mut procs,
                        "Stopped all services & closed consoles via tray.",
                    );
                }
                #[cfg(feature = "plus")]
                TrayAction::SecondaryStandby => {
                    self.send_primary_mode_cmd(ui.ctx(), "/mode/standby", None, "Standby");
                }
                #[cfg(feature = "plus")]
                TrayAction::SecondaryPeer => {
                    self.send_primary_mode_cmd(ui.ctx(), "/mode/peer", None, "Peer");
                }
                #[cfg(feature = "plus")]
                TrayAction::SecondaryRpc => {
                    self.send_primary_mode_cmd(ui.ctx(), "/mode/rpc", None, "RPC");
                }
                TrayAction::Quit => {
                    self.allow_close = true;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if self.cfg.minimize_to_tray
            && !self.allow_close
            && self.tray.is_active()
            && ui.ctx().input(|i| i.viewport().close_requested())
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let err_count = self.error_logs.lock().map(|l| l.len()).unwrap_or(0);
        let edit_mode = self.edit_mode;

        // RIGHT-SIDE TABBED DRAWER (HELP | CODE / YAML)
        let drawer_init_pid = self
            .cfg
            .routing_sets
            .get(self.cfg.selected_set_idx)
            .and_then(|s| self.session_initial_pid.get(&s.id).map(|id| id.as_str()));
        let tele_tick = self.current_telemetry();
        if tele_tick.poll_seq != self.last_tele_seq {
            self.last_tele_seq = tele_tick.poll_seq;
            if let Some(ref gpu) = tele_tick.gpu_vram {
                push_telemetry_sample(&mut self.vram_history, gpu.usage_ratio() as f32, 24);
                if let Some(sh_used) = gpu.shared_used_mib {
                    let sh_ratio = if let Some(st) = gpu.shared_total_mib.filter(|&v| v > 0) {
                        sh_used as f32 / st as f32
                    } else {
                        sh_used as f32 / 4096.0
                    };
                    push_telemetry_sample(&mut self.shared_history, sh_ratio, 24);
                }
            }
            if !self.cfg.theme_user_override {
                let want_mode = self
                    .cfg
                    .effective_theme_mode(platform::detect_system_prefers_light());
                if want_mode != self.cfg.theme_mode {
                    self.cfg.theme_mode = want_mode;
                    self.cfg.accent_rgb = self.cfg.accent_for_theme(want_mode);
                    self.saved_cfg.theme_mode = want_mode;
                    self.saved_cfg.accent_rgb = self.cfg.accent_rgb;
                }
            }
            #[cfg(feature = "plus")]
            if let Some(rem) = self.current_remote_status() {
                if rem.vram_total_mib > 0 {
                    let r_ratio =
                        (rem.vram_used_mib as f32 / rem.vram_total_mib as f32).clamp(0.0, 1.0);
                    push_telemetry_sample(&mut self.remote_vram_history, r_ratio, 24);
                }
                if let Some(su) = rem.shared_used_mib {
                    let s_ratio = if let Some(st) = rem.shared_total_mib.filter(|&v| v > 0) {
                        su as f32 / st as f32
                    } else {
                        su as f32 / 4096.0
                    };
                    push_telemetry_sample(&mut self.remote_shared_history, s_ratio, 24);
                }
            } else {
                self.remote_vram_history.clear();
                self.remote_shared_history.clear();
            }
        }
        let live_rpc_online = tele_tick.rpc_online;
        let drawer_out = render_right_drawer(
            ui,
            pal,
            &self.cfg,
            &self.saved_cfg,
            &self.help_map,
            &mut self.right_drawer,
            &mut self.code_scope,
            &mut self.live_code_select_mode,
            &mut self.copied_code_at,
            drawer_init_pid,
            live_rpc_online,
        );
        if drawer_out.reload_help {
            self.reload_help();
        }
        if let Some(msg) = drawer_out.status_msg {
            self.status_msg = msg;
        }

        // COLLAPSIBLE LEFT HAMBURGER MENU (100% hidden when closed; real egui::Panel::left when open)
        let nav_in = NavRailInput {
            active_view: self.active_view,
            expanded: self.nav_expanded,
            edit_mode,
            show_plain_hints: self.show_plain_hints,
            right_drawer: self.right_drawer,
            auto_unload_enabled: self.cfg.auto_unload_enabled,
            auto_unload_seconds: self.cfg.auto_unload_seconds,
            auto_unload_remaining_secs: direct_idle_rem,
        };
        let nav_act = render_hamburger_drawer(ui, pal, &nav_in, &mut self.auto_unload_draft);
        if nav_act.close_menu {
            self.nav_expanded = false;
        }
        if let Some(v) = nav_act.select_view {
            self.active_view = v;
        }
        if nav_act.toggle_edit_mode {
            self.edit_mode = !self.edit_mode;
            self.status_msg = if self.edit_mode {
                "Edit Mode UNLOCKED — edit Routing Sets, Families, Sub-Profiles, Engines & paths."
                    .to_string()
            } else {
                "Edit Mode LOCKED — back to clean Daily Mode.".to_string()
            };
        }
        if nav_act.toggle_hints {
            self.show_plain_hints = !self.show_plain_hints;
        }
        if nav_act.toggle_code_drawer {
            self.right_drawer = if self.right_drawer == Some(RightDrawerTab::CodeYaml) {
                None
            } else {
                Some(RightDrawerTab::CodeYaml)
            };
        }
        if nav_act.toggle_help_drawer && cfg!(feature = "plus") {
            self.right_drawer = if self.right_drawer == Some(RightDrawerTab::Help) {
                None
            } else {
                Some(RightDrawerTab::Help)
            };
        }
        if let Some((enabled, secs)) = nav_act.save_auto_unload {
            self.cfg.auto_unload_enabled = enabled;
            self.cfg.auto_unload_seconds = secs;
            self.auto_unload_draft = AutoUnloadDraft::from_config(enabled, secs);
            if procs.llama {
                self.backend_last_activity = Some(std::time::Instant::now());
            }
            let note = if enabled && secs > 0 {
                format!("Auto-Unload enabled: {}.", format_mm_ss(secs))
            } else {
                "Auto-Unload disabled.".to_string()
            };
            self.save_now(&note);
        }
        // MAIN CENTRAL PANEL (100% width when Hamburger Menu is closed)
        egui::CentralPanel::default().show(ui, |ui| {                        // SPLIT 2-STRIP HEADER (CONTROLS STRIP + TELEMETRY/NODE/TOOLS STRIP)
                        procs = self.render_top_header(
                            ui,
                            pal,
                            procs,
                            err_count,
                            edit_mode,
                        );

                        // DEDICATED COMPACT STATUS BAR
                        ui.add_space(3.0);
                        let status_w = (ui.available_width() - 2.0).max(320.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(status_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_width(status_w);
                                ui.set_max_width(status_w);
                                egui::Frame::new()
                                    .fill(pal.card_bg)
                                    .stroke(egui::Stroke::new(1.0, pal.card_border))
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        let inner_w = (status_w - 26.0).max(200.0);
                                        ui.set_min_width(inner_w);
                                        ui.set_max_width(inner_w);
                                        ui.horizontal(|ui| {
                                            let st_col = if edit_mode {
                                                pal.edit_hl
                                            } else if is_light
                                                && theme::contrast_on(pal.accent)
                                                    != egui::Color32::WHITE
                                            {
                                                pal.text
                                            } else {
                                                pal.accent
                                            };
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new("STATUS")
                                                        .size(10.0)
                                                        .family(semibold_family())
                                                        .color(pal.muted),
                                                )
                                                .selectable(false),
                                            );
                                            ui.add_space(4.0);
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(&self.status_msg)
                                                        .size(11.5)
                                                        .color(st_col),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ghost_badge(
                                                        ui,
                                                        pal,
                                                        pal.accent,
                                                        self.active_view.label(),
                                                    );
                                                },
                                            );
                                        });
                                    });
                            },
                        );

                        ui.add_space(4.0);
                        let win_h = ui.ctx().content_rect().height().max(620.0);
                        let log_reserve = if self.show_error_log {
                            (win_h * 0.20).clamp(145.0, 260.0)
                        } else {
                            0.0
                        };
                        let avail_height = (ui.available_height() - log_reserve - 2.0).max(200.0);
                        let loaded_col = if is_light {
                            egui::Color32::from_rgb(14, 124, 78)
                        } else {
                            egui::Color32::from_rgb(52, 211, 153)
                        };
                        let unloaded_col = if is_light {
                            egui::Color32::from_rgb(168, 98, 8)
                        } else {
                            egui::Color32::from_rgb(251, 191, 36)
                        };

                        // ACTIVE VIEW ROUTING
                        match self.active_view {
                            // =========================================================
                            // MAIN DASHBOARD:
                            //   TOP: FULL-WIDTH LAUNCH DECK + ROUTING SETS STRIP
                            //   BOTTOM: 25% MODEL GROUPS ACCORDION | 75% PROFILE INSPECTOR
                            // =========================================================
                            AppView::Dashboard => {
                                let full_w = (ui.available_width() - 2.0).max(520.0);
                                let tele_now = self.current_telemetry();
                                let mut set_out = sidebar::SidebarOutcome::default();

                                // LIVE PERCENTAGE-BASED VERTICAL SPLIT: TOP DECK (DEFAULT 34% DAILY / 42% EDIT, UNCAPPED TO FULL SCREEN)
                                let dash_panel_rect = ui.max_rect();
                                let dash_body_top = ui.cursor().top();
                                let dash_body_h = (dash_panel_rect.bottom() - dash_body_top - log_reserve - 2.0)
                                    .max(260.0);
                                let min_deck_h = if edit_mode { 160.0_f32 } else { 125.0_f32 };
                                let max_deck_h = (dash_body_h - 190.0).max(min_deck_h);
                                let cur_deck_ratio = if edit_mode {
                                    self.deck_ratio_edit
                                } else {
                                    self.deck_ratio_daily
                                };
                                let deck_h = (dash_body_h * cur_deck_ratio)
                                    .floor()
                                    .clamp(min_deck_h, max_deck_h);
                                let (_, deck_rect) = ui.allocate_space(egui::vec2(full_w, deck_h));

                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(deck_rect)
                                        .layout(egui::Layout::top_down(egui::Align::Min)),
                                    |ui| {
                                        let card_shadow = if pal.is_oled {
                                            egui::Shadow::NONE
                                        } else {
                                            egui::Shadow {
                                                offset: [0, 2],
                                                blur: 8,
                                                spread: 0,
                                                color: pal.shadow_color,
                                            }
                                        };
                                        let deck_inner_h = (deck_h - 14.0).max(88.0);
                                        let launch_card = egui::Frame::NONE
                                            .fill(pal.card_bg)
                                            .stroke(egui::Stroke::new(1.0, pal.card_border))
                                            .corner_radius(egui::CornerRadius::same(9))
                                            .inner_margin(egui::Margin::symmetric(9, 6))
                                            .shadow(card_shadow)
                                            .show(ui, |ui| {
                                            let d_in = (full_w - 18.0).max(240.0);
                                            let deck_top = ui.cursor().top();
                                            let deck_bottom = deck_top + deck_inner_h;
                                            ui.set_min_width(d_in);
                                            ui.set_max_width(d_in);
                                            ui.set_min_height(deck_inner_h);
                                            ui.set_max_height(deck_inner_h);

                                            ui.horizontal_wrapped(|ui| {
                                                let active_set_name = self
                                                    .cfg
                                                    .routing_sets
                                                    .get(self.cfg.selected_set_idx)
                                                    .map(|s| s.name.clone())
                                                    .unwrap_or_else(|| "Set".to_string());

                                                if widgets::hero_launch_button(
                                                    ui,
                                                    pal,
                                                    &format!("LAUNCH SET: {active_set_name}"),
                                                )
                                                .clicked()
                                                {
                                                    self.sync_backend_exes();
                                                    if let Some(set) = self
                                                        .cfg
                                                        .routing_sets
                                                        .get(self.cfg.selected_set_idx)
                                                        .cloned()
                                                    {
                                                        let init_pid = self
                                                            .active_session_initial_pid(&set.id)
                                                            .map(str::to_string);
                                                        #[cfg(feature = "plus")]
                                                        let (rpc_hint, woke_rpc) = self.ensure_secondary_rpc_ready_for_set(
                                                            &set,
                                                            init_pid.as_deref(),
                                                        );
                                                        #[cfg(not(feature = "plus"))]
                                                        let rpc_hint: Option<bool> = None;
                                                        match launch_routing_set_detailed(
                                                            &self.cfg,
                                                            &set,
                                                            init_pid.as_deref(),
                                                            rpc_hint,
                                                            Arc::clone(&self.llama_console),
                                                            Arc::clone(&self.error_logs),
                                                            console_notifier(
                                                                ui.ctx().clone(),
                                                                llama_vp_id(),
                                                            ),
                                                        ) {
                                                            Ok(out) => {
                                                                self.loaded_label = Some(format!(
                                                                    "Routing Set: {} [{}]",
                                                                    set.name, set.mode
                                                                ));
                                                                self.record_set_rpc_session(
                                                                    &set,
                                                                    out.rpc_endpoint.as_deref(),
                                                                );
                                                                #[cfg(feature = "plus")]
                                                                if woke_rpc && out.rpc_endpoint.is_none() {
                                                                    self.send_secondary_auto_standby(ui.ctx());
                                                                }
                                                                procs.llama = true;
                                                                self.set_procs(procs);
                                                                self.status_msg = if out
                                                                    .used_paired_fallback
                                                                {
                                                                    format!(
                                                                        "Launched '{}' ({} models) — RPC offline, paired local twins active.",
                                                                        set.name,
                                                                        set.profile_ids.len()
                                                                    )
                                                                } else {
                                                                    format!(
                                                                        "Launched Routing Set '{}' ({} linked models).",
                                                                        set.name,
                                                                        set.profile_ids.len()
                                                                    )
                                                                };
                                                            }
                                                            Err(e) => {
                                                                #[cfg(feature = "plus")]
                                                                if woke_rpc {
                                                                    self.send_secondary_auto_standby(ui.ctx());
                                                                }
                                                                self.push_error(e);
                                                            }
                                                        }
                                                    }
                                                }

                                                let direct_btn = egui::Button::new(
                                                    egui::RichText::new("Load Selected")
                                                        .size(11.0)
                                                        .family(semibold_family())
                                                        .color(pal.btn_idle_text),
                                                )
                                                .fill(pal.btn_idle)
                                                .corner_radius(egui::CornerRadius::same(7));
                                                if ui
                                                    .add_sized([102.0, 25.0], direct_btn)
                                                    .on_hover_text(
                                                        "Launch the currently selected sub-profile directly without llama-swap.",
                                                    )
                                                    .clicked()
                                                {
                                                    self.sync_backend_exes();
                                                    let target = self
                                                        .cfg
                                                        .groups
                                                        .get(self.cfg.selected_group_idx)
                                                        .and_then(|g| {
                                                            g.profiles
                                                                .get(self.cfg.selected_profile_idx)
                                                                .map(|p| {
                                                                    (
                                                                        g.model_title.clone(),
                                                                        p.clone(),
                                                                    )
                                                                })
                                                        });
                                                    if let Some((gtitle, prof)) = target {
                                                        #[cfg(feature = "plus")]
                                                        let (rpc_hint, woke_rpc) = self.ensure_secondary_rpc_ready_for_profile(&prof);
                                                        #[cfg(not(feature = "plus"))]
                                                        let rpc_hint: Option<bool> = None;
                                                        match launch_single_profile_detailed(
                                                            &self.cfg,
                                                            &prof,
                                                            rpc_hint,
                                                            Arc::clone(&self.llama_console),
                                                            Arc::clone(&self.error_logs),
                                                            console_notifier(
                                                                ui.ctx().clone(),
                                                                llama_vp_id(),
                                                            ),
                                                        ) {
                                                            Ok(out) => {
                                                                self.loaded_label = Some(format!(
                                                                    "{gtitle} -> {} [{}]",
                                                                    out.launched_profile_name,
                                                                    prof.engine_badge_name()
                                                                ));
                                                                self.record_single_rpc_session(
                                                                    &prof,
                                                                    out.rpc_endpoint.as_deref(),
                                                                );
                                                                #[cfg(feature = "plus")]
                                                                if woke_rpc && out.rpc_endpoint.is_none() {
                                                                    self.send_secondary_auto_standby(ui.ctx());
                                                                }
                                                                procs.llama = true;
                                                                self.set_procs(procs);
                                                                self.status_msg = if out
                                                                    .used_paired_fallback
                                                                {
                                                                    format!(
                                                                        "RPC offline — switched '{}' to paired local twin '{}'.",
                                                                        prof.name,
                                                                        out.launched_profile_name
                                                                    )
                                                                } else {
                                                                    format!(
                                                                        "Loaded '{gtitle}' ({}) via {}.",
                                                                        prof.name,
                                                                        prof.effective_engine_exe()
                                                                    )
                                                                };
                                                            }
                                                            Err(e) => {
                                                                #[cfg(feature = "plus")]
                                                                if woke_rpc {
                                                                    self.send_secondary_auto_standby(ui.ctx());
                                                                }
                                                                self.push_error(e);
                                                            }
                                                        }
                                                    }
                                                }

                                                let can_soft = procs.llama
                                                    && tele_now.swap_reachable
                                                    && !tele_now.running_models.is_empty();
                                                if ui
                                                    .add_enabled(
                                                        can_soft,
                                                        egui::Button::new("Soft Unload")
                                                            .corner_radius(egui::CornerRadius::same(7))
                                                            .min_size(egui::vec2(78.0, 25.0)),
                                                    )
                                                    .on_hover_text(
                                                        "Unload active llama-swap model from VRAM without stopping the router.",
                                                    )
                                                    .clicked()
                                                {
                                                    self.trigger_soft_unload("");
                                                }

                                                let unload_col =
                                                    egui::Color32::from_rgb(220, 38, 38);
                                                let unload_btn = if pal.is_oled {
                                                    egui::Button::new(
                                                        egui::RichText::new("UNLOAD")
                                                            .size(11.0)
                                                            .family(semibold_family())
                                                            .color(unload_col),
                                                    )
                                                    .fill(egui::Color32::BLACK)
                                                    .stroke(egui::Stroke::new(1.3, unload_col))
                                                    .corner_radius(egui::CornerRadius::same(7))
                                                } else {
                                                    egui::Button::new(
                                                        egui::RichText::new("UNLOAD")
                                                            .size(11.0)
                                                            .family(semibold_family())
                                                            .color(egui::Color32::WHITE),
                                                    )
                                                    .fill(egui::Color32::from_rgb(153, 27, 27))
                                                    .corner_radius(egui::CornerRadius::same(7))
                                                };
                                                if ui
                                                    .add_sized([74.0, 25.0], unload_btn)
                                                    .clicked()
                                                {
                                                    stop_tracked_backend();
                                                    self.loaded_label = None;
                                                    self.backend_last_activity = None;
                                                    self.clear_active_rpc_session();
                                                    procs.llama = false;
                                                    self.set_procs(procs);
                                                    self.status_msg =
                                                        "Engine unloaded. VRAM freed!".to_string();
                                                }

                                                if procs.llama {
                                                    ui.add_space(4.0);
                                                    ui.separator();
                                                    ui.add_space(2.0);
                                                    if tele_now.swap_reachable {
                                                        if tele_now.running_models.is_empty() {
                                                            ghost_badge(
                                                                ui,
                                                                pal,
                                                                pal.muted,
                                                                "Swap: Idle",
                                                            );
                                                        } else {
                                                            let names: Vec<&str> = tele_now
                                                                .running_models
                                                                .iter()
                                                                .map(|m| m.model.as_str())
                                                                .collect();
                                                            let joined = names.join(", ");
                                                            let badge_lbl =
                                                                format!("Live: {joined}");
                                                            let live_btn = if pal.is_oled {
                                                                egui::Button::new(
                                                                    egui::RichText::new(&badge_lbl)
                                                                        .size(11.0)
                                                                        .family(semibold_family())
                                                                        .color(loaded_col),
                                                                )
                                                                .fill(egui::Color32::BLACK)
                                                                .stroke(egui::Stroke::new(
                                                                    1.1,
                                                                    loaded_col,
                                                                ))
                                                                .corner_radius(
                                                                    egui::CornerRadius::same(7),
                                                                )
                                                                .min_size(egui::vec2(0.0, 24.0))
                                                            } else {
                                                                egui::Button::new(
                                                                    egui::RichText::new(&badge_lbl)
                                                                        .size(11.0)
                                                                        .family(semibold_family())
                                                                        .color(loaded_col),
                                                                )
                                                                .fill(
                                                                    loaded_col.gamma_multiply(0.14),
                                                                )
                                                                .stroke(egui::Stroke::new(
                                                                    1.0,
                                                                    loaded_col.gamma_multiply(0.55),
                                                                ))
                                                                .corner_radius(
                                                                    egui::CornerRadius::same(7),
                                                                )
                                                                .min_size(egui::vec2(0.0, 24.0))
                                                            };
                                                            if ui
                                                                .add(live_btn)
                                                                .on_hover_text(format!(
                                                                    "Live model loaded by llama-swap: {joined}\nClick to Soft Unload VRAM without stopping the router."
                                                                ))
                                                                .clicked()
                                                            {
                                                                self.trigger_soft_unload("");
                                                            }
                                                        }
                                                    } else if let Some(lbl) =
                                                        self.loaded_label.as_deref()
                                                    {
                                                        ghost_badge(
                                                            ui,
                                                            pal,
                                                            loaded_col,
                                                            &format!("Live: {lbl}"),
                                                        );
                                                    }
                                                }
                                            });

                                            ui.add_space(3.0);
                                            ui.separator();
                                            ui.add_space(2.0);

                                            let route_scroll_h = (deck_bottom - ui.cursor().top() - 2.0).max(40.0);
                                            egui::ScrollArea::vertical()
                                                .id_salt("cc_fullwidth_routing_scroll")
                                                .min_scrolled_height(route_scroll_h)
                                                .max_height(route_scroll_h)
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    set_out = render_routing_sets_card(
                                                        ui,
                                                        (d_in - 8.0).max(220.0),
                                                        edit_mode,
                                                        pal,
                                                        &mut self.cfg,
                                                        &mut self.saved_cfg,
                                                        &mut self.sidebar_drafts,
                                                        &mut self.session_initial_pid,
                                                        live_rpc_online,
                                                        &mut self.status_msg,
                                                    );
                                                });
                                        });
                                        if !pal.is_oled {
                                            let r = launch_card.response.rect;
                                            let y = r.top() + 1.0;
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(r.left() + 9.0, y),
                                                    egui::pos2(r.right() - 9.0, y),
                                                ],
                                                egui::Stroke::new(1.0, pal.card_top_hl),
                                            );
                                        }
                                    },
                                );

                                // DRAGGABLE VERTICAL SPLIT HANDLE (UPDATES PERCENTAGE RATIO IN REAL TIME)
                                let (split_bar_rect, split_bar_resp) = ui.allocate_exact_size(
                                    egui::vec2(full_w, 8.0),
                                    egui::Sense::click_and_drag(),
                                );
                                if split_bar_resp.hovered() || split_bar_resp.dragged() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                                }
                                if split_bar_resp.dragged() && dash_body_h > 1.0 {
                                    let delta_ratio = split_bar_resp.drag_delta().y / dash_body_h;
                                    if edit_mode {
                                        self.deck_ratio_edit =
                                            (self.deck_ratio_edit + delta_ratio).clamp(0.18, 0.58);
                                    } else {
                                        self.deck_ratio_daily =
                                            (self.deck_ratio_daily + delta_ratio).clamp(0.18, 0.58);
                                    }
                                }
                                if split_bar_resp.double_clicked() {
                                    if edit_mode {
                                        self.deck_ratio_edit = 0.42;
                                    } else {
                                        self.deck_ratio_daily = 0.34;
                                    }
                                }
                                if ui.is_rect_visible(split_bar_rect) {
                                    let active =
                                        split_bar_resp.hovered() || split_bar_resp.dragged();
                                    let grip_col = if active {
                                        if edit_mode { pal.edit_hl } else { pal.accent }
                                    } else {
                                        pal.card_border
                                    };
                                    let grip_w = if active { 76.0 } else { 44.0 };
                                    let grip = egui::Rect::from_center_size(
                                        split_bar_rect.center(),
                                        egui::vec2(grip_w, 2.5),
                                    );
                                    ui.painter().rect_filled(
                                        grip,
                                        egui::CornerRadius::same(2),
                                        grip_col,
                                    );
                                }
                                split_bar_resp.on_hover_text(
                                    "Drag to adjust vertical % split (double-click to reset)",
                                );

                                // LIVE PERCENTAGE-BASED 30% / 70% MASTER-DETAIL SPLIT (EXACT PANEL RECT, MIN TO FULL SCREEN)
                                let panel_rect = ui.max_rect();
                                let split_top = ui.cursor().top();
                                let split_h = (panel_rect.bottom() - split_top - log_reserve - 2.0)
                                    .max(180.0);
                                let col_gap = 10.0;
                                let split_w = (panel_rect.width() - 2.0).max(520.0);
                                let left_acc_w = ((split_w - col_gap) * 0.30)
                                    .floor()
                                    .clamp(240.0, (split_w - col_gap - 340.0).max(240.0));
                                let right_insp_w = (split_w - col_gap - left_acc_w).max(340.0);

                                let (_, split_rect) =
                                    ui.allocate_space(egui::vec2(split_w, split_h));
                                let left_rect = egui::Rect::from_min_size(
                                    split_rect.min,
                                    egui::vec2(left_acc_w, split_h),
                                );
                                let right_rect = egui::Rect::from_min_size(
                                    egui::pos2(
                                        split_rect.min.x + left_acc_w + col_gap,
                                        split_rect.min.y,
                                    ),
                                    egui::vec2(right_insp_w, split_h),
                                );

                                let saved_engines_snap = self.cfg.saved_engines.clone();
                                let engine_families_snap = self.cfg.engine_families.clone();
                                let global_llama_dir = self.cfg.llama_dir.clone();
                                let saved_engines_for_colors = self.cfg.saved_engines.clone();

                                let mut acc_out = sidebar::SidebarOutcome::default();
                                let mut trigger_save_msg: Option<String> = None;
                                let mut revert_requested = false;

                                // LEFT 30%: MODEL GROUPS ACCORDION
                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(left_rect)
                                        .layout(egui::Layout::top_down(egui::Align::Min)),
                                    |ui| {
                                        acc_out = render_model_groups_accordion(
                                            ui,
                                            left_acc_w,
                                            split_h,
                                            edit_mode,
                                            pal,
                                            &mut self.cfg,
                                            &mut self.saved_cfg,
                                            &mut self.sidebar_drafts,
                                            &self.scanned_models,
                                            &mut self.status_msg,
                                        );
                                    },
                                );

                                // RIGHT 70%: FULL PROFILE INSPECTOR
                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(right_rect)
                                        .layout(egui::Layout::top_down(egui::Align::Min)),
                                    |ui| {
                                        elevated_card(ui, pal, None, |ui| {
                                            let r_in = (right_insp_w - 26.0).max(240.0);
                                            let r_in_h = (split_h - 18.0).max(140.0);
                                            let insp_card_top = ui.cursor().top();
                                            let insp_card_bottom = insp_card_top + r_in_h;
                                            ui.set_min_width(r_in);
                                            ui.set_max_width(r_in);
                                            ui.set_min_height(r_in_h);
                                            ui.set_max_height(r_in_h);
                                                let g_idx = self.cfg.selected_group_idx;
                                                let p_idx = self.cfg.selected_profile_idx;
                                                let models_dir = self.cfg.models_dir.clone();
                                                let mmproj_dir =
                                                    self.cfg.effective_mmproj_dir().to_string();
                                                let mtp_dir =
                                                    self.cfg.effective_mtp_dir().to_string();
                                                let has_unsaved = self.cfg != self.saved_cfg;

                                                // STICKY INSPECTOR ACTION BAR
                                                ui.horizontal_wrapped(|ui| {
                                                    let cur_title = self
                                                        .cfg
                                                        .groups
                                                        .get(g_idx)
                                                        .map(|g| {
                                                            let pname = g
                                                                .profiles
                                                                .get(p_idx)
                                                                .map(|p| p.name.as_str())
                                                                .unwrap_or("");
                                                            format!("{} — {}", g.model_title, pname)
                                                        })
                                                        .unwrap_or_else(|| {
                                                            "Profile Inspector".to_string()
                                                        });
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(cur_title)
                                                                .size(12.5)
                                                                .family(semibold_family())
                                                                .color(pal.text),
                                                        )
                                                        .selectable(false),
                                                    );

                                                    if has_unsaved {
                                                        ghost_badge(
                                                            ui,
                                                            pal,
                                                            unloaded_col,
                                                            "Unsaved",
                                                        );
                                                    }

                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if ui
                                                                .add(
                                                                    egui::Button::new("Import")
                                                                        .min_size(egui::vec2(
                                                                            58.0, 26.0,
                                                                        )),
                                                                )
                                                                .on_hover_text(
                                                                    "Import a portable profile (.toml) into the current Model Group",
                                                                )
                                                                .clicked()
                                                                && let Some(path) =
                                                                    file_dialog_in("")
                                                                        .add_filter(
                                                                            "Profile TOML",
                                                                            &["toml", "TOML"],
                                                                        )
                                                                        .pick_file()
                                                            {
                                                                let g_title = self
                                                                    .cfg
                                                                    .groups
                                                                    .get(g_idx)
                                                                    .map(|g| g.model_title.clone())
                                                                    .unwrap_or_default();
                                                                match fs::read_to_string(&path) {
                                                                    Ok(raw) => match crate::config::ModelProfile::from_portable_toml(
                                                                        &raw,
                                                                        &self.scanned_models,
                                                                    ) {
                                                                        Ok(mut imported) => {
                                                                            let seed = if imported
                                                                                .name
                                                                                .trim()
                                                                                .is_empty()
                                                                            {
                                                                                "imported-profile"
                                                                                    .to_string()
                                                                            } else {
                                                                                format!(
                                                                                    "{g_title}-{}",
                                                                                    imported.name
                                                                                )
                                                                            };
                                                                            imported.id = self
                                                                                .cfg
                                                                                .make_unique_profile_id(
                                                                                    &seed,
                                                                                );
                                                                            let imported_name =
                                                                                imported
                                                                                    .name
                                                                                    .clone();
                                                                            if let Some(grp) = self
                                                                                .cfg
                                                                                .groups
                                                                                .get_mut(g_idx)
                                                                            {
                                                                                grp.profiles
                                                                                    .push(imported);
                                                                                self.cfg
                                                                                    .selected_profile_idx =
                                                                                    grp.profiles
                                                                                        .len()
                                                                                        - 1;
                                                                                trigger_save_msg = Some(format!(
                                                                                    "Imported portable profile '{imported_name}'."
                                                                                ));
                                                                            }
                                                                        }
                                                                        Err(e) => self.push_error(
                                                                            format!(
                                                                                "Import parse failed: {e}"
                                                                            ),
                                                                        ),
                                                                    },
                                                                    Err(e) => self.push_error(
                                                                        format!(
                                                                            "Import read failed: {e}"
                                                                        ),
                                                                    ),
                                                                }
                                                            }

                                                            if ui
                                                                .add(
                                                                    egui::Button::new("Export")
                                                                        .min_size(egui::vec2(
                                                                            58.0, 26.0,
                                                                        )),
                                                                )
                                                                .on_hover_text(
                                                                    "Export this sub-profile as a path-stripped portable .toml file",
                                                                )
                                                                .clicked()
                                                                && let Some(prof) = self
                                                                    .cfg
                                                                    .groups
                                                                    .get(g_idx)
                                                                    .and_then(|g| {
                                                                        g.profiles.get(p_idx)
                                                                    })
                                                            {
                                                                let default_name = format!(
                                                                    "{}.toml",
                                                                    crate::config::slugify(
                                                                        &prof.name
                                                                    )
                                                                );
                                                                if let Some(save_path) =
                                                                    file_dialog_in("")
                                                                        .set_file_name(
                                                                            &default_name,
                                                                        )
                                                                        .add_filter(
                                                                            "Profile TOML",
                                                                            &["toml"],
                                                                        )
                                                                        .save_file()
                                                                {
                                                                    match prof.to_portable_toml() {
                                                                        Ok(toml_body) => {
                                                                            match fs::write(
                                                                                &save_path,
                                                                                toml_body,
                                                                            ) {
                                                                                Ok(()) => {
                                                                                    self.status_msg = format!(
                                                                                        "Exported portable profile to {}",
                                                                                        save_path
                                                                                            .display()
                                                                                    );
                                                                                }
                                                                                Err(e) => self
                                                                                    .push_error(
                                                                                        format!(
                                                                                            "Export write failed: {e}"
                                                                                        ),
                                                                                    ),
                                                                            }
                                                                        }
                                                                        Err(e) => self.push_error(
                                                                            format!(
                                                                                "Export serialize failed: {e}"
                                                                            ),
                                                                        ),
                                                                    }
                                                                }
                                                            }

                                                            if ui
                                                                .add_enabled(
                                                                    has_unsaved,
                                                                    egui::Button::new("Revert")
                                                                        .min_size(egui::vec2(
                                                                            60.0, 26.0,
                                                                        )),
                                                                )
                                                                .clicked()
                                                            {
                                                                revert_requested = true;
                                                            }

                                                            let save_accent = if edit_mode {
                                                                pal.edit_hl
                                                            } else {
                                                                egui::Color32::from_rgb(
                                                                    16, 185, 129,
                                                                )
                                                            };
                                                            let save_lbl = if has_unsaved {
                                                                "\u{2022} Save Changes"
                                                            } else {
                                                                "Save Changes"
                                                            };
                                                            let save_btn = if !has_unsaved {
                                                                egui::Button::new(
                                                                    egui::RichText::new(save_lbl)
                                                                        .family(semibold_family())
                                                                        .color(pal.muted),
                                                                )
                                                                .fill(if pal.is_oled {
                                                                    egui::Color32::BLACK
                                                                } else {
                                                                    pal.btn_idle
                                                                })
                                                                .stroke(egui::Stroke::new(
                                                                    1.0,
                                                                    pal.item_border,
                                                                ))
                                                            } else if pal.is_oled {
                                                                egui::Button::new(
                                                                    egui::RichText::new(save_lbl)
                                                                        .family(semibold_family())
                                                                        .color(save_accent),
                                                                )
                                                                .fill(egui::Color32::BLACK)
                                                                .stroke(egui::Stroke::new(
                                                                    1.35,
                                                                    save_accent,
                                                                ))
                                                            } else {
                                                                let fill = if edit_mode {
                                                                    pal.edit_hl
                                                                } else {
                                                                    egui::Color32::from_rgb(
                                                                        16, 125, 78,
                                                                    )
                                                                };
                                                                egui::Button::new(
                                                                    egui::RichText::new(save_lbl)
                                                                        .family(semibold_family())
                                                                        .color(contrast_on(fill)),
                                                                )
                                                                .fill(fill)
                                                            };
                                                            if ui
                                                                .add_sized([104.0, 22.0], save_btn)
                                                                .on_hover_text(if has_unsaved {
                                                                    "Unsaved edits pending - click to save config & sync live llama-swap.yaml."
                                                                } else {
                                                                    "All changes saved (click anytime to force-save & re-sync)."
                                                                })
                                                                .clicked()
                                                            {
                                                                trigger_save_msg = Some(
                                                                    "Saved all edits, routing sets, and flags."
                                                                        .to_string(),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });

                                                let cur_is_manual = self
                                                    .cfg
                                                    .groups
                                                    .get(g_idx)
                                                    .and_then(|g| g.profiles.get(p_idx))
                                                    .map(|p| p.use_manual_flags)
                                                    .unwrap_or(false);
                                                if !cur_is_manual {
                                                    ui.add_space(4.0);
                                                    ui.horizontal(|ui| {
                                                        let clear_pad = if self.inspector_search.is_empty() {
                                                            4.0
                                                        } else {
                                                            30.0
                                                        };
                                                        pasteable_singleline(
                                                            ui,
                                                            &mut self.inspector_search,
                                                            (r_in - clear_pad).max(160.0),
                                                            "Search settings or --flags (e.g. --resident-budget-gib, --spec, kv)...",
                                                        );
                                                        if !self.inspector_search.is_empty()
                                                            && ui
                                                                .small_button("X")
                                                                .on_hover_text("Clear inspector search")
                                                                .clicked()
                                                        {
                                                            self.inspector_search.clear();
                                                        }
                                                    });
                                                }

                                                ui.add_space(5.0);
                                                ui.separator();

                                                let g_idx = self.cfg.selected_group_idx;
                                                let p_idx = self.cfg.selected_profile_idx;
                                                let insp_scroll_h = (insp_card_bottom - ui.cursor().top() - 2.0).max(80.0);

                                                egui::ScrollArea::vertical()
                                                    .id_salt("right_inspector_scroll")
                                                    .min_scrolled_height(insp_scroll_h)
                                                    .max_height(insp_scroll_h)
                                                    .auto_shrink([false, false])
                                                    .show(ui, |ui| {
                                                        let (
                                                            local_twin_candidates,
                                                            paired_rpc_partner_name,
                                                        ) = {
                                                            let cur_pid = self
                                                                .cfg
                                                                .groups
                                                                .get(g_idx)
                                                                .and_then(|g| g.profiles.get(p_idx))
                                                                .map(|p| p.id.clone())
                                                                .unwrap_or_default();
                                                            let mut same_fam: Vec<(
                                                                String,
                                                                String,
                                                            )> = Vec::new();
                                                            let mut other_fam: Vec<(
                                                                String,
                                                                String,
                                                            )> = Vec::new();
                                                            for (gi, g) in
                                                                self.cfg.groups.iter().enumerate()
                                                            {
                                                                for p in &g.profiles {
                                                                    if p.id == cur_pid
                                                                        || p.single.use_rpc
                                                                    {
                                                                        continue;
                                                                    }
                                                                    if gi == g_idx {
                                                                        same_fam.push((
                                                                            p.id.clone(),
                                                                            p.name.clone(),
                                                                        ));
                                                                    } else {
                                                                        other_fam.push((
                                                                            p.id.clone(),
                                                                            format!(
                                                                                "{} -> {}",
                                                                                g.model_title,
                                                                                p.name
                                                                            ),
                                                                        ));
                                                                    }
                                                                }
                                                            }
                                                            same_fam.extend(other_fam);
                                                            let partner = self
                                                                .cfg
                                                                .find_rpc_partner_for_local(
                                                                    &cur_pid,
                                                                )
                                                                .map(|p| p.name.clone());
                                                            (same_fam, partner)
                                                        };

                                                        if let Some(grp) =
                                                            self.cfg.groups.get_mut(g_idx)
                                                        {
                                                            if edit_mode {
                                                                egui::Frame::new()
                                                                    .fill(pal.item_bg)
                                                                    .stroke(egui::Stroke::new(
                                                                        1.0,
                                                                        pal.edit_hl,
                                                                    ))
                                                                    .corner_radius(
                                                                        egui::CornerRadius::same(
                                                                            10,
                                                                        ),
                                                                    )
                                                                    .inner_margin(
                                                                        egui::Margin::same(10),
                                                                    )
                                                                    .show(ui, |ui| {
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                egui::RichText::new(
                                                                                    "EDIT MODEL GROUP, SUB-PROFILE, HELP KEY & BOUND ENGINE",
                                                                                )
                                                                                .size(11.5)
                                                                                .strong()
                                                                                .color(pal.edit_hl),
                                                                            )
                                                                            .selectable(false),
                                                                        );

                                                                        ui.horizontal_wrapped(
                                                                            |ui| {
                                                                                ui.label(
                                                                                    "Group Name:",
                                                                                );
                                                                                pasteable_singleline(
                                                                                    ui,
                                                                                    &mut grp.model_title,
                                                                                    200.0,
                                                                                    "",
                                                                                );
                                                                                ui.label(
                                                                                    "Tagline:",
                                                                                );
                                                                                pasteable_singleline(
                                                                                    ui,
                                                                                    &mut grp.subtitle,
                                                                                    200.0,
                                                                                    "",
                                                                                );
                                                                            },
                                                                        );

                                                                        if let Some(prof) = grp
                                                                            .profiles
                                                                            .get_mut(p_idx)
                                                                        {
                                                                            ui.horizontal_wrapped(
                                                                                |ui| {
                                                                                    ui.label(
                                                                                        "Sub-Profile:",
                                                                                    );
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.name,
                                                                                        215.0,
                                                                                        "",
                                                                                    );
                                                                                    ui.label(
                                                                                        "Role Badge:",
                                                                                    );
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.role_tag,
                                                                                        185.0,
                                                                                        "",
                                                                                    );
                                                                                },
                                                                            );
                                                                            ui.horizontal_wrapped(
                                                                                |ui| {
                                                                                    ui.label(
                                                                                        "Help Key (@model):",
                                                                                    );
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.help_key,
                                                                                        135.0,
                                                                                        "e.g. qwen3.6-35b",
                                                                                    );
                                                                                    ui.label(
                                                                                        "Variant:",
                                                                                    );
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.help_variant,
                                                                                        95.0,
                                                                                        "optional",
                                                                                    );
                                                                                    ui.label(
                                                                                        "Idle TTL:",
                                                                                    );
                                                                                    ui.add(
                                                                                        egui::DragValue::new(
                                                                                            &mut prof.ttl_seconds,
                                                                                        )
                                                                                        .range(0..=7200)
                                                                                        .speed(30)
                                                                                        .suffix(" s"),
                                                                                    )
                                                                                    .on_hover_text(
                                                                                        "Legacy per-profile TTL (global Auto-Unload in the Hamburger menu now controls llama-swap & direct dismount).",
                                                                                    );
                                                                                    ui.label(
                                                                                        "Health:",
                                                                                    );
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.check_endpoint,
                                                                                        95.0,
                                                                                        "/health or none",
                                                                                    )
                                                                                    .on_hover_text(
                                                                                        "Optional llama-swap checkEndpoint (leave blank for /health, or set 'none' / '/v1/models').",
                                                                                    );
                                                                                },
                                                                            );
                                                                            ui.horizontal_wrapped(
                                                                                |ui| {
                                                                                    let bound_fam = engine_families_snap
                                                                                        .iter()
                                                                                        .find(|f| f.id == prof.engine_family_id);
                                                                                    let fam_sel_txt = bound_fam
                                                                                        .map(|f| f.name.as_str())
                                                                                        .unwrap_or("Global Default");
                                                                                    ui.label(
                                                                                        "Engine Family:",
                                                                                    );
                                                                                    egui::ComboBox::from_id_salt("bind_engine_family")
                                                                                        .selected_text(fam_sel_txt)
                                                                                        .width(155.0)
                                                                                        .show_ui(ui, |ui| {
                                                                                            if ui
                                                                                                .selectable_label(
                                                                                                    prof.engine_family_id.is_empty()
                                                                                                        && prof.engine_dir_override.is_empty(),
                                                                                                    "Use Global Default",
                                                                                                )
                                                                                                .clicked()
                                                                                            {
                                                                                                prof.engine_family_id.clear();
                                                                                                prof.engine_version_id.clear();
                                                                                                prof.engine_label.clear();
                                                                                                prof.engine_kind.clear();
                                                                                                prof.engine_dir_override.clear();
                                                                                                prof.engine_exe_override.clear();
                                                                                                let llama_live = crate::config::get_live_llama_cpp_schema();
                                                                                                prof.single.engine_opts.retain(|k, _| {
                                                                                                    llama_live.sections.iter().any(|s| s.options.iter().any(|o| o.key == *k))
                                                                                                });
                                                                                                if !prof.use_manual_flags {
                                                                                                    prof.manual_flags.clear();
                                                                                                }
                                                                                                trigger_save_msg = Some("Reset sub-profile to Global Default engine (cleared foreign options).".to_string());
                                                                                            }
                                                                                            for fam in &engine_families_snap {
                                                                                                let is_sel = prof.engine_family_id == fam.id;
                                                                                                let row_lbl = format!("{} [{}]", fam.name, fam.schema_id);
                                                                                                if ui.selectable_label(is_sel, row_lbl).clicked() {
                                                                                                    prof.engine_family_id = fam.id.clone();
                                                                                                    let is_llama = crate::config::schema_is_llama_cpp(&fam.schema_id);
                                                                                                    prof.engine_kind = if is_llama {
                                                                                                        "llama_cpp".to_string()
                                                                                                    } else {
                                                                                                        "custom".to_string()
                                                                                                    };
                                                                                                    let new_schema = crate::config::get_engine_schema(&fam.schema_id);
                                                                                                    if !new_schema.supports_rpc {
                                                                                                        prof.single.use_rpc = false;
                                                                                                    }
                                                                                                    // Strict engine isolation: prune options not belonging to the newly selected engine schema
                                                                                                    if new_schema.uses_llama_cpp_inspector {
                                                                                                        let llama_live = crate::config::get_live_llama_cpp_schema();
                                                                                                        prof.single.engine_opts.retain(|k, _| {
                                                                                                            llama_live.sections.iter().any(|s| s.options.iter().any(|o| o.key == *k))
                                                                                                        });
                                                                                                    } else {
                                                                                                        let new_live = crate::config::get_live_engine_schema(&fam.schema_id);
                                                                                                        prof.single.engine_opts.retain(|k, _| {
                                                                                                            new_live.sections.iter().any(|s| s.options.iter().any(|o| o.key == *k))
                                                                                                        });
                                                                                                    }
                                                                                                    if !prof.use_manual_flags {
                                                                                                        prof.manual_flags.clear();
                                                                                                    }
                                                                                                    if let Some(ver) = fam.versions.first() {
                                                                                                        prof.engine_version_id = ver.id.clone();
                                                                                                        prof.engine_label = fam.preset_label_for(ver);
                                                                                                        prof.engine_dir_override = ver.dir_path.clone();
                                                                                                        prof.engine_exe_override = ver.exe_name.clone();
                                                                                                        if fam.schema_id == "generic_custom"
                                                                                                            && prof.single.extra_args.trim().is_empty()
                                                                                                            && !ver.default_args.trim().is_empty()
                                                                                                        {
                                                                                                            prof.single.extra_args = ver.default_args.clone();
                                                                                                        }
                                                                                                    } else {
                                                                                                        prof.engine_version_id.clear();
                                                                                                        prof.engine_label = fam.name.clone();
                                                                                                    }
                                                                                                    if !is_llama && fam.schema_id != "generic_custom" {
                                                                                                        prof.manual_flags.clear();
                                                                                                    }
                                                                                                    trigger_save_msg = Some(format!(
                                                                                                        "Bound sub-profile to engine family '{}'.",
                                                                                                        fam.name
                                                                                                    ));
                                                                                                }
                                                                                            }
                                                                                        });

                                                                                    if let Some(fam) = engine_families_snap
                                                                                        .iter()
                                                                                        .find(|f| f.id == prof.engine_family_id)
                                                                                    {
                                                                                        let cur_ver_obj = fam
                                                                                            .versions
                                                                                            .iter()
                                                                                            .find(|v| v.id == prof.engine_version_id);
                                                                                        let cur_ver_lbl = cur_ver_obj
                                                                                            .map(|v| {
                                                                                                let dv = crate::runtime::resolve_display_engine_version(
                                                                                                    &v.detected_version,
                                                                                                    &v.dir_path,
                                                                                                    &v.exe_name,
                                                                                                    &prof.single.model_rel_path,
                                                                                                );
                                                                                                if dv.is_empty() {
                                                                                                    v.version_label.clone()
                                                                                                } else {
                                                                                                    format!("{} [{}]", v.version_label, dv)
                                                                                                }
                                                                                            })
                                                                                            .unwrap_or_else(|| "Select Version...".to_string());
                                                                                        ui.label("Version:");
                                                                                        egui::ComboBox::from_id_salt("bind_engine_version")
                                                                                            .selected_text(cur_ver_lbl)
                                                                                            .width(210.0)
                                                                                            .show_ui(ui, |ui| {
                                                                                                for ver in &fam.versions {
                                                                                                    let is_sel = prof.engine_version_id == ver.id;
                                                                                                    let dv = crate::runtime::resolve_display_engine_version(
                                                                                                        &ver.detected_version,
                                                                                                        &ver.dir_path,
                                                                                                        &ver.exe_name,
                                                                                                        &prof.single.model_rel_path,
                                                                                                    );
                                                                                                    let ver_part = if dv.is_empty() {
                                                                                                        String::new()
                                                                                                    } else {
                                                                                                        format!(" [{dv}]")
                                                                                                    };
                                                                                                    let probe_tag = if ver.probed_flags.is_empty() {
                                                                                                        String::new()
                                                                                                    } else {
                                                                                                        format!(" ({} flags)", ver.probed_flags.len())
                                                                                                    };
                                                                                                    let vlbl = format!("{}{ver_part}{probe_tag}", ver.version_label);
                                                                                                    if ui.selectable_label(is_sel, vlbl).clicked() {
                                                                                                        prof.engine_version_id = ver.id.clone();
                                                                                                        prof.engine_label = fam.preset_label_for(ver);
                                                                                                        prof.engine_dir_override = ver.dir_path.clone();
                                                                                                        prof.engine_exe_override = ver.exe_name.clone();
                                                                                                        trigger_save_msg = Some(format!(
                                                                                                            "Switched version to '{}'.",
                                                                                                            prof.engine_label
                                                                                                        ));
                                                                                                    }
                                                                                                }
                                                                                            });
                                                                                        if let Some(cv) = cur_ver_obj {
                                                                                            let probing = crate::runtime::is_engine_probe_in_flight(&cv.id);
                                                                                            if ui
                                                                                                .add_enabled(
                                                                                                    !probing,
                                                                                                    egui::Button::new(
                                                                                                        egui::RichText::new(if probing { "..." } else { "Check Ver" }).size(10.5),
                                                                                                    ),
                                                                                                )
                                                                                                .on_hover_text("Re-check this engine binary's version & supported flags right now.")
                                                                                                .clicked()
                                                                                            {
                                                                                                crate::runtime::clear_disk_version_cache();
                                                                                                let bg_ctx = ui.ctx().clone();
                                                                                                let notify: crate::runtime::UiNotifier = Arc::new(move |_| {
                                                                                                    bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                                                                                                });
                                                                                                crate::runtime::trigger_engine_probe_async(
                                                                                                    fam.id.clone(),
                                                                                                    cv.id.clone(),
                                                                                                    cv.dir_path.clone(),
                                                                                                    cv.exe_name.clone(),
                                                                                                    notify,
                                                                                                );
                                                                                            }
                                                                                        }
                                                                                    }

                                                                                    ui.label("Label:");
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.engine_label,
                                                                                        120.0,
                                                                                        "Global Default",
                                                                                    );
                                                                                },
                                                                            );
                                                                            ui.horizontal_wrapped(
                                                                                |ui| {
                                                                                    ui.label("Exe:");
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.engine_exe_override,
                                                                                        165.0,
                                                                                        &platform::default_exe_name("llama-server"),
                                                                                    );
                                                                                    if ui.button("Pick .exe").clicked() {
                                                                                        let start_dir = if prof.engine_dir_override.trim().is_empty() {
                                                                                            global_llama_dir.as_str()
                                                                                        } else {
                                                                                            prof.engine_dir_override.as_str()
                                                                                        };
                                                                                        let mut dlg = file_dialog_in(start_dir);
                                                                                        if cfg!(windows) {
                                                                                            dlg = dlg.add_filter("Executable", &["exe"]);
                                                                                        }
                                                                                        if let Some(p) = dlg.pick_file() {
                                                                                            if let Some(par) = p.parent() {
                                                                                                prof.engine_dir_override = par.to_string_lossy().to_string();
                                                                                            }
                                                                                            if let Some(fname) = p.file_name() {
                                                                                                prof.engine_exe_override = fname.to_string_lossy().to_string();
                                                                                            }
                                                                                            if prof.engine_label.trim().is_empty()
                                                                                                && let Some(stem) = p.file_stem()
                                                                                            {
                                                                                                prof.engine_label = stem.to_string_lossy().to_string();
                                                                                            }
                                                                                            trigger_save_msg = Some("Bound custom engine executable to sub-profile.".to_string());
                                                                                        }
                                                                                    }
                                                                                    ui.label("Folder:");
                                                                                    pasteable_singleline(
                                                                                        ui,
                                                                                        &mut prof.engine_dir_override,
                                                                                        210.0,
                                                                                        &global_llama_dir,
                                                                                    );
                                                                                },
                                                                            );

                                                                            ui.label("Description:");
                                                                            ui.add(
                                                                                egui::TextEdit::multiline(&mut prof.packed_description)
                                                                                    .desired_rows(2)
                                                                                    .desired_width((right_insp_w - 56.0).max(220.0)),
                                                                            );
                                                                        }
                                                                    });
                                                                ui.add_space(6.0);
                                                            } else if let Some(prof) =
                                                                grp.profiles.get(p_idx)
                                                            {
                                                                let bound_dir = prof
                                                                    .effective_engine_dir(
                                                                        &global_llama_dir,
                                                                    );
                                                                let ecol = engine_badge_color_for(
                                                                    prof.engine_badge_name(),
                                                                    &saved_engines_for_colors,
                                                                );
                                                                let matched_ver = engine_families_snap
                                                                    .iter()
                                                                    .find(|f| f.id == prof.engine_family_id)
                                                                    .and_then(|f| {
                                                                        f.versions
                                                                            .iter()
                                                                            .find(|v| v.id == prof.engine_version_id)
                                                                            .or_else(|| f.versions.first())
                                                                    })
                                                                    .or_else(|| {
                                                                        engine_families_snap
                                                                            .iter()
                                                                            .flat_map(|f| f.versions.iter())
                                                                            .find(|v| {
                                                                                v.dir_path.eq_ignore_ascii_case(bound_dir)
                                                                                    && v.exe_name.eq_ignore_ascii_case(prof.effective_engine_exe())
                                                                            })
                                                                    });
                                                                let probed_ver_s = matched_ver
                                                                    .map(|v| v.detected_version.as_str())
                                                                    .unwrap_or("");
                                                                let prof_disp_ver = crate::runtime::resolve_display_engine_version(
                                                                    probed_ver_s,
                                                                    bound_dir,
                                                                    prof.effective_engine_exe(),
                                                                    &prof.single.model_rel_path,
                                                                );
                                                                let full_bin_path = std::path::Path::new(bound_dir)
                                                                    .join(prof.effective_engine_exe());
                                                                let prof_bin_ok = full_bin_path.exists();
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            egui::RichText::new(
                                                                                format!(
                                                                                    "Engine [{}]: {}",
                                                                                    prof.engine_badge_name(),
                                                                                    prof.effective_engine_exe(),
                                                                                ),
                                                                            )
                                                                            .size(11.0)
                                                                            .monospace()
                                                                            .color(ecol),
                                                                        )
                                                                        .selectable(false),
                                                                    );
                                                                    let (ver_badge, ver_col) = if !prof_bin_ok {
                                                                        ("Missing Binary".to_string(), egui::Color32::from_rgb(248, 113, 113))
                                                                    } else if !prof_disp_ver.is_empty() {
                                                                        (prof_disp_ver, egui::Color32::from_rgb(52, 211, 153))
                                                                    } else {
                                                                        ("Version Unchecked".to_string(), pal.muted)
                                                                    };
                                                                    egui::Frame::new()
                                                                        .fill(pal.well_bg)
                                                                        .stroke(egui::Stroke::new(1.0, ver_col.gamma_multiply(0.6)))
                                                                        .corner_radius(egui::CornerRadius::same(4))
                                                                        .inner_margin(egui::Margin::symmetric(6, 1))
                                                                        .show(ui, |ui| {
                                                                            let tip = format!(
                                                                                "Binary: {}\nProbed flags: {}",
                                                                                full_bin_path.display(),
                                                                                matched_ver.map(|v| v.probed_flags.len()).unwrap_or(0)
                                                                            );
                                                                            ui.label(
                                                                                egui::RichText::new(ver_badge)
                                                                                    .size(10.5)
                                                                                    .monospace()
                                                                                    .color(ver_col),
                                                                            )
                                                                            .on_hover_text(tip);
                                                                        });
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            egui::RichText::new(format!("-> {bound_dir}"))
                                                                                .size(10.5)
                                                                                .monospace()
                                                                                .color(pal.muted),
                                                                        )
                                                                        .selectable(false),
                                                                    );
                                                                });
                                                                ui.add_space(4.0);
                                                                if !prof
                                                                    .packed_description
                                                                    .trim()
                                                                    .is_empty()
                                                                {
                                                                    egui::Frame::new()
                                                                        .fill(pal.well_bg)
                                                                        .stroke(egui::Stroke::new(
                                                                            1.0,
                                                                            pal.item_border,
                                                                        ))
                                                                        .corner_radius(
                                                                            egui::CornerRadius::same(8),
                                                                        )
                                                                        .inner_margin(
                                                                            egui::Margin::same(8),
                                                                        )
                                                                        .show(ui, |ui| {
                                                                            ui.label(
                                                                                egui::RichText::new(
                                                                                    &prof.packed_description,
                                                                                )
                                                                                .size(12.0)
                                                                                .color(pal.text),
                                                                            );
                                                                        });
                                                                    ui.add_space(6.0);
                                                                }
                                                            }

                                                            if let Some(prof) =
                                                                grp.profiles.get_mut(p_idx)
                                                            {
                                                                let (active_schema, active_probed) =
                                                                    crate::config::resolve_schema_and_probe_from_families(
                                                                        &engine_families_snap,
                                                                        prof,
                                                                    );
                                                                let sec_rpc_ep = self
                                                                    .cfg
                                                                    .secondary_node
                                                                    .rpc_endpoint()
                                                                    .or_else(|| {
                                                                        let legacy = prof
                                                                            .single
                                                                            .rpc_endpoint
                                                                            .trim();
                                                                        if !self.cfg.secondary_node.enabled
                                                                            && self
                                                                                .cfg
                                                                                .secondary_node
                                                                                .host
                                                                                .trim()
                                                                                .is_empty()
                                                                            && !legacy.is_empty()
                                                                        {
                                                                            Some(legacy.to_string())
                                                                        } else {
                                                                            None
                                                                        }
                                                                    });

                                                                ui.horizontal(|ui| {
                                                                    let mut mode_flag =
                                                                        prof.use_manual_flags;
                                                                    let mode_changed =
                                                                        segmented_toggle(
                                                                            ui,
                                                                            pal,
                                                                            &mut mode_flag,
                                                                            &[
                                                                                (
                                                                                    false,
                                                                                    "Simple Mode",
                                                                                ),
                                                                                (
                                                                                    true,
                                                                                    "Advanced (Manual Flags)",
                                                                                ),
                                                                            ],
                                                                        );
                                                                    if mode_changed {
                                                                        if !mode_flag {
                                                                            if prof.use_manual_flags
                                                                                && !prof
                                                                                    .manual_flags
                                                                                    .trim()
                                                                                    .is_empty()
                                                                            {
                                                                                let mdirs =
                                                                                    crate::config::ModelDirs {
                                                                                        models: &models_dir,
                                                                                        mmproj: &mmproj_dir,
                                                                                        mtp: &mtp_dir,
                                                                                    };
                                                                                prof.sync_simple_from_manual_flags_for_schema(
                                                                                    active_schema,
                                                                                    mdirs,
                                                                                );
                                                                            }
                                                                            prof.use_manual_flags =
                                                                                false;
                                                                        } else {
                                                                            if active_schema
                                                                                .schema_id
                                                                                == "generic_custom"
                                                                                && prof
                                                                                    .single
                                                                                    .extra_args
                                                                                    .trim()
                                                                                    .is_empty()
                                                                                && prof
                                                                                    .manual_flags
                                                                                    .trim()
                                                                                    .is_empty()
                                                                            {
                                                                                let lbl = prof
                                                                                    .engine_label
                                                                                    .trim();
                                                                                let ex = prof
                                                                                    .effective_engine_exe();
                                                                                if let Some(eng) = saved_engines_snap.iter().find(|e| {
                                                                                    (!lbl.is_empty() && e.label.eq_ignore_ascii_case(lbl))
                                                                                        || e.exe_name.eq_ignore_ascii_case(ex)
                                                                                }) && !eng.default_args.trim().is_empty()
                                                                                {
                                                                                    prof.single.extra_args = eng.default_args.clone();
                                                                                }
                                                                            }
                                                                            let eff_rpc = if active_schema
                                                                                .supports_rpc
                                                                                && prof.single.use_rpc
                                                                            {
                                                                                sec_rpc_ep
                                                                                    .as_deref()
                                                                                    .or_else(|| {
                                                                                        prof.single
                                                                                            .legacy_rpc_opt()
                                                                                    })
                                                                            } else {
                                                                                None
                                                                            };
                                                                            let mdirs =
                                                                                crate::config::ModelDirs {
                                                                                    models: &models_dir,
                                                                                    mmproj: &mmproj_dir,
                                                                                    mtp: &mtp_dir,
                                                                                };
                                                                            prof.manual_flags = prof
                                                                                .generate_manual_template_for_schema(
                                                                                    active_schema,
                                                                                    mdirs,
                                                                                    eff_rpc,
                                                                                    &active_probed,
                                                                                );
                                                                            if active_schema
                                                                                .schema_id
                                                                                == "generic_custom"
                                                                            {
                                                                                prof.single.extra_args =
                                                                                    prof.manual_flags
                                                                                        .clone();
                                                                            }
                                                                            prof.use_manual_flags =
                                                                                true;
                                                                        }
                                                                    }
                                                                    if prof.use_manual_flags {
                                                                        ui.label(
                                                                            egui::RichText::new(
                                                                                "Two-way synced with Simple Mode",
                                                                            )
                                                                            .size(11.0)
                                                                            .color(pal.muted),
                                                                        );
                                                                    }
                                                                });
                                                                ui.add_space(6.0);

                                                                if prof.use_manual_flags {
                                                                    render_advanced_inspector(
                                                                        ui,
                                                                        prof,
                                                                        active_schema,
                                                                        &active_probed,
                                                                        edit_mode,
                                                                        self.show_plain_hints,
                                                                        is_light,
                                                                        pal,
                                                                        &models_dir,
                                                                        &mmproj_dir,
                                                                        &mtp_dir,
                                                                        sec_rpc_ep.as_deref(),
                                                                        &mut self.scanned_models,
                                                                        &mut self.gguf_cache,
                                                                        &mut trigger_save_msg,
                                                                    );
                                                                } else {
                                                                    let sum_col = if edit_mode {
                                                                        pal.edit_hl
                                                                    } else {
                                                                        pal.accent
                                                                    };
                                                                    let summary_line = if active_schema
                                                                        .uses_llama_cpp_inspector
                                                                    {
                                                                        format!(
                                                                            "Active Flags: {}",
                                                                            prof.single
                                                                                .short_summary()
                                                                        )
                                                                    } else {
                                                                        let opt_n = prof
                                                                            .single
                                                                            .engine_opts
                                                                            .len();
                                                                        format!(
                                                                            "Active Engine: {} | ctx={} | {} tuning override(s)",
                                                                            active_schema.display_name,
                                                                            prof.single.ctx_size,
                                                                            opt_n
                                                                        )
                                                                    };
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            egui::RichText::new(
                                                                                summary_line,
                                                                            )
                                                                            .size(11.0)
                                                                            .monospace()
                                                                            .color(sum_col),
                                                                        )
                                                                        .selectable(false),
                                                                    );

                                                                    let prev_single =
                                                                        prof.single.clone();
                                                                    let prev_port = prof.port;
                                                                    let prev_host =
                                                                        prof.host.clone();

                                                                    let mut port_copy = prof.port;
                                                                    widgets::set_inspector_search_query(
                                                                        ui.ctx(),
                                                                        &self.inspector_search,
                                                                    );
                                                                    if active_schema
                                                                        .uses_llama_cpp_inspector
                                                                    {
                                                                        let rpc_fallback = self
                                                                            .cfg
                                                                            .secondary_node
                                                                            .rpc_fallback;
                                                                        let local_vram_mib = self
                                                                            .shared_telemetry
                                                                            .lock()
                                                                            .ok()
                                                                            .and_then(|t| {
                                                                                t.gpu_vram
                                                                                    .as_ref()
                                                                                    .map(|g| {
                                                                                        g.pooled_total_mib()
                                                                                    })
                                                                            })
                                                                            .filter(|&m| m > 0);
                                                                        render_spec_inspector(
                                                                            ui,
                                                                            &mut prof.single,
                                                                            edit_mode,
                                                                            self.show_plain_hints,
                                                                            is_light,
                                                                            pal,
                                                                            &models_dir,
                                                                            &mmproj_dir,
                                                                            &mtp_dir,
                                                                            &mut self.scanned_models,
                                                                            &mut self.scanned_mmproj,
                                                                            &mut self.scanned_mtp,
                                                                            &mut self.gguf_cache,
                                                                            &mut port_copy,
                                                                            sec_rpc_ep.as_deref(),
                                                                            rpc_fallback,
                                                                            &local_twin_candidates,
                                                                            paired_rpc_partner_name
                                                                                .as_deref(),
                                                                            local_vram_mib,
                                                                            "cc_single_slot",
                                                                            &mut trigger_save_msg,
                                                                        );
                                                                    } else {
                                                                        render_schema_spec_inspector(
                                                                            ui,
                                                                            &mut prof.single,
                                                                            active_schema,
                                                                            &active_probed,
                                                                            edit_mode,
                                                                            self.show_plain_hints,
                                                                            is_light,
                                                                            pal,
                                                                            &models_dir,
                                                                            &mmproj_dir,
                                                                            &mtp_dir,
                                                                            &mut self.scanned_models,
                                                                            &self.scanned_mmproj,
                                                                            &self.scanned_mtp,
                                                                            &mut self.gguf_cache,
                                                                            &mut port_copy,
                                                                            sec_rpc_ep.as_deref(),
                                                                            self.cfg.secondary_node.rpc_fallback,
                                                                            &local_twin_candidates,
                                                                            paired_rpc_partner_name
                                                                                .as_deref(),
                                                                            "cc_schema_slot",
                                                                            &mut trigger_save_msg,
                                                                        );
                                                                    }
                                                                    prof.port = port_copy;
                                                                    let search_hits =
                                                                        widgets::clear_inspector_search_query(
                                                                            ui.ctx(),
                                                                        );
                                                                    if !self.inspector_search.trim().is_empty()
                                                                        && search_hits == 0
                                                                    {
                                                                        ui.add_space(8.0);
                                                                        ui.label(
                                                                            egui::RichText::new(format!(
                                                                                "No settings or flags match \"{}\".",
                                                                                self.inspector_search.trim()
                                                                            ))
                                                                            .size(11.5)
                                                                            .color(pal.muted),
                                                                        );
                                                                    }

                                                                    if prof.single != prev_single
                                                                        || prof.port != prev_port
                                                                        || prof.host != prev_host
                                                                    {
                                                                        if active_schema.schema_id
                                                                            == "generic_custom"
                                                                            && prof
                                                                                .single
                                                                                .extra_args
                                                                                .trim()
                                                                                .is_empty()
                                                                            && prof
                                                                                .manual_flags
                                                                                .trim()
                                                                                .is_empty()
                                                                        {
                                                                            let lbl = prof
                                                                                .engine_label
                                                                                .trim();
                                                                            let ex = prof
                                                                                .effective_engine_exe();
                                                                            if let Some(eng) = saved_engines_snap.iter().find(|e| {
                                                                                (!lbl.is_empty() && e.label.eq_ignore_ascii_case(lbl))
                                                                                    || e.exe_name.eq_ignore_ascii_case(ex)
                                                                            }) && !eng.default_args.trim().is_empty()
                                                                            {
                                                                                prof.single.extra_args = eng.default_args.clone();
                                                                            }
                                                                        }
                                                                        let eff_rpc = if active_schema
                                                                            .supports_rpc
                                                                            && prof.single.use_rpc
                                                                        {
                                                                            sec_rpc_ep
                                                                                .as_deref()
                                                                                .or_else(|| {
                                                                                    prof.single
                                                                                        .legacy_rpc_opt()
                                                                                })
                                                                        } else {
                                                                            None
                                                                        };
                                                                        let mdirs =
                                                                            crate::config::ModelDirs {
                                                                                models: &models_dir,
                                                                                mmproj: &mmproj_dir,
                                                                                mtp: &mtp_dir,
                                                                            };
                                                                        prof.manual_flags = prof
                                                                            .generate_manual_template_for_schema(
                                                                                active_schema,
                                                                                mdirs,
                                                                                eff_rpc,
                                                                                &active_probed,
                                                                            );
                                                                        if active_schema.schema_id
                                                                            == "generic_custom"
                                                                        {
                                                                            prof.single.extra_args =
                                                                                prof.manual_flags
                                                                                    .clone();
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    });
                                            });
                                        },
                                    );

                                if acc_out.sync_exes || set_out.sync_exes {
                                    self.sync_backend_exes();
                                }
                                if revert_requested {
                                    self.cfg = self.saved_cfg.clone();
                                    self.auto_unload_draft = AutoUnloadDraft::from_config(
                                        self.cfg.auto_unload_enabled,
                                        self.cfg.auto_unload_seconds,
                                    );
                                    self.sync_backend_exes();
                                    self.status_msg = "Reverted all unsaved changes.".to_string();
                                } else if let Some(note) =
                                    trigger_save_msg.or(acc_out.save_note).or(set_out.save_note)
                                {
                                    self.save_now(&note);
                                }
                            }

                            // =========================================================
                            // SEPARATED SETUP PAGES (PATHS / ENGINES / LAN)
                            // =========================================================
                            AppView::Paths | AppView::Engines | AppView::LanNodes => {
                                let page_w = (ui.available_width() - 2.0).max(320.0);
                                let mut setup_out = sidebar::SidebarOutcome::default();
                                ui.allocate_ui_with_layout(
                                    egui::vec2(page_w, avail_height),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_min_width(page_w);
                                        ui.set_max_width(page_w);
                                        elevated_card(ui, pal, None, |ui| {
                                            let p_in = (page_w - 26.0).max(240.0);
                                            let p_in_h = (avail_height - 18.0).max(180.0);
                                            ui.set_min_width(p_in);
                                            ui.set_max_width(p_in);
                                            ui.set_min_height(p_in_h);
                                            ui.set_max_height(p_in_h);
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .button("<- Back")
                                                    .on_hover_text("Return to Main Dashboard")
                                                    .clicked()
                                                {
                                                    self.active_view = AppView::Dashboard;
                                                }
                                                ui.add_space(4.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(
                                                            self.active_view.label(),
                                                        )
                                                        .size(15.0)
                                                        .family(semibold_family())
                                                        .color(pal.text),
                                                    )
                                                    .selectable(false),
                                                );
                                                ui.add_space(6.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(
                                                            self.active_view.tooltip(),
                                                        )
                                                        .size(11.5)
                                                        .color(pal.muted),
                                                    )
                                                    .selectable(false),
                                                );
                                            });
                                            ui.add_space(6.0);
                                            ui.separator();
                                            let setup_scroll_h = (ui.available_height() - 2.0).max(140.0);
                                            egui::ScrollArea::vertical()
                                                .id_salt(("cc_setup_page_scroll", self.active_view))
                                                .min_scrolled_height(setup_scroll_h)
                                                .max_height(setup_scroll_h)
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| match self.active_view {
                                                    AppView::Paths => render_paths_setup(
                                                        ui,
                                                        pal,
                                                        &mut self.cfg,
                                                        &mut self.scanned_models,
                                                        &mut self.scanned_mmproj,
                                                        &mut self.scanned_mtp,
                                                        &mut self.gguf_cache,
                                                        &mut setup_out,
                                                    ),
                                                    AppView::Engines => render_engines_setup(
                                                        ui,
                                                        pal,
                                                        &mut self.cfg,
                                                        &mut self.sidebar_drafts,
                                                        &mut setup_out,
                                                    ),
                                                    AppView::LanNodes => render_lan_nodes_setup(
                                                        ui,
                                                        pal,
                                                        &mut self.cfg,
                                                        &mut self.sidebar_drafts,
                                                        &mut setup_out,
                                                    ),
                                                    _ => {}
                                                });
                                        });
                                    },
                                );
                                if setup_out.reload_help {
                                    self.help_map = Self::load_help_with_fallback(
                                        &self.cfg.help_md_path,
                                        self.patch.embedded_help_md,
                                    );
                                }
                                if setup_out.sync_exes {
                                    self.sync_backend_exes();
                                }
                                if let Some(note) = setup_out.save_note {
                                    self.save_now(&note);
                                }
                            }

                            // =========================================================
                            // APPEARANCE & PER-THEME ACCENT PREFERENCES
                            // =========================================================
                            AppView::Appearance => {
                                let page_w = (ui.available_width() - 2.0).max(320.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(page_w, avail_height),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_min_width(page_w);
                                        ui.set_max_width(page_w);
                                        elevated_card(ui, pal, None, |ui| {
                                            let p_in = (page_w - 26.0).max(240.0);
                                            let p_in_h = (avail_height - 18.0).max(180.0);
                                            ui.set_min_width(p_in);
                                            ui.set_max_width(p_in);
                                            ui.set_min_height(p_in_h);
                                            ui.set_max_height(p_in_h);
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .button("<- Back")
                                                    .on_hover_text("Return to Main Dashboard")
                                                    .clicked()
                                                {
                                                    self.active_view = AppView::Dashboard;
                                                }
                                                ui.add_space(4.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new("Appearance & Themes")
                                                            .size(15.0)
                                                            .family(semibold_family())
                                                            .color(pal.text),
                                                    )
                                                    .selectable(false),
                                                );
                                            });
                                            ui.add_space(2.0);
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(
                                                        "Each surface theme remembers its own accent color automatically when you switch.",
                                                    )
                                                    .size(11.5)
                                                    .color(pal.muted),
                                                )
                                                .selectable(false),
                                            );
                                            ui.add_space(8.0);
                                            ui.separator();
                                            ui.add_space(6.0);

                                            #[derive(Clone, Copy, PartialEq, Eq)]
                                            enum ThemeChoice {
                                                System,
                                                OledBlack,
                                                Grey,
                                                Light,
                                            }
                                            let mut theme_changed = false;
                                            fluent_setting_row(
                                                ui,
                                                pal,
                                                "Surface Theme",
                                                "System follows OS (Light -> Warm Matte Light, Dark -> OLED Black), or lock a fixed theme once.",
                                                |ui| {
                                                    let prev_mode = self.cfg.theme_mode;
                                                    let mut choice = if !self.cfg.theme_user_override {
                                                        ThemeChoice::System
                                                    } else {
                                                        match self.cfg.theme_mode {
                                                            ThemeMode::OledBlack => ThemeChoice::OledBlack,
                                                            ThemeMode::Grey => ThemeChoice::Grey,
                                                            ThemeMode::Light => ThemeChoice::Light,
                                                        }
                                                    };
                                                    if segmented_toggle(
                                                        ui,
                                                        pal,
                                                        &mut choice,
                                                        &[
                                                            (ThemeChoice::System, "System"),
                                                            (ThemeChoice::OledBlack, "OLED Black"),
                                                            (ThemeChoice::Grey, "Dark Grey"),
                                                            (ThemeChoice::Light, "Warm Matte Light"),
                                                        ],
                                                    ) {
                                                        self.cfg.set_accent_for_theme(
                                                            prev_mode,
                                                            self.cfg.accent_rgb,
                                                        );
                                                        match choice {
                                                            ThemeChoice::System => {
                                                                self.cfg.theme_user_override = false;
                                                                self.cfg.theme_mode = self
                                                                    .cfg
                                                                    .effective_theme_mode(
                                                                        platform::detect_system_prefers_light(),
                                                                    );
                                                            }
                                                            ThemeChoice::OledBlack => {
                                                                self.cfg.theme_user_override = true;
                                                                self.cfg.theme_mode = ThemeMode::OledBlack;
                                                            }
                                                            ThemeChoice::Grey => {
                                                                self.cfg.theme_user_override = true;
                                                                self.cfg.theme_mode = ThemeMode::Grey;
                                                            }
                                                            ThemeChoice::Light => {
                                                                self.cfg.theme_user_override = true;
                                                                self.cfg.theme_mode = ThemeMode::Light;
                                                            }
                                                        }
                                                        self.cfg.accent_rgb = self
                                                            .cfg
                                                            .accent_for_theme(self.cfg.theme_mode);
                                                        theme_changed = true;
                                                    }
                                                },
                                            );

                                            ui.add_space(10.0);
                                            ui.separator();
                                            ui.add_space(10.0);

                                            let mode_tag = match self.cfg.theme_mode {
                                                ThemeMode::OledBlack => "OLED Black",
                                                ThemeMode::Grey => "Dark Grey",
                                                ThemeMode::Light => "Warm Matte Light",
                                            };
                                            fluent_setting_row(
                                                ui,
                                                pal,
                                                &format!("Accent Color ({mode_tag})"),
                                                "Saved per theme — switching themes restores each theme's own accent color.",
                                                |ui| {
                                                    let mut custom = egui::Color32::from_rgb(
                                                        self.cfg.accent_rgb[0],
                                                        self.cfg.accent_rgb[1],
                                                        self.cfg.accent_rgb[2],
                                                    );
                                                    if ui
                                                        .color_edit_button_srgba(&mut custom)
                                                        .changed()
                                                    {
                                                        let rgb = [
                                                            custom.r(),
                                                            custom.g(),
                                                            custom.b(),
                                                        ];
                                                        self.cfg.accent_rgb = rgb;
                                                        self.cfg.set_accent_for_theme(
                                                            self.cfg.theme_mode,
                                                            rgb,
                                                        );
                                                        theme_changed = true;
                                                    }
                                                    let presets: &[(&str, [u8; 3])] = &[
                                                        ("Violet", [139, 92, 246]),
                                                        ("Rose", [244, 63, 94]),
                                                        ("Amber", [245, 158, 11]),
                                                        ("Yellow", [250, 204, 21]),
                                                        ("Cyan", [6, 182, 212]),
                                                        ("Emerald", [16, 185, 129]),
                                                        ("Blue", [59, 130, 246]),
                                                    ];
                                                    for (name, rgb) in presets {
                                                        let c = egui::Color32::from_rgb(
                                                            rgb[0], rgb[1], rgb[2],
                                                        );
                                                        let selected = self.cfg.accent_rgb == *rgb;
                                                        let sw = egui::Button::new("")
                                                            .fill(c)
                                                            .min_size(egui::vec2(22.0, 22.0))
                                                            .stroke(if selected {
                                                                egui::Stroke::new(2.0, pal.text)
                                                            } else {
                                                                egui::Stroke::new(
                                                                    1.0,
                                                                    pal.card_border,
                                                                )
                                                            });
                                                        if ui
                                                            .add(sw)
                                                            .on_hover_text(*name)
                                                            .clicked()
                                                        {
                                                            self.cfg.accent_rgb = *rgb;
                                                            self.cfg.set_accent_for_theme(
                                                                self.cfg.theme_mode,
                                                                *rgb,
                                                            );
                                                            theme_changed = true;
                                                        }
                                                    }
                                                },
                                            );

                                            ui.add_space(10.0);
                                            ui.separator();
                                            ui.add_space(10.0);

                                            fluent_setting_row(
                                                ui,
                                                pal,
                                                "Plain-English Parameter Hints",
                                                "Show helpful inline guidance tags inside the Profile Inspector.",
                                                |ui| {
                                                    widgets::capsule_toggle(
                                                        ui,
                                                        pal,
                                                        &mut self.show_plain_hints,
                                                    );
                                                },
                                            );

                                            ui.add_space(10.0);
                                            ui.separator();
                                            ui.add_space(10.0);

                                            fluent_setting_row(
                                                ui,
                                                pal,
                                                "VRAM / Shared 60s Sparkline",
                                                "Display a rolling 24-sample sparkline (updated every 2.5s, 0% idle CPU) instead of solid telemetry bars.",
                                                |ui| {
                                                    if widgets::capsule_toggle(
                                                        ui,
                                                        pal,
                                                        &mut self.cfg.show_vram_sparkline,
                                                    )
                                                    .changed()
                                                    {
                                                        theme_changed = true;
                                                    }
                                                },
                                            );

                                            if theme_changed {
                                                self.save_now("Saved theme & accent preference.");
                                            }
                                        });
                                    },
                                );
                            }
                        }
                        // SEPARATE COPYABLE ERROR LOG PANEL
                        if self.show_error_log {
                            let err_hdr_col = if is_light {
                                egui::Color32::from_rgb(185, 28, 28)
                            } else {
                                egui::Color32::from_rgb(248, 113, 113)
                            };
                            ui.add_space(8.0);
                            let err_w = (ui.available_width() - 2.0).max(320.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(err_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_min_width(err_w);
                                    ui.set_max_width(err_w);
                                    themed_card(pal).show(ui, |ui| {
                                        let e_in = (err_w - 28.0).max(240.0);
                                        ui.set_min_width(e_in);
                                        ui.set_max_width(e_in);
                                        let full_log = self
                                            .error_logs
                                            .lock()
                                            .map(|l| {
                                                if l.is_empty() {
                                                    "No errors logged yet.".to_string()
                                                } else {
                                                    l.join("\n\n")
                                                }
                                            })
                                            .unwrap_or_default();

                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(
                                                        "ERROR & DIAGNOSTICS LOG (SELECTABLE)",
                                                    )
                                                    .strong()
                                                    .color(err_hdr_col),
                                                )
                                                .selectable(false),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.button("Close").clicked() {
                                                        self.show_error_log = false;
                                                    }
                                                    if ui.button("Clear Log").clicked()
                                                        && let Ok(mut l) = self.error_logs.lock()
                                                    {
                                                        l.clear();
                                                    }
                                                    if ui.button("Notepad").clicked() {
                                                        runtime::open_text_in_notepad(
                                                            "error_log.txt",
                                                            &full_log,
                                                        );
                                                    }
                                                    let copy_btn = if pal.is_oled {
                                                        egui::Button::new(
                                                            egui::RichText::new("Copy Error Log")
                                                                .family(semibold_family())
                                                                .color(pal.accent),
                                                        )
                                                        .fill(egui::Color32::BLACK)
                                                        .stroke(egui::Stroke::new(1.2, pal.accent))
                                                    } else {
                                                        egui::Button::new(
                                                            egui::RichText::new("Copy Error Log")
                                                                .family(semibold_family())
                                                                .color(pal.accent_text),
                                                        )
                                                        .fill(pal.accent)
                                                    };
                                                    if ui.add(copy_btn).clicked()
                                                        && runtime::copy_to_clipboard(&full_log)
                                                    {
                                                        self.status_msg =
                                                            "Copied error log to clipboard!"
                                                                .to_string();
                                                    }
                                                },
                                            );
                                        });

                                        ui.add_space(4.0);
                                        egui::ScrollArea::vertical()
                                            .id_salt("cc_err_scroll")
                                            .max_height((log_reserve - 58.0).max(60.0))
                                            .show(ui, |ui| {
                                                let mut slice: &str = full_log.as_str();
                                                ui.add(
                                                    egui::TextEdit::multiline(&mut slice)
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_rows(4)
                                                        .desired_width(f32::INFINITY),
                                                );
                                            });
                                    });
                                },
                            );
                        }
        });
    }
}
fn effective_app_title<'a>(cfg: &'a StackConfig, patch: &'a AppPatch) -> &'a str {
    let custom = cfg.app_title.trim();
    if custom.is_empty() || custom == "AI Control Center" {
        patch.app_title.as_deref().unwrap_or("AI Control Center")
    } else {
        custom
    }
}

pub fn run_app(patch: AppPatch) -> eframe::Result<()> {
    crate::config::set_launch_adapter(patch.launch_adapter_fn);
    crate::config::init_engine_schemas();
    let cfg = StackConfig::load_with_hooks(
        patch.default_config_fn,
        patch.legacy_migrator_fn,
        patch.post_load_fn,
    );
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1440.0, 860.0])
        .with_min_inner_size([1020.0, 620.0])
        .with_resizable(true);
    if let Some(icon) = load_window_icon(&cfg.favicon_path, patch.embedded_icon_bytes) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let init_mode = cfg.effective_theme_mode(platform::detect_system_prefers_light());
    let init_accent = cfg.accent_for_theme(init_mode);
    let title = format!(
        "{} {}",
        effective_app_title(&cfg, &patch),
        patch.effective_version()
    );
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            apply_app_theme(&cc.egui_ctx, init_mode, init_accent, false);
            Ok(Box::new(ControlCenterApp::new(cc.egui_ctx.clone(), patch)))
        }),
    )
}

#[cfg(feature = "plus")]
impl ControlCenterApp {
    pub(super) fn current_remote_status(&self) -> Option<crate::runtime::NodeStatusPayload> {
        self.shared_remote_status.lock().ok().and_then(|g| g.clone())
    }

    pub(super) fn is_secondary_rpc_locked(&self) -> bool {
        self.secondary_state
            .lock()
            .map(|st| st.lock.is_locked_now(std::time::Instant::now()))
            .unwrap_or(false)
    }

    pub(super) fn force_unlock_secondary_rpc(&mut self) {
        if let Ok(mut st) = self.secondary_state.lock() {
            st.lock.force_unlock();
            st.status.rpc_locked = false;
        }
        self.status_msg = "Force-unlocked Secondary RPC lease.".to_string();
    }

    pub(super) fn trigger_primary_status_refresh(&mut self, ctx: &egui::Context) {
        let host = self.cfg.secondary_node.host.trim().to_string();
        let port = self.cfg.secondary_node.control_port;
        let token = self.cfg.secondary_node.node_auth_token.trim().to_string();
        if host.is_empty() || port == 0 || token.is_empty() {
            self.status_msg = "Configure Secondary Host, Control Port, and Auth Token in Edit Mode -> SETUP.".to_string();
            return;
        }
        if self.lan_cmd_busy.swap(true, std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let busy = Arc::clone(&self.lan_cmd_busy);
        let remote = Arc::clone(&self.shared_remote_status);
        let note = Arc::clone(&self.shared_probe_note);
        let tele = Arc::clone(&self.shared_telemetry);
        let bg_ctx = ctx.clone();
        thread::spawn(move || {
            let msg = match crate::runtime::fetch_secondary_status(&host, port, &token, 600) {
                Ok(st) => {
                    let mode_lbl = st.mode.label();
                    let is_rpc = st.mode == crate::config::SecondaryMode::Rpc;
                    if let Ok(mut g) = remote.lock() {
                        *g = Some(st);
                    }
                    if let Ok(mut tg) = tele.lock()
                        && tg.rpc_endpoint.is_some()
                    {
                        tg.rpc_online = Some(is_rpc);
                    }
                    format!("Secondary online ({host}:{port}) — Mode: {mode_lbl}")
                }
                Err(e) => {
                    if let Ok(mut g) = remote.lock() {
                        *g = None;
                    }
                    format!("Secondary offline ({host}:{port}): {e}")
                }
            };
            if let Ok(mut n) = note.lock() {
                *n = Some(msg);
            }
            busy.store(false, std::sync::atomic::Ordering::Relaxed);
            bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
        });
    }

    pub(super) fn send_primary_mode_cmd(
        &mut self,
        ctx: &egui::Context,
        path: &'static str,
        body_json: Option<String>,
        mode_label: &'static str,
    ) {
        let host = self.cfg.secondary_node.host.trim().to_string();
        let port = self.cfg.secondary_node.control_port;
        let token = self.cfg.secondary_node.node_auth_token.trim().to_string();
        if host.is_empty() || port == 0 || token.is_empty() {
            self.status_msg = "Secondary LAN control is not configured (Host/Port/Token).".to_string();
            return;
        }
        if self.lan_cmd_busy.swap(true, std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let primary_busy = self.current_procs().llama;
        if primary_busy && path.starts_with("/mode/") {
            self.lan_reload_pending = true;
        }
        let busy = Arc::clone(&self.lan_cmd_busy);
        let remote = Arc::clone(&self.shared_remote_status);
        let note = Arc::clone(&self.shared_probe_note);
        let tele = Arc::clone(&self.shared_telemetry);
        let bg_ctx = ctx.clone();

        thread::spawn(move || {
            let msg = match crate::runtime::post_secondary_mode(
                &host,
                port,
                &token,
                path,
                body_json.as_deref(),
                1200,
            ) {
                Ok((200, _)) => {
                    thread::sleep(Duration::from_millis(250));
                    if let Ok(st) = crate::runtime::fetch_secondary_status(&host, port, &token, 600) {
                        let is_rpc = st.mode == crate::config::SecondaryMode::Rpc;
                        if let Ok(mut g) = remote.lock() {
                            *g = Some(st);
                        }
                        if let Ok(mut tg) = tele.lock()
                            && tg.rpc_endpoint.is_some()
                        {
                            tg.rpc_online = Some(is_rpc);
                        }
                    }
                    if primary_busy && path.starts_with("/mode/") {
                        format!("Secondary -> {mode_label} requested. Active local chat kept running (click Reload Now to apply).")
                    } else {
                        format!("Secondary switched to {mode_label}.")
                    }
                }
                Ok((423, _)) => "Blocked (423 Locked): Unload the active RPC model before switching Secondary mode.".to_string(),
                Ok((code, body)) => format!("Secondary returned HTTP {code}: {}", body.trim()),
                Err(e) => format!("Failed to reach Secondary ({host}:{port}): {e}"),
            };
            if let Ok(mut n) = note.lock() {
                *n = Some(msg);
            }
            busy.store(false, std::sync::atomic::Ordering::Relaxed);
            bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
        });
    }

    pub(super) fn trigger_primary_peer_model_load(&mut self, ctx: &egui::Context, alias: &str) {
        let trimmed = alias.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let host = self.cfg.secondary_node.host.trim().to_string();
        let port = self.cfg.secondary_node.control_port;
        let token = self.cfg.secondary_node.node_auth_token.trim().to_string();
        if host.is_empty() || port == 0 || token.is_empty() {
            return;
        }
        if self.lan_cmd_busy.swap(true, std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let busy = Arc::clone(&self.lan_cmd_busy);
        let note = Arc::clone(&self.shared_probe_note);
        let bg_ctx = ctx.clone();
        thread::spawn(move || {
            let msg = match crate::runtime::post_secondary_peer_load(&host, port, &token, &trimmed, 1200) {
                Ok((200, _)) => format!("Requested Secondary Peer to load '{trimmed}'."),
                Ok((code, body)) => format!("Peer load HTTP {code}: {}", body.trim()),
                Err(e) => format!("Peer load error: {e}"),
            };
            if let Ok(mut n) = note.lock() {
                *n = Some(msg);
            }
            busy.store(false, std::sync::atomic::Ordering::Relaxed);
            bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
        });
    }

    pub(super) fn reload_primary_after_secondary_change(&mut self, ctx: &egui::Context, procs: &mut ProcStatus) {
        self.lan_reload_pending = false;
        let rpc_online_override = self
            .current_remote_status()
            .map(|st| st.mode == crate::config::SecondaryMode::Rpc);
        if let Some(info) = active_backend_info()
            && !info.routing_set_id.is_empty()
            && let Some(set) = self
                .cfg
                .routing_sets
                .iter()
                .find(|s| s.id == info.routing_set_id)
                .cloned()
        {
            let init_pid = self.active_session_initial_pid(&set.id).map(str::to_string);
            if rpc_online_override == Some(true) {
                let _ = self.ensure_secondary_rpc_ready_for_set(&set, init_pid.as_deref());
            }
            match launch_routing_set_detailed(
                &self.cfg,
                &set,
                init_pid.as_deref(),
                rpc_online_override,
                Arc::clone(&self.llama_console),
                Arc::clone(&self.error_logs),
                console_notifier(ctx.clone(), llama_vp_id()),
            ) {
                Ok(out) => {
                    procs.llama = true;
                    self.set_procs(*procs);
                    self.loaded_label = Some(format!("Routing Set: {} [{}]", set.name, set.mode));
                    self.record_set_rpc_session(&set, out.rpc_endpoint.as_deref());
                    self.status_msg = format!("Reloaded '{}' with updated Secondary node state.", set.name);
                }
                Err(e) => self.push_error(format!("Reload failed: {e}")),
            }
        } else {
            let _ = sync_live_llama_swap_yaml_with_overrides(&self.cfg, &self.session_initial_pid);
            self.status_msg = "Synced llama-swap.yaml with updated Secondary node state.".to_string();
        }
    }

    fn should_lock_secondary_rpc(&self, procs: &ProcStatus) -> bool {
        if !procs.llama || self.active_rpc_session.is_none() {
            return false;
        }
        let tele = self.current_telemetry();
        if tele.swap_reachable {
            if !tele.running_models.is_empty() {
                let running_set_id = active_backend_info()
                    .map(|info| info.routing_set_id)
                    .filter(|id| !id.is_empty());
                let active_set = running_set_id
                    .as_deref()
                    .and_then(|sid| self.cfg.routing_sets.iter().find(|s| s.id == sid))
                    .or_else(|| self.cfg.routing_sets.get(self.cfg.selected_set_idx));
                if let Some(set) = active_set {
                    return tele.running_models.iter().any(|rm| {
                        set.profile_ids.iter().any(|pid| {
                            self.cfg.find_profile(pid).is_some_and(|p| {
                                self.cfg.profile_needs_rpc(p)
                                    && (p.swap_model_id().eq_ignore_ascii_case(&rm.model)
                                        || p.single.alias.trim().eq_ignore_ascii_case(&rm.model))
                            })
                        })
                    });
                }
                return false;
            }
            return self.rpc_session_initial_uses_rpc
                && self
                    .rpc_preload_grace_until
                    .is_some_and(|until| std::time::Instant::now() < until);
        }
        self.rpc_session_initial_uses_rpc
    }

    fn sync_lan_orchestration(&mut self, ctx: &egui::Context, procs: &mut ProcStatus) {
        let role = self.cfg.secondary_node.role;

        // 1. Primary role: sync target, fire instant lock/unlock on edge transitions, update Tray menu
        if role == crate::config::NodeRole::Primary {
            let host = self.cfg.secondary_node.host.trim().to_string();
            let port = self.cfg.secondary_node.control_port;
            let token = self.cfg.secondary_node.node_auth_token.trim().to_string();
            let want_lock = self.should_lock_secondary_rpc(procs);
            let desired = if !host.is_empty() && port > 0 && !token.is_empty() {
                Some(PrimaryLanTarget {
                    host: host.clone(),
                    control_port: port,
                    token: token.clone(),
                    want_rpc_lock: want_lock,
                })
            } else {
                None
            };

            let prev_lock = self
                .last_synced_lan_target
                .as_ref()
                .map(|t| t.want_rpc_lock)
                .unwrap_or(false);
            if desired != self.last_synced_lan_target {
                if let Ok(mut g) = self.shared_lan_target.lock() {
                    *g = desired.clone();
                }
                if let Some(ref d) = desired
                    && d.want_rpc_lock != prev_lock
                {
                    if d.want_rpc_lock {
                        let (h, p, tok) = (d.host.clone(), d.control_port, d.token.clone());
                        thread::spawn(move || {
                            let _ = crate::runtime::post_secondary_rpc_lock(&h, p, &tok, true, 10, 500);
                        });
                    } else {
                        self.send_secondary_auto_standby(ctx);
                    }
                }
                self.last_synced_lan_target = desired;
            }

            let remote = self.current_remote_status();
            let tray_show = remote.is_some();
            let tray_locked = want_lock || remote.as_ref().map(|r| r.rpc_locked).unwrap_or(false);
            self.tray
                .set_secondary_state(tray_show, tray_locked, &self.cfg.secondary_node.label);
        } else {
            if self.last_synced_lan_target.is_some() {
                if let Ok(mut g) = self.shared_lan_target.lock() {
                    *g = None;
                }
                self.last_synced_lan_target = None;
            }
            self.tray.set_secondary_state(false, false, "");
        }

        // 2. Secondary role: maintain HTTP control listener, publish live status & execute remote actions
        if role == crate::config::NodeRole::Secondary {
            let bind_ip = if self.cfg.secondary_node.bind_ip.trim().is_empty() {
                "0.0.0.0".to_string()
            } else {
                self.cfg.secondary_node.bind_ip.trim().to_string()
            };
            let port = self.cfg.secondary_node.control_port;
            let want_sig = (bind_ip.clone(), port);
            if self.secondary_server_sig.as_ref() != Some(&want_sig) {
                self.secondary_server = None;
                if port > 0 {
                    let wake_ctx = ctx.clone();
                    match crate::runtime::SecondaryControlServer::start_with_wake(
                        &bind_ip,
                        port,
                        Arc::clone(&self.secondary_state),
                        Some(Arc::new(move || {
                            wake_ctx.request_repaint_of(egui::ViewportId::ROOT);
                        })),
                    ) {
                        Ok(srv) => {
                            self.secondary_server = Some(srv);
                            self.secondary_server_sig = Some(want_sig);
                            self.status_msg = format!("Secondary control server listening on {bind_ip}:{port}");
                        }
                        Err(e) => {
                            self.secondary_server_sig = Some(want_sig);
                            self.push_error(e);
                        }
                    }
                }
            }

            // Refresh Secondary status snapshot & drain pending actions
            let tele = self.current_telemetry();
            let active_mode = if procs.rpc_server {
                crate::config::SecondaryMode::Rpc
            } else if procs.llama {
                crate::config::SecondaryMode::Peer
            } else {
                crate::config::SecondaryMode::Standby
            };
            let available_aliases: Vec<String> = self
                .cfg
                .routing_sets
                .get(self.cfg.selected_set_idx)
                .or_else(|| self.cfg.routing_sets.first())
                .map(|set| {
                    set.profile_ids
                        .iter()
                        .filter_map(|pid| self.cfg.find_profile(pid))
                        .map(|p| {
                            let al = p.single.alias.trim();
                            if !al.is_empty() {
                                al.to_string()
                            } else {
                                p.swap_model_id()
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let loaded_alias = tele
                .running_models
                .first()
                .map(|m| m.model.clone())
                .unwrap_or_default();

            let mut actions: Vec<crate::runtime::NodeControlAction> = Vec::new();
            if let Ok(mut st) = self.secondary_state.lock() {
                st.auth_token = self.cfg.secondary_node.node_auth_token.trim().to_string();
                st.allowed_primary_ip = self.cfg.secondary_node.allowed_primary_ip.trim().to_string();
                st.status.mode = active_mode;
                st.status.peer_port = self.cfg.secondary_node.peer_port;
                st.status.rpc_port = self.cfg.secondary_node.rpc_port;
                st.status.rpc_backend = if procs.rpc_server {
                    self.active_secondary_rpc_backend
                } else {
                    self.cfg.secondary_node.active_rpc_backend
                };
                st.status.available_rpc_backends = self
                    .cfg
                    .secondary_node
                    .available_rpc_backends()
                    .into_iter()
                    .map(|b| b.as_str().to_string())
                    .collect();
                st.status.available_aliases = available_aliases;
                st.status.loaded_model_alias = loaded_alias;
                if active_mode == crate::config::SecondaryMode::Peer {
                    let sp = crate::runtime::backend_speed_snapshot();
                    st.status.gen_state = sp.phase.as_str().to_string();
                    st.status.pp_tok_x10 = sp
                        .pp_tok_s
                        .filter(|v| v.is_finite() && *v >= 0.0)
                        .map(|v| (v * 10.0).round() as u32);
                    st.status.tg_tok_x10 = sp
                        .tg_tok_s
                        .filter(|v| v.is_finite() && *v >= 0.0)
                        .map(|v| (v * 10.0).round() as u32);
                } else {
                    st.status.gen_state.clear();
                    st.status.pp_tok_x10 = None;
                    st.status.tg_tok_x10 = None;
                }
                if let Some(ref gpu) = tele.gpu_vram {
                    st.status.vram_used_mib = gpu.pooled_used_mib();
                    st.status.vram_total_mib = gpu.pooled_total_mib();
                    st.status.llm_vram_mib = gpu.llm_vram_mib;
                    st.status.shared_used_mib = gpu.shared_used_mib;
                    st.status.shared_total_mib = gpu.shared_total_mib;
                    st.status.gpu_name = gpu.name.clone();
                }
                while let Some(a) = st.pending_actions.pop_front() {
                    actions.push(a);
                }
            }

            for action in actions {
                match action {
                    crate::runtime::NodeControlAction::SetStandby => {
                        crate::runtime::stop_secondary_worker();
                        procs.llama = false;
                        procs.rpc_server = false;
                        self.loaded_label = None;
                        self.set_procs(*procs);
                        self.status_msg = "Secondary switched to Standby (0 MB inference VRAM).".to_string();
                    }
                    crate::runtime::NodeControlAction::SetRpc { backend } => {
                        let target_backend =
                            backend.unwrap_or(self.cfg.secondary_node.active_rpc_backend);
                        self.switch_local_secondary_rpc(procs, target_backend);
                    }
                    crate::runtime::NodeControlAction::SetPeer { model } => {
                        crate::runtime::stop_tracked_rpc_server();
                        procs.rpc_server = false;
                        if let Some(set) = self
                            .cfg
                            .routing_sets
                            .get(self.cfg.selected_set_idx)
                            .or_else(|| self.cfg.routing_sets.first())
                            .cloned()
                        {
                            let mut peer_cfg = self.cfg.clone();
                            peer_cfg.server_host = bind_ip.clone();
                            peer_cfg.server_port = self.cfg.secondary_node.peer_port;
                            let target_pid = model.as_deref().and_then(|wanted| {
                                set.profile_ids.iter().find(|pid| {
                                    self.cfg.find_profile(pid).is_some_and(|p| {
                                        p.single.alias.trim().eq_ignore_ascii_case(wanted)
                                            || p.swap_model_id().eq_ignore_ascii_case(wanted)
                                    })
                                })
                            });
                            match launch_routing_set_detailed(
                                &peer_cfg,
                                &set,
                                target_pid.map(String::as_str),
                                Some(false),
                                Arc::clone(&self.llama_console),
                                Arc::clone(&self.error_logs),
                                console_notifier(ctx.clone(), llama_vp_id()),
                            ) {
                                Ok(_) => {
                                    procs.llama = true;
                                    self.loaded_label = Some(format!(
                                        "Peer: {} (:{})",
                                        set.name, self.cfg.secondary_node.peer_port
                                    ));
                                    self.set_procs(*procs);
                                    self.status_msg = format!(
                                        "Secondary entered Peer mode on :{} ({}).",
                                        self.cfg.secondary_node.peer_port, set.name
                                    );
                                }
                                Err(e) => self.push_error(format!("Secondary Peer launch failed: {e}")),
                            }
                        } else {
                            self.push_error("Secondary Peer mode requires at least one Routing Set.".to_string());
                        }
                    }
                    crate::runtime::NodeControlAction::PeerLoad { model } => {
                        let peer_port = self.cfg.secondary_node.peer_port;
                        let note = Arc::clone(&self.shared_probe_note);
                        let bg_ctx = ctx.clone();
                        thread::spawn(move || {
                            let msg = match crate::runtime::trigger_peer_upstream_load(peer_port, &model) {
                                Ok(code) => format!("Secondary Peer triggered load of '{model}' (HTTP {code})."),
                                Err(e) => format!("Secondary Peer load failed for '{model}': {e}"),
                            };
                            if let Ok(mut n) = note.lock() {
                                *n = Some(msg);
                            }
                            bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                        });
                    }
                }
            }
        } else if self.secondary_server.is_some() {
            self.secondary_server = None;
            self.secondary_server_sig = None;
        }
    }

    pub(super) fn switch_local_secondary_standby(&mut self, procs: &mut ProcStatus) {
        crate::runtime::stop_secondary_worker();
        procs.llama = false;
        procs.rpc_server = false;
        self.loaded_label = None;
        self.set_procs(*procs);
        self.status_msg = "Secondary switched to Standby (0 MB inference VRAM).".to_string();
    }

    pub(super) fn switch_local_secondary_rpc(
        &mut self,
        procs: &mut ProcStatus,
        backend: crate::config::RpcBackendKind,
    ) {
        match crate::runtime::launch_rpc_server(&self.cfg, backend) {
            Ok(pid) => {
                self.active_secondary_rpc_backend = backend;
                if self.cfg.secondary_node.active_rpc_backend != backend {
                    self.cfg.secondary_node.active_rpc_backend = backend;
                    let _ = self.cfg.save();
                }
                procs.llama = false;
                procs.rpc_server = true;
                self.loaded_label = Some(format!(
                    "RPC Worker [{}] (:{} PID {pid})",
                    backend.short_label(),
                    self.cfg.secondary_node.rpc_port
                ));
                self.set_procs(*procs);
                self.status_msg = format!(
                    "Secondary entered {} RPC mode on port {} (PID {pid}).",
                    backend.label(),
                    self.cfg.secondary_node.rpc_port
                );
            }
            Err(e) => self.push_error(e),
        }
    }

    pub(super) fn send_secondary_auto_standby(&self, ctx: &egui::Context) {
        if self.cfg.secondary_node.role != crate::config::NodeRole::Primary {
            return;
        }
        let host = self.cfg.secondary_node.host.trim().to_string();
        let port = self.cfg.secondary_node.control_port;
        let token = self.cfg.secondary_node.node_auth_token.trim().to_string();
        if host.is_empty() || port == 0 || token.is_empty() {
            return;
        }
        let remote = Arc::clone(&self.shared_remote_status);
        let tele = Arc::clone(&self.shared_telemetry);
        let note = Arc::clone(&self.shared_probe_note);
        let target_guard = Arc::clone(&self.shared_lan_target);
        let bg_ctx = ctx.clone();

        thread::spawn(move || {
            let _ = crate::runtime::post_secondary_rpc_lock(&host, port, &token, false, 10, 500);
            // Abort standby if Primary already started a new RPC session in the meantime
            let re_locked = target_guard
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|t| t.want_rpc_lock))
                .unwrap_or(false);
            if re_locked {
                return;
            }
            if let Ok(st) = crate::runtime::fetch_secondary_status(&host, port, &token, 500)
                && st.mode == crate::config::SecondaryMode::Rpc
                && let Ok((200, _)) = crate::runtime::post_secondary_mode(
                    &host,
                    port,
                    &token,
                    "/mode/standby",
                    None,
                    1000,
                )
            {
                thread::sleep(Duration::from_millis(250));
                if let Ok(st2) = crate::runtime::fetch_secondary_status(&host, port, &token, 500) {
                    let is_rpc = st2.mode == crate::config::SecondaryMode::Rpc;
                    if let Ok(mut g) = remote.lock() {
                        *g = Some(st2);
                    }
                    if let Ok(mut tg) = tele.lock()
                        && tg.rpc_endpoint.is_some()
                    {
                        tg.rpc_online = Some(is_rpc);
                    }
                }
                if let Ok(mut n) = note.lock() {
                    *n = Some("Secondary auto-switched to Standby (0 MB VRAM).".to_string());
                }
                bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
    }

    pub(super) fn ensure_secondary_rpc_ready_for_profile(
        &mut self,
        prof: &crate::config::ModelProfile,
    ) -> (Option<bool>, bool) {
        if !self.cfg.profile_needs_rpc(prof) {
            return (None, false);
        }
        let wanted = self.cfg.rpc_backend_for_profile(prof);
        self.ensure_secondary_rpc_ready(wanted)
    }

    pub(super) fn ensure_secondary_rpc_ready_for_set(
        &mut self,
        set: &crate::config::RoutingSet,
        init_pid: Option<&str>,
    ) -> (Option<bool>, bool) {
        let eff_init = set
            .effective_initial_pid(init_pid)
            .and_then(|pid| self.cfg.find_profile(pid));
        if let Some(p) = eff_init
            && self.cfg.profile_needs_rpc(p)
        {
            let wanted = self.cfg.rpc_backend_for_profile(p);
            self.ensure_secondary_rpc_ready(wanted)
        } else {
            (None, false)
        }
    }

    /// Ensures the Secondary node is running the requested RPC backend before launching an RPC profile.
    /// Automatically wakes Secondary from `Standby` -> `RPC` (selecting `llama.cpp` or `ik_llama`) and
    /// switches backends when changing between `llama.cpp` and `ik_llama` RPC profiles.
    /// Returns `(forced_rpc_online_hint, woke_from_standby)`.
    fn ensure_secondary_rpc_ready(
        &mut self,
        wanted: crate::config::RpcBackendKind,
    ) -> (Option<bool>, bool) {
        if self.cfg.secondary_node.role != crate::config::NodeRole::Primary {
            return (None, false);
        }
        let host = self.cfg.secondary_node.host.trim().to_string();
        let ctrl_port = self.cfg.secondary_node.control_port;
        let token = self.cfg.secondary_node.node_auth_token.trim().to_string();
        if host.is_empty() || ctrl_port == 0 || token.is_empty() {
            return (None, false);
        }

        let rem = match self.current_remote_status() {
            Some(st) => st,
            None => match crate::runtime::fetch_secondary_status(&host, ctrl_port, &token, 400) {
                Ok(st) => {
                    if let Ok(mut g) = self.shared_remote_status.lock() {
                        *g = Some(st.clone());
                    }
                    st
                }
                Err(_) => return (None, false),
            },
        };

        if rem.mode == crate::config::SecondaryMode::Peer {
            if let Ok(mut buf) = self.llama_console.lock() {
                buf.push(
                    "[LAN RPC] Secondary is currently in Peer mode — leaving it untouched; switch Secondary to Standby or RPC to pool VRAM.".to_string(),
                );
            }
            return (None, false);
        }

        let rpc_ep = self.cfg.secondary_node.rpc_endpoint();

        // Already in the right RPC mode & backend
        if rem.mode == crate::config::SecondaryMode::Rpc && rem.rpc_backend == wanted {
            let port_ready = rpc_ep
                .as_deref()
                .map(|ep| crate::runtime::probe_tcp_endpoint(ep, 250))
                .unwrap_or(true);
            return (if port_ready { Some(true) } else { None }, false);
        }

        // Verify Secondary has the requested RPC worker configured
        let has_target = rem
            .available_rpc_backends
            .iter()
            .any(|b| b.eq_ignore_ascii_case(wanted.as_str()));
        if !has_target {
            let warn = format!(
                "[LAN RPC] Secondary does not have {} RPC Exe configured (set it in Secondary -> Edit Mode -> SETUP -> LAN & Nodes).",
                wanted.label()
            );
            if let Ok(mut buf) = self.llama_console.lock() {
                buf.push(warn.clone());
            }
            self.status_msg = warn;
            return (None, false);
        }

        // If Primary itself holds the RPC lock (direct switch from llama.cpp RPC <-> ik_llama RPC),
        // stop our outgoing backend and release the lock before switching Secondary's worker.
        if rem.rpc_locked {
            if self.has_active_rpc_session() {
                stop_tracked_backend();
                let _ = crate::runtime::post_secondary_rpc_lock(&host, ctrl_port, &token, false, 10, 500);
            } else {
                return (None, false);
            }
        }

        let woke_from_standby = rem.mode == crate::config::SecondaryMode::Standby;
        let body = format!(r#"{{"backend":"{}"}}"#, wanted.as_str());
        if let Ok((200, _)) =
            crate::runtime::post_secondary_mode(&host, ctrl_port, &token, "/mode/rpc", Some(&body), 1000)
        {
            for _ in 0..16 {
                thread::sleep(Duration::from_millis(250));
                if let Ok(st) = crate::runtime::fetch_secondary_status(&host, ctrl_port, &token, 500)
                    && st.mode == crate::config::SecondaryMode::Rpc
                    && st.rpc_backend == wanted
                {
                    let port_ready = rpc_ep
                        .as_deref()
                        .map(|ep| crate::runtime::probe_tcp_endpoint(ep, 250))
                        .unwrap_or(true);
                    if let Ok(mut g) = self.shared_remote_status.lock() {
                        *g = Some(st);
                    }
                    if port_ready {
                        if let Ok(mut tg) = self.shared_telemetry.lock()
                            && tg.rpc_endpoint.is_some()
                        {
                            tg.rpc_online = Some(true);
                        }
                        // Brief settle so the probe socket finishes closing before llama-server connects
                        thread::sleep(Duration::from_millis(150));
                        if let Ok(mut buf) = self.llama_console.lock() {
                            if woke_from_standby {
                                buf.push(format!(
                                    "[LAN RPC] Auto-started Secondary {} RPC worker from Standby.",
                                    wanted.label()
                                ));
                            } else {
                                buf.push(format!(
                                    "[LAN RPC] Auto-switched Secondary RPC worker -> {} to match profile.",
                                    wanted.label()
                                ));
                            }
                        }
                        return (Some(true), woke_from_standby);
                    }
                }
            }
            return (None, woke_from_standby);
        }

        (None, false)
    }
}