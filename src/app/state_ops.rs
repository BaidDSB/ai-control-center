//! MODULE: src/app/state_ops.rs
//! OWNS: `AppState` worker synchronization, async scan/probe triggers, help.md reload & Secondary lifecycle.
//! DEPENDS_ON: app::state, config, runtime, workers, AppPatch
//! INVARIANTS: All filesystem/probe triggers dispatch via `ProbeWorker`; `&Path` parameters throughout.
//! TESTS: tests/app_tests.rs

use super::state::AppState;
use crate::AppPatch;
use crate::config::{AppConfig, HelpMap, RoutingMode, parse_help_markdown, parse_help_markdown_str};
use crate::runtime::{CompanionProbe, RunningState};
use crate::workers::{ProbeCmd, TelemetryTarget};
use std::path::Path;

#[cfg(feature = "plus")]
use crate::config::NodeRole;
#[cfg(feature = "plus")]
use crate::runtime::{SecondaryControlServer, SecondaryServerConfig};
#[cfg(feature = "plus")]
use crate::workers::LanCmd;

impl AppState {
    /// Pushes updated process/API/companion probe parameters to `TelemetryWorker` (and `LanWorker`).
    pub fn sync_worker_targets(&self) {
        self.telemetry
            .update_target(build_telemetry_target(&self.cfg, &self.running));
        self.sync_lan_target();
    }

    /// Pushes updated Secondary config & RPC lock lease to `LanWorker` without disturbing telemetry.
    pub fn sync_lan_target(&self) {
        #[cfg(feature = "plus")]
        self.lan.send(LanCmd::UpdateConfig {
            secondary: Box::new(self.cfg.secondary.clone()),
            lock_rpc: self.should_lock_secondary_rpc(),
        });
    }

    pub fn trigger_initial_scans(&mut self) {
        if !self.cfg.paths.models_dir.trim().is_empty() {
            self.probe.send(ProbeCmd::ScanModels {
                tag: "gguf".to_string(),
                dir: self.cfg.paths.models_dir.clone(),
                exts: vec!["gguf".to_string()],
            });
        }
        let dirs = self.cfg.model_dirs();
        if !dirs.effective_mmproj().trim().is_empty() {
            self.probe.send(ProbeCmd::ScanModels {
                tag: "mmproj".to_string(),
                dir: dirs.effective_mmproj().to_string(),
                exts: vec!["gguf".to_string()],
            });
        }
        if !dirs.effective_mtp().trim().is_empty() {
            self.probe.send(ProbeCmd::ScanModels {
                tag: "mtp".to_string(),
                dir: dirs.effective_mtp().to_string(),
                exts: vec!["gguf".to_string()],
            });
        }
        if self.running.backend.is_none()
            && let Some(ep) = self.cfg.secondary.rpc_endpoint()
        {
            self.probe.send(ProbeCmd::ProbeRpcOnce { endpoint: ep });
        }
    }

    pub fn reload_help_map(&mut self) {
        self.help_map = load_help_map(&self.config_dir, &self.cfg, &self.patch);
    }

    /// Requests a background GGUF capability probe if not already cached or queued.
    pub fn ensure_gguf_probed(&mut self, rel_path: &str) {
        let key = rel_path.trim();
        if key.is_empty() || self.gguf_cache.contains_key(key) || self.gguf_pending.contains(key) {
            return;
        }
        self.gguf_pending.insert(key.to_string());
        self.probe.send(ProbeCmd::ProbeGguf {
            key: key.to_string(),
            models_dir: self.cfg.paths.models_dir.clone(),
            rel_path: key.to_string(),
        });
    }

    /// Starts or stops the Plus Secondary HTTP control listener to match `cfg.secondary.role`.
    pub fn ensure_secondary_server_lifecycle(&mut self) {
        #[cfg(feature = "plus")]
        {
            if self.cfg.secondary.role == NodeRole::Secondary {
                if self.secondary_server.is_none() {
                    let scfg = SecondaryServerConfig {
                        bind_ip: self.cfg.secondary.bind_ip.clone(),
                        control_port: self.cfg.secondary.control_port,
                        auth_token: self.cfg.secondary.auth_token.clone(),
                        allowed_primary_ip: self.cfg.secondary.allowed_primary_ip.clone(),
                        wake_cb: self.wake.clone(),
                    };
                    match SecondaryControlServer::start(scfg) {
                        Ok(srv) => {
                            self.status_msg = format!(
                                "Secondary listening on {}:{}",
                                self.cfg.secondary.bind_ip, srv.local_port
                            );
                            self.secondary_server = Some(srv);
                        }
                        Err(e) => {
                            self.process.push_error(e.clone());
                            self.status_msg = e;
                        }
                    }
                }
            } else {
                self.secondary_server = None;
            }
        }
    }
}

pub(super) fn build_telemetry_target(cfg: &AppConfig, running: &RunningState) -> TelemetryTarget {
    let is_swap = running
        .backend
        .as_ref()
        .is_some_and(|b| b.routing_mode == RoutingMode::LlamaSwap.as_str());
    let probes = cfg
        .plus
        .companion_services
        .iter()
        .map(|s| CompanionProbe {
            port: if s.enabled { s.check_port } else { 0 },
            process_name: if s.enabled {
                s.check_process.clone()
            } else {
                String::new()
            },
        })
        .collect();
    TelemetryTarget {
        api_host: cfg.network.server_host.clone(),
        api_port: cfg.network.server_port,
        is_llama_swap: is_swap,
        running_state: running.clone(),
        companion_probes: probes,
    }
}

pub(super) fn load_help_map(config_dir: &Path, cfg: &AppConfig, patch: &AppPatch) -> HelpMap {
    let path = AppConfig::resolve_config_relative(config_dir, &cfg.paths.help_md);
    let from_disk = parse_help_markdown(&path);
    if !from_disk.is_empty() {
        return from_disk;
    }
    patch
        .embedded_help_md
        .map(parse_help_markdown_str)
        .unwrap_or_default()
}