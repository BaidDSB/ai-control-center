//! MODULE: src/config/app_config.rs
//! OWNS: Root `AppConfig` struct (`config.toml`), path helpers, strict RPC gating, and twin resolution.
//! DEPENDS_ON: config::{engine, model, node, routing, ui_prefs}, platform, schema
//! INVARIANTS: `profile_needs_rpc` allows ONLY `llama_cpp` and `ik_llama` when `use_rpc == true`.
//! TESTS: tests/config_tests.rs

use super::engine::{EngineFamily, EngineVersion, RpcBackendKind};
use super::model::{ModelDirs, ModelGroup, ModelProfile, ProfileRpcPolicy};
use super::node::{PlusConfig, RpcFallbackPolicy, SecondaryNodeConfig};
use super::routing::{RoutingMode, RoutingSet, extract_normalized_host};
use super::ui_prefs::UiPrefs;
use crate::platform::default_exe_name;
use crate::schema::{EngineSchema, get_engine_schema};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const CONFIG_SCHEMA_VERSION: u32 = 2;

/// Global filesystem paths for models, aux files, engines, router outputs, and integrations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PathsConfig {
    pub models_dir: String,
    pub mmproj_dir: String,
    pub mtp_dir: String,
    pub engines_dir: String,
    pub llama_swap_exe: String,
    pub llama_swap_yaml: String,
    pub router_ini: String,
    pub help_md: String,
    pub opencode_config: String,
    pub favicon: String,
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self {
            models_dir: String::new(),
            mmproj_dir: String::new(),
            mtp_dir: String::new(),
            engines_dir: String::new(),
            llama_swap_exe: String::new(),
            llama_swap_yaml: "llama-swap.yaml".to_string(),
            router_ini: "models.ini".to_string(),
            help_md: "help.md".to_string(),
            opencode_config: String::new(),
            favicon: String::new(),
        }
    }
}

/// Generic chat frontend launcher settings (Open WebUI or any user-configured web UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrontendConfig {
    pub name: String,
    pub exe: String,
    pub work_dir: String,
    pub args: String,
    pub port: u16,
    pub url: String,
}

impl Default for FrontendConfig {
    fn default() -> Self {
        Self {
            name: "Frontend".to_string(),
            exe: String::new(),
            work_dir: String::new(),
            args: "serve --port {port}".to_string(),
            port: 3000,
            url: "http://127.0.0.1:{port}".to_string(),
        }
    }
}

impl FrontendConfig {
    pub fn effective_name(&self) -> &str {
        let n = self.name.trim();
        if n.is_empty() { "Frontend" } else { n }
    }

    pub fn effective_exe_path(&self) -> PathBuf {
        let exe = self.exe.trim();
        if exe.is_empty() {
            return PathBuf::new();
        }
        let p = Path::new(exe);
        if p.is_absolute() || self.work_dir.trim().is_empty() {
            p.to_path_buf()
        } else {
            Path::new(self.work_dir.trim()).join(exe)
        }
    }

    pub fn effective_exe_name(&self) -> String {
        self.effective_exe_path()
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .unwrap_or_else(|| default_exe_name("open-webui"))
    }

    pub fn effective_args(&self) -> Vec<String> {
        let port_s = self.port.to_string();
        let raw = self.args.trim();
        if raw.is_empty() {
            return vec!["serve".to_string(), "--port".to_string(), port_s];
        }
        raw.split_whitespace()
            .map(|tok| tok.replace("{port}", &port_s))
            .collect()
    }

    pub fn effective_url(&self) -> String {
        let port_s = self.port.to_string();
        let raw = self.url.trim();
        if raw.is_empty() {
            format!("http://127.0.0.1:{port_s}")
        } else {
            raw.replace("{port}", &port_s)
        }
    }
}

/// Primary router/API bind target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub server_host: String,
    pub server_port: u16,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            server_host: "127.0.0.1".to_string(),
            server_port: 8080,
        }
    }
}

/// Root persisted application configuration (`config.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub config_version: u32,
    pub ui: UiPrefs,
    pub paths: PathsConfig,
    pub frontend: FrontendConfig,
    pub network: NetworkConfig,
    pub secondary: SecondaryNodeConfig,
    pub plus: PlusConfig,
    pub selected_set_idx: usize,
    pub selected_group_idx: usize,
    pub selected_profile_idx: usize,
    pub engines: Vec<EngineFamily>,
    pub groups: Vec<ModelGroup>,
    pub routing_sets: Vec<RoutingSet>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            config_version: CONFIG_SCHEMA_VERSION,
            ui: UiPrefs::default(),
            paths: PathsConfig::default(),
            frontend: FrontendConfig::default(),
            network: NetworkConfig::default(),
            secondary: SecondaryNodeConfig::default(),
            plus: PlusConfig::default(),
            selected_set_idx: 0,
            selected_group_idx: 0,
            selected_profile_idx: 0,
            engines: vec![EngineFamily::default()],
            groups: vec![ModelGroup::default()],
            routing_sets: vec![RoutingSet::default()],
        }
    }
}

