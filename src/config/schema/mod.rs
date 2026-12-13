mod engines;
mod persistence;
mod portable;
mod profiles;
mod routing;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};


pub use engines::*;
pub use persistence::*;
pub use portable::*;
pub use profiles::*;
pub use routing::*;

pub const CONFIG_FILE_V3: &str = "control_center_config_v3.toml";

pub(super) fn default_svc_enabled() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct CompanionService {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub start_cmd: String,
    #[serde(default)]
    pub stop_cmd: String,
    #[serde(default)]
    pub check_port: u16,
    #[serde(default)]
    pub check_process: String,
    #[serde(default)]
    pub url: String,
    #[serde(default = "default_svc_enabled")]
    pub enabled: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct QuickScript {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub path: String,
}
pub(super) const LEGACY_V2_CFG: &str = "control_center_config.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    OledBlack,
    Grey,
    Light,
}

pub(super) fn default_fit_target() -> u32 { 1024 }
pub(super) fn default_load_mode() -> String { "auto".to_string() }
pub(super) fn default_cache_ram() -> i32 { -1 }
pub(super) fn default_verbosity() -> i32 { -1 }
pub(super) fn default_llama_exe() -> String { crate::platform::default_exe_name("llama-server") }
pub(super) fn default_accent() -> [u8; 3] { [59, 130, 246] }
pub(super) fn default_ttl() -> u32 { 600 }
pub(super) fn default_auto_unload_enabled() -> bool { true }
pub(super) fn default_host() -> String { "127.0.0.1".to_string() }
pub(super) fn default_port() -> u16 { 8080 }
pub(super) fn default_set_mode() -> String { "llama_swap".to_string() }

pub fn migrate_engine_path(p: &str) -> String {
    p.replace(r"\Llama.cpp\", r"\Engines\")
        .replace(r"\Llama.cpp", r"\Engines")
        .replace(r"\llama.cpp\", r"\Engines\")
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}


#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StackConfig {
    pub app_title: String,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub theme_user_override: bool,
    #[serde(default = "default_accent")]
    pub accent_rgb: [u8; 3],
    #[serde(default)]
    pub accent_oled_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub accent_grey_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub accent_light_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub show_vram_sparkline: bool,
    pub llama_dir: String,
    pub llama_swap_exe: String,
    pub llama_swap_yaml_path: String,
    pub help_md_path: String,
    #[serde(default)]
    pub saved_engines: Vec<EnginePreset>,
    #[serde(default)]
    pub engine_families: Vec<EngineFamily>,
    pub models_dir: String,
    #[serde(default)]
    pub mmproj_dir: String,
    #[serde(default)]
    pub mtp_dir: String,
    #[serde(default)]
    pub opencode_config_path: String,
    pub owu_scripts_dir: String,
    pub update_owu_bat: String,
    pub update_python_bat: String,
    pub favicon_path: String,
    pub router_ini_path: String,
    #[serde(default = "default_host")]
    pub server_host: String,
    #[serde(default = "default_port")]
    pub server_port: u16,
    pub owu_port: u16,
    #[serde(default)]
    pub frontend_name: String,
    #[serde(default)]
    pub frontend_exe: String,
    #[serde(default)]
    pub frontend_args: String,
    #[serde(default)]
    pub frontend_url: String,
    #[serde(default)]
    pub companion_services: Vec<CompanionService>,
    #[serde(default)]
    pub quick_scripts: Vec<QuickScript>,
    pub enable_mcpo_toggle: bool,
    pub mcpo_port: u16,
    pub mcpo_url: String,
    #[serde(default)]
    pub use_external_cmd_windows: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default = "default_auto_unload_enabled")]
    pub auto_unload_enabled: bool,
    #[serde(default = "default_ttl")]
    pub auto_unload_seconds: u32,
    #[serde(default)]
    pub selected_set_idx: usize,
    #[serde(default)]
    pub selected_group_idx: usize,
    #[serde(default)]
    pub selected_profile_idx: usize,
    #[serde(default)]
    pub secondary_node: SecondaryNodeConfig,
    pub routing_sets: Vec<RoutingSet>,
    pub groups: Vec<ModelGroup>,
}