impl AppConfig {
    /// Resolves a relative filename against `config_dir` so spawned child processes always get absolute paths.
    pub fn resolve_config_relative(config_dir: &Path, raw: &str) -> PathBuf {
        let trimmed = raw.trim();
        let p = Path::new(trimmed);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            config_dir.join(trimmed)
        }
    }

    pub fn model_dirs(&self) -> ModelDirs<'_> {
        ModelDirs {
            models: &self.paths.models_dir,
            mmproj: &self.paths.mmproj_dir,
            mtp: &self.paths.mtp_dir,
        }
    }

    pub fn find_profile(&self, profile_id: &str) -> Option<&ModelProfile> {
        self.groups
            .iter()
            .flat_map(|g| g.profiles.iter())
            .find(|p| p.id == profile_id)
    }

    pub fn find_engine_family(&self, family_id: &str) -> Option<&EngineFamily> {
        self.engines.iter().find(|f| f.id == family_id)
    }

    /// Resolves `(family, version, schema)` for a profile with clean fallback to built-in schemas.
    pub fn resolve_profile_engine(
        &self,
        prof: &ModelProfile,
    ) -> (Option<&EngineFamily>, Option<&EngineVersion>, EngineSchema) {
        let fam = self.find_engine_family(&prof.engine_family_id);
        let ver = fam.and_then(|f| f.find_version(&prof.engine_version_id));
        let schema_id = fam.map(|f| f.schema_id.as_str()).unwrap_or("generic_custom");
        (fam, ver, get_engine_schema(schema_id))
    }

    /// True ONLY when `prof.use_rpc` is ON and its engine schema is `llama_cpp` or `ik_llama`.
    pub fn profile_needs_rpc(&self, prof: &ModelProfile) -> bool {
        if !prof.use_rpc {
            return false;
        }
        let (_, _, schema) = self.resolve_profile_engine(prof);
        schema.supports_rpc && matches!(schema.schema_id.as_str(), "llama_cpp" | "ik_llama")
    }

    /// Returns the required Secondary RPC worker backend for `prof`.
    pub fn rpc_backend_for_profile(&self, prof: &ModelProfile) -> RpcBackendKind {
        let (_, _, schema) = self.resolve_profile_engine(prof);
        if schema.schema_id == "ik_llama" {
            RpcBackendKind::IkLlama
        } else {
            RpcBackendKind::LlamaCpp
        }
    }

    /// Resolves per-profile RPC policy, falling back to `secondary.rpc_fallback`.
    pub fn effective_rpc_policy(&self, prof: &ModelProfile) -> ProfileRpcPolicy {
        prof.rpc_policy.unwrap_or(match self.secondary.rpc_fallback {
            RpcFallbackPolicy::Auto => ProfileRpcPolicy::Auto,
            RpcFallbackPolicy::Strict => ProfileRpcPolicy::Strict,
        })
    }

    /// Returns the active RPC endpoint for `prof`, or `None` when disabled/unsupported/offline-fallback.
    pub fn effective_rpc_for_profile(
        &self,
        prof: &ModelProfile,
        rpc_reachable: Option<bool>,
    ) -> Option<String> {
        if !self.profile_needs_rpc(prof) {
            return None;
        }
        if rpc_reachable == Some(false) && self.effective_rpc_policy(prof) != ProfileRpcPolicy::Strict
        {
            return None;
        }
        self.secondary.rpc_endpoint()
    }

    /// Resolves `(effective_profile, active_rpc_endpoint, used_paired_twin)` for launch or YAML/INI.
    pub fn resolve_slot_profile<'a>(
        &'a self,
        prof: &'a ModelProfile,
        rpc_reachable: Option<bool>,
    ) -> (&'a ModelProfile, Option<String>, bool) {
        if !self.profile_needs_rpc(prof) {
            return (prof, None, false);
        }
        let policy = self.effective_rpc_policy(prof);
        if rpc_reachable == Some(false)
            && policy == ProfileRpcPolicy::PairedFallback
            && !prof.paired_local_profile_id.trim().is_empty()
            && let Some(twin) = self.find_profile(&prof.paired_local_profile_id)
            && !self.profile_needs_rpc(twin)
        {
            return (twin, None, true);
        }
        let ep = self.effective_rpc_for_profile(prof, rpc_reachable);
        (prof, ep, false)
    }

    /// Warns if a `llama-swap` Routing Set combines `--rpc` and an enabled `peer` on the same host/IP.
    pub fn detect_rpc_peer_collisions(&self, set: &RoutingSet) -> Vec<String> {
        if set.mode != RoutingMode::LlamaSwap {
            return Vec::new();
        }
        let mut rpc_hosts = HashSet::new();
        for pid in &set.profile_ids {
            if let Some(p) = self.find_profile(pid)
                && let Some(ep) = self.effective_rpc_for_profile(p, None)
                && let Some(h) = extract_normalized_host(&ep)
            {
                rpc_hosts.insert(h);
            }
        }
        if rpc_hosts.is_empty() {
            return Vec::new();
        }
        let mut warnings = Vec::new();
        for peer in &set.peers {
            if !peer.enabled {
                continue;
            }
            if let Some(ph) = extract_normalized_host(&peer.proxy)
                && rpc_hosts.contains(&ph)
            {
                warnings.push(format!(
                    "Peer '{}' ({}) shares host '{ph}' with an RPC profile in '{}'.",
                    peer.name, peer.proxy, set.name
                ));
            }
        }
        warnings
    }

    /// Clamps selection indices to valid bounds after load or deletion.
    pub fn clamp_selections(&mut self) {
        if self.routing_sets.is_empty() {
            self.selected_set_idx = 0;
        } else {
            self.selected_set_idx = self.selected_set_idx.min(self.routing_sets.len() - 1);
        }
        if self.groups.is_empty() {
            self.selected_group_idx = 0;
            self.selected_profile_idx = 0;
        } else {
            self.selected_group_idx = self.selected_group_idx.min(self.groups.len() - 1);
            let prof_len = self.groups[self.selected_group_idx].profiles.len();
            self.selected_profile_idx = if prof_len == 0 {
                0
            } else {
                self.selected_profile_idx.min(prof_len - 1)
            };
        }
    }
}