impl StackConfig {
    pub fn effective_auto_unload_seconds(&self) -> u32 {
        if self.auto_unload_enabled {
            self.auto_unload_seconds
        } else {
            0
        }
    }

    pub fn effective_mmproj_dir(&self) -> &str {
        let d = self.mmproj_dir.trim();
        if d.is_empty() {
            &self.models_dir
        } else {
            d
        }
    }

    pub fn effective_mtp_dir(&self) -> &str {
        let d = self.mtp_dir.trim();
        if d.is_empty() {
            &self.models_dir
        } else {
            d
        }
    }

    pub fn model_dirs(&self) -> ModelDirs<'_> {
        ModelDirs {
            models: &self.models_dir,
            mmproj: self.effective_mmproj_dir(),
            mtp: self.effective_mtp_dir(),
        }
    }

    pub fn find_profile(&self, id: &str) -> Option<&ModelProfile> {
        for g in &self.groups {
            if let Some(p) = g.profiles.iter().find(|p| p.id == id) {
                return Some(p);
            }
        }
        None
    }

    pub fn find_profile_with_group(&self, id: &str) -> Option<(&ModelGroup, &ModelProfile)> {
        for g in &self.groups {
            if let Some(p) = g.profiles.iter().find(|p| p.id == id) {
                return Some((g, p));
            }
        }
        None
    }

    pub fn find_profile_pos(&self, id: &str) -> Option<(usize, usize)> {
        for (gi, g) in self.groups.iter().enumerate() {
            if let Some(pi) = g.profiles.iter().position(|p| p.id == id) {
                return Some((gi, pi));
            }
        }
        None
    }

    pub fn current_profile(&self) -> Option<&ModelProfile> {
        self.groups
            .get(self.selected_group_idx)
            .and_then(|g| g.profiles.get(self.selected_profile_idx))
    }

    pub fn make_unique_profile_id(&self, base_name: &str) -> String {
        let mut existing = HashSet::new();
        for g in &self.groups {
            for p in &g.profiles {
                existing.insert(p.id.clone());
            }
        }
        let mut base = slugify(base_name);
        if base.is_empty() {
            base = "profile".to_string();
        }
        if !existing.contains(&base) {
            return base;
        }
        let mut n = 2usize;
        loop {
            let cand = format!("{base}-{n}");
            if !existing.contains(&cand) {
                return cand;
            }
            n += 1;
        }
    }

    pub fn exe_dir() -> PathBuf {
        crate::platform::exe_dir()
    }

    pub fn config_path() -> PathBuf {
        crate::platform::resolve_config_dir(CONFIG_FILE_V3).join(CONFIG_FILE_V3)
    }

    pub fn resolve_config_relative(raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() { return String::new(); }
        let p = Path::new(trimmed);
        if p.is_absolute() {
            trimmed.to_string()
        } else {
            let base = Self::config_path().parent().map(|d| d.to_path_buf()).unwrap_or_else(Self::exe_dir);
            base.join(p).to_string_lossy().to_string()
        }
    }

    pub fn resolved_llama_swap_yaml_path(&self) -> String {
        Self::resolve_config_relative(&self.llama_swap_yaml_path)
    }

    pub fn resolved_router_ini_path(&self) -> String {
        Self::resolve_config_relative(&self.router_ini_path)
    }

    pub fn effective_frontend_name(&self) -> &str {
        let n = self.frontend_name.trim();
        if !n.is_empty() {
            n
        } else if self.frontend_exe.to_ascii_lowercase().contains("webui") || self.owu_scripts_dir.to_ascii_lowercase().contains("webui") {
            "Open WebUI"
        } else {
            "Frontend"
        }
    }

    pub fn effective_frontend_exe_path(&self) -> PathBuf {
        let custom = self.frontend_exe.trim();
        if !custom.is_empty() {
            PathBuf::from(custom)
        } else {
            Path::new(&self.owu_scripts_dir).join(crate::platform::default_exe_name("open-webui"))
        }
    }

    pub fn effective_frontend_exe_name(&self) -> String {
        self.effective_frontend_exe_path()
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| crate::platform::default_exe_name("open-webui"))
    }

    pub fn effective_frontend_args(&self) -> Vec<String> {
        let port_s = self.owu_port.to_string();
        let raw = self.frontend_args.trim();
        if !raw.is_empty() {
            ModelProfile::split_quoted_args(raw)
                .into_iter()
                .map(|a| a.replace("{port}", &port_s))
                .collect()
        } else {
            vec!["serve".to_string(), "--port".to_string(), port_s]
        }
    }

    pub fn effective_frontend_url(&self) -> String {
        let port_s = self.owu_port.to_string();
        let raw = self.frontend_url.trim();
        if !raw.is_empty() {
            raw.replace("{port}", &port_s)
        } else {
            format!("http://127.0.0.1:{port_s}")
        }
    }

    pub fn migrate_legacy_rpc_to_secondary_node(&mut self) {
        if !self.secondary_node.host.trim().is_empty() {
            return;
        }
        let mut fallback_ep: Option<String> = None;
        let mut preferred_ep: Option<String> = None;
        for g in &self.groups {
            for p in &g.profiles {
                if !p.single.use_rpc {
                    continue;
                }
                let ep = p.single.rpc_endpoint.trim();
                if ep.is_empty() {
                    continue;
                }
                if !ep.starts_with("127.0.0.1:") && !ep.starts_with("localhost:") {
                    preferred_ep = Some(ep.to_string());
                    break;
                } else if fallback_ep.is_none() {
                    fallback_ep = Some(ep.to_string());
                }
            }
            if preferred_ep.is_some() {
                break;
            }
        }
        if let Some(ep) = preferred_ep.or(fallback_ep)
            && let Some((host, port)) = SecondaryNodeConfig::parse_host_port(&ep) {
                self.secondary_node.enabled = true;
                self.secondary_node.host = host;
                self.secondary_node.rpc_port = port;
            }
    }

    pub fn effective_rpc_policy(&self, spec: &ModelSpec) -> ProfileRpcPolicy {
        if let Some(pol) = spec.rpc_policy {
            return pol;
        }
        match self.secondary_node.rpc_fallback {
            RpcFallbackPolicy::Auto => ProfileRpcPolicy::Auto,
            RpcFallbackPolicy::Strict => ProfileRpcPolicy::Strict,
        }
    }

    pub fn resolve_paired_fallback<'a>(
        &'a self,
        prof: &'a ModelProfile,
    ) -> Option<&'a ModelProfile> {
        if !prof.single.use_rpc
            || self.effective_rpc_policy(&prof.single) != ProfileRpcPolicy::PairedFallback
        {
            return None;
        }
        let fb_id = prof.single.rpc_fallback_profile_id.trim();
        if fb_id.is_empty() || fb_id == prof.id {
            return None;
        }
        let fb = self.find_profile(fb_id)?;
        if fb.single.use_rpc {
            return None;
        }
        Some(fb)
    }

    pub fn find_rpc_partner_for_local<'a>(
        &'a self,
        local_pid: &str,
    ) -> Option<&'a ModelProfile> {
        if local_pid.trim().is_empty() {
            return None;
        }
        for g in &self.groups {
            for p in &g.profiles {
                if p.id != local_pid
                    && p.single.use_rpc
                    && self.effective_rpc_policy(&p.single) == ProfileRpcPolicy::PairedFallback
                    && p.single.rpc_fallback_profile_id.trim() == local_pid
                {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn resolve_slot_profile<'a>(
        &'a self,
        prof: &'a ModelProfile,
        rpc_reachable: Option<bool>,
    ) -> (&'a ModelProfile, Option<String>, bool) {
        if !prof.single.use_rpc {
            return (prof, None, false);
        }
        let configured_ep = self.effective_rpc_for_profile(&prof.single, None);
        let policy = self.effective_rpc_policy(&prof.single);
        let rpc_down = rpc_reachable == Some(false) || configured_ep.is_none();
        if rpc_down {
            match policy {
                ProfileRpcPolicy::PairedFallback => {
                    if let Some(twin) = self.resolve_paired_fallback(prof) {
                        return (twin, None, true);
                    }
                    return (prof, None, false);
                }
                ProfileRpcPolicy::Auto => return (prof, None, false),
                ProfileRpcPolicy::Strict => return (prof, configured_ep, false),
            }
        }
        (prof, configured_ep, false)
    }

    /// True only when RPC is enabled on the profile AND its engine schema supports LAN RPC
    /// (`llama_cpp` or `ik_llama`). Engines without RPC support (RustingStrata, PolyStrata,
    /// Strata, Basalt, Maya, etc.) always return false.
    pub fn profile_needs_rpc(&self, prof: &ModelProfile) -> bool {
        if !prof.single.use_rpc {
            return false;
        }
        let (schema, _) = self.resolve_profile_engine_schema_and_probe(prof);
        schema.supports_rpc && matches!(schema.schema_id, "llama_cpp" | "ik_llama")
    }

    pub fn rpc_backend_for_profile(&self, prof: &ModelProfile) -> RpcBackendKind {
        let (schema, _) = self.resolve_profile_engine_schema_and_probe(prof);
        if schema.schema_id == "ik_llama" {
            RpcBackendKind::IkLlama
        } else {
            RpcBackendKind::LlamaCpp
        }
    }

    pub fn effective_rpc_for_profile(
        &self,
        spec: &ModelSpec,
        node_reachable: Option<bool>,
    ) -> Option<String> {
        if !spec.use_rpc {
            return None;
        }
        let ep = self.secondary_node.rpc_endpoint().or_else(|| {
            let legacy = spec.rpc_endpoint.trim();
            if !self.secondary_node.enabled
                && self.secondary_node.host.trim().is_empty()
                && !legacy.is_empty()
            {
                Some(legacy.to_string())
            } else {
                None
            }
        })?;
        if node_reachable == Some(false)
            && self.effective_rpc_policy(spec) != ProfileRpcPolicy::Strict
        {
            return None;
        }
        Some(ep)
    }

    pub fn detect_rpc_peer_collisions(&self, set: &RoutingSet) -> Vec<String> {
        if set.mode == "llama_ini" || set.peers.is_empty() {
            return Vec::new();
        }
        let mut rpc_hosts: Vec<(String, String)> = Vec::new();
        for pid in &set.profile_ids {
            let Some(prof) = self.find_profile(pid) else {
                continue;
            };
            if let Some(ep) = self.effective_rpc_for_profile(&prof.single, None)
                && let Some(h) = extract_normalized_host(&ep) {
                    rpc_hosts.push((prof.name.clone(), h));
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
            let Some(peer_host) = extract_normalized_host(&peer.proxy) else {
                continue;
            };
            for (prof_name, rpc_host) in &rpc_hosts {
                if rpc_host == &peer_host {
                    let pname = if peer.name.trim().is_empty() {
                        "unnamed-peer"
                    } else {
                        peer.name.trim()
                    };
                    warnings.push(format!(
                        "RPC + Peer host collision on '{peer_host}': profile '{prof_name}' uses --rpc while peer '{pname}' targets {}. Running ggml-rpc-server and a peer server simultaneously on the same GPU causes VRAM contention.",
                        peer.proxy.trim()
                    ));
                }
            }
        }
        warnings
    }

}
