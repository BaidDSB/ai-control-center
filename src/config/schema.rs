use super::help::guess_help_key;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_V3: &str = "control_center_config_v3.toml";

fn default_svc_enabled() -> bool {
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
const LEGACY_V2_CFG: &str = "control_center_config.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    OledBlack,
    Grey,
    Light,
}

fn default_fit_target() -> u32 { 1024 }
fn default_load_mode() -> String { "auto".to_string() }
fn default_cache_ram() -> i32 { -1 }
fn default_verbosity() -> i32 { -1 }
fn default_llama_exe() -> String { crate::platform::default_exe_name("llama-server") }
fn default_accent() -> [u8; 3] { [59, 130, 246] }
fn default_ttl() -> u32 { 600 }
fn default_host() -> String { "127.0.0.1".to_string() }
fn default_port() -> u16 { 8080 }
fn default_set_mode() -> String { "llama_swap".to_string() }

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
pub struct EnginePreset {
    pub label: String,
    pub engine_kind: String, // "llama_cpp" | "custom"
    pub dir_path: String,
    #[serde(default = "default_llama_exe")]
    pub exe_name: String,
    #[serde(default)]
    pub color_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub default_args: String,
}

impl EnginePreset {
    pub fn default_exe_for_kind(_kind: &str) -> &'static str {
        #[cfg(windows)]
        {
            "llama-server.exe"
        }
        #[cfg(not(windows))]
        {
            "llama-server"
        }
    }
}

pub const KNOWN_ENGINE_SCHEMAS: &[(&str, &str)] = &[
    ("llama_cpp", "llama.cpp (Mainline / TurboQuant)"),
    ("ik_llama", "ik_llama.cpp (Fused MoE / MLA / RTR)"),
    ("polystrata", "PolyStrata (strata-poly)"),
    ("rustingstrata", "RustingStrata"),
    ("strata", "Strata (Niko1221)"),
    ("basalt", "Basalt (jesdga95 — Blackwell sm_120)"),
    ("maya", "Project Maya (maya / maya-ik2)"),
    ("generic_custom", "Generic / Custom CLI"),
];

pub fn schema_display_name(schema_id: &str) -> &'static str {
    KNOWN_ENGINE_SCHEMAS
        .iter()
        .find(|(id, _)| *id == schema_id)
        .map(|(_, name)| *name)
        .unwrap_or("Generic / Custom CLI")
}

pub fn default_llama_schema_id() -> String {
    "llama_cpp".to_string()
}

pub fn infer_schema_id(label: &str, engine_kind: &str, exe_name: &str) -> String {
    let probe = format!("{} {}", label.to_lowercase(), exe_name.to_lowercase());
    if probe.contains("polystrata") || probe.contains("strata-poly") || probe.contains("poly_strata") {
        "polystrata".to_string()
    } else if probe.contains("rusting") {
        "rustingstrata".to_string()
    } else if probe.contains("basalt") {
        "basalt".to_string()
    } else if probe.contains("maya") || probe.contains("ik2") {
        "maya".to_string()
    } else if probe.contains("strata") {
        "strata".to_string()
    } else if probe.contains("ik_llama") || probe.contains("ik-llama") || probe.contains("ikllama") {
        "ik_llama".to_string()
    } else if engine_kind == "llama_cpp"
        || probe.contains("llama")
        || probe.contains("turboquant")
    {
        "llama_cpp".to_string()
    } else {
        "generic_custom".to_string()
    }
}

pub fn default_exe_for_schema(schema_id: &str) -> String {
    match schema_id {
        "llama_cpp" | "ik_llama" => crate::platform::default_exe_name("llama-server"),
        "rustingstrata" => crate::platform::default_exe_name("rustingstrata"),
        "polystrata" => crate::platform::default_exe_name("strata-poly"),
        "strata" => crate::platform::default_exe_name("strata"),
        "basalt" => crate::platform::default_exe_name("basalt"),
        "maya" => {
            if cfg!(windows) {
                "START-MAYA.bat".to_string()
            } else {
                "maya.sh".to_string()
            }
        }
        _ => crate::platform::default_exe_name("server"),
    }
}

pub fn default_args_for_schema(schema_id: &str) -> &'static str {
    match schema_id {
        "llama_cpp" => "",
        "ik_llama" => "-m {model} -c {ctx} --host {host} --port {port}",
        "rustingstrata" => "serve --model {model} --gpu --ctx {ctx} --addr {addr}",
        "polystrata" => "--engine strata-poly --model {model} --max-context {ctx} --port {port}",
        "strata" => "--engine strata --model {model} --max-context {ctx} --port {port}",
        "basalt" => "serve {model} --max-context {ctx} --port {port}",
        "maya" => "--model {model} --max-context {ctx} --host {host} --port {port}",
        _ => "serve --model {model} --ctx {ctx} --addr {addr}",
    }
}

pub fn schema_is_llama_cpp(schema_id: &str) -> bool {
    schema_id.trim().eq_ignore_ascii_case("llama_cpp")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineVersion {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub version_label: String,
    #[serde(default)]
    pub dir_path: String,
    #[serde(default = "default_llama_exe")]
    pub exe_name: String,
    #[serde(default)]
    pub default_args: String,
    #[serde(default)]
    pub color_rgb_override: Option<[u8; 3]>,
    #[serde(default)]
    pub env_vars: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub detected_version: String,
    #[serde(default)]
    pub probed_flags: Vec<String>,
}

impl Default for EngineVersion {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            version_label: "Default".to_string(),
            dir_path: String::new(),
            exe_name: default_llama_exe(),
            default_args: String::new(),
            color_rgb_override: None,
            env_vars: std::collections::BTreeMap::new(),
            detected_version: String::new(),
            probed_flags: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineFamily {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_llama_schema_id")]
    pub schema_id: String,
    #[serde(default)]
    pub color_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub default_env: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub versions: Vec<EngineVersion>,
}

impl EngineFamily {
    pub fn preset_label_for(&self, ver: &EngineVersion) -> String {
        let fam = self.name.trim();
        let vlbl = ver.version_label.trim();
        if vlbl.is_empty()
            || vlbl.eq_ignore_ascii_case("default")
            || vlbl.eq_ignore_ascii_case(fam)
        {
            fam.to_string()
        } else if fam.is_empty() || vlbl.to_lowercase().contains(&fam.to_lowercase()) {
            vlbl.to_string()
        } else {
            format!("{fam} ({vlbl})")
        }
    }

    pub fn effective_color_for(&self, ver: &EngineVersion) -> Option<[u8; 3]> {
        ver.color_rgb_override.or(self.color_rgb)
    }

    pub fn default_llama_cpp(llama_exe: &str) -> Self {
        Self {
            id: "llama-cpp".to_string(),
            name: "llama.cpp".to_string(),
            schema_id: "llama_cpp".to_string(),
            color_rgb: Some([59, 130, 246]),
            default_env: std::collections::BTreeMap::new(),
            versions: vec![EngineVersion {
                id: "llama-cpp-default".to_string(),
                version_label: "Default".to_string(),
                dir_path: String::new(),
                exe_name: llama_exe.to_string(),
                default_args: String::new(),
                color_rgb_override: None,
                env_vars: std::collections::BTreeMap::new(),
                detected_version: String::new(),
                probed_flags: Vec::new(),
            }],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelSpec {
    pub slot_name: String,
    pub model_rel_path: String,
    #[serde(default)]
    pub use_mmproj: bool,
    #[serde(default)]
    pub mmproj_rel_path: String,
    pub use_alias: bool,
    pub alias: String,
    pub ctx_size: u32,
    pub ngl_mode: String,
    pub ngl_layers: i32,
    pub flash_attn: String,
    pub cache_type_k: String,
    pub cache_type_v: String,
    #[serde(default)]
    pub no_kv_offload: bool,
    #[serde(default)]
    pub kv_unified: bool,
    #[serde(default)]
    pub swa_full: bool,
    #[serde(default)]
    pub ctx_checkpoints: u32,
    #[serde(default = "default_cache_ram")]
    pub cache_ram_mib: i32,
    pub batch_size: u32,
    pub ubatch_size: u32,
    pub threads: u32,
    #[serde(default)]
    pub threads_batch: u32,
    pub parallel_slots: u32,
    pub jinja: bool,
    pub fit_mode: String,
    #[serde(default = "default_fit_target")]
    pub fit_target_mib: u32,
    #[serde(default = "default_load_mode")]
    pub load_mode: String,
    #[serde(default)]
    pub disable_cuda_pinned: bool,
    pub moe_enabled: bool,
    #[serde(default)]
    pub all_moe_cpu: bool,
    pub n_cpu_moe: u32,
    #[serde(default)]
    pub moe_cache_mib: u32,
    #[serde(default)]
    pub moe_cache_cpu_share: f32,
    #[serde(default)]
    pub n_cpu_ffn: u32,
    pub reasoning_family: String,
    pub reasoning_mode: String,
    pub reasoning_format: String,
    #[serde(default)]
    pub reasoning_preserve: bool,
    pub mtp_enabled: bool,
    #[serde(default)]
    pub spec_type: String,
    pub mtp_draft_max: u32,
    #[serde(default)]
    pub mtp_draft_p_min: f32,
    #[serde(default)]
    pub use_mtp_draft_model: Option<bool>,
    pub mtp_draft_model_rel: String,
    #[serde(default)]
    pub enable_metrics: bool,
    #[serde(default = "default_verbosity")]
    pub verbosity: i32,
    #[serde(default)]
    pub server_timeout: u32,
    pub use_custom_sampling: bool,
    pub temp: f32,
    pub min_p: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub presence_penalty: f32,
    pub repeat_penalty: f32,
    pub dry_multiplier: f32,
    pub dry_base: f32,
    pub dry_allowed_length: u32,
    pub use_rpc: bool,
    pub rpc_endpoint: String,
    #[serde(default)]
    pub rpc_policy: Option<ProfileRpcPolicy>,
    #[serde(default)]
    pub rpc_fallback_profile_id: String,
    pub extra_args: String,
    #[serde(default)]
    pub engine_opts: std::collections::BTreeMap<String, String>,
}

impl Default for ModelSpec {
    fn default() -> Self {
        Self {
            slot_name: "Model-Slot".to_string(),
            model_rel_path: "Qwen3.5-4B-UD-Q4_K_XL.gguf".to_string(),
            use_mmproj: false,
            mmproj_rel_path: String::new(),
            use_alias: true,
            alias: "local-model".to_string(),
            ctx_size: 32768,
            ngl_mode: "custom".to_string(),
            ngl_layers: 999,
            flash_attn: "on".to_string(),
            cache_type_k: "q8_0".to_string(),
            cache_type_v: "q8_0".to_string(),
            no_kv_offload: false,
            kv_unified: false,
            swa_full: false,
            ctx_checkpoints: 0,
            cache_ram_mib: -1,
            batch_size: 2048,
            ubatch_size: 2048,
            threads: 6,
            threads_batch: 0,
            parallel_slots: 1,
            jinja: true,
            fit_mode: "default".to_string(),
            fit_target_mib: 1024,
            load_mode: "auto".to_string(),
            disable_cuda_pinned: false,
            moe_enabled: false,
            all_moe_cpu: false,
            n_cpu_moe: 40,
            moe_cache_mib: 0,
            moe_cache_cpu_share: 0.0,
            n_cpu_ffn: 0,
            reasoning_family: "binary".to_string(),
            reasoning_mode: "off".to_string(),
            reasoning_format: "deepseek".to_string(),
            reasoning_preserve: false,
            mtp_enabled: false,
            spec_type: String::new(),
            mtp_draft_max: 2,
            mtp_draft_p_min: 0.0,
            use_mtp_draft_model: None,
            mtp_draft_model_rel: String::new(),
            enable_metrics: false,
            verbosity: -1,
            server_timeout: 0,
            use_custom_sampling: false,
            temp: 0.6,
            min_p: 0.0,
            top_p: 0.95,
            top_k: 20,
            presence_penalty: 0.0,
            repeat_penalty: 1.0,
            dry_multiplier: 0.0,
            dry_base: 1.75,
            dry_allowed_length: 2,
            use_rpc: false,
            rpc_endpoint: "127.0.0.1:50052".to_string(),
            rpc_policy: None,
            rpc_fallback_profile_id: String::new(),
            extra_args: String::new(),
            engine_opts: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelProfile {
    pub id: String,
    pub name: String,
    pub role_tag: String,
    pub packed_description: String,
    #[serde(default)]
    pub help_key: String,
    #[serde(default)]
    pub help_variant: String,
    #[serde(default = "default_ttl")]
    pub ttl_seconds: u32,
    #[serde(default)]
    pub check_endpoint: String,
    #[serde(default)]
    pub engine_label: String,
    #[serde(default)]
    pub engine_kind: String, // "llama_cpp" | "custom"
    #[serde(default)]
    pub engine_dir_override: String,
    #[serde(default)]
    pub engine_exe_override: String,
    #[serde(default)]
    pub engine_family_id: String,
    #[serde(default)]
    pub engine_version_id: String,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub use_manual_flags: bool,
    #[serde(default)]
    pub manual_flags: String,
    #[serde(default)]
    pub use_advanced_flags: bool,
    #[serde(default)]
    pub advanced_flags: String,
    pub single: ModelSpec,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self {
            id: "custom-model".to_string(),
            name: "Default Mode".to_string(),
            role_tag: "General Mode".to_string(),
            packed_description: "Custom GGUF profile.".to_string(),
            help_key: String::new(),
            help_variant: String::new(),
            ttl_seconds: 600,
            check_endpoint: String::new(),
            engine_label: String::new(),
            engine_kind: String::new(),
            engine_dir_override: String::new(),
            engine_exe_override: String::new(),
            engine_family_id: String::new(),
            engine_version_id: String::new(),
            host: "127.0.0.1".to_string(),
            port: 8080,
            use_manual_flags: false,
            manual_flags: String::new(),
            use_advanced_flags: false,
            advanced_flags: String::new(),
            single: ModelSpec::default(),
        }
    }
}

impl ModelProfile {
    pub fn effective_engine_kind(&self) -> &str {
        let k = self.engine_kind.trim();
        if k.is_empty() { "llama_cpp" } else { k }
    }

    pub fn effective_engine_dir<'a>(&'a self, global_llama_dir: &'a str) -> &'a str {
        let o = self.engine_dir_override.trim();
        if o.is_empty() { global_llama_dir } else { o }
    }

    pub fn effective_engine_exe(&self) -> &str {
        let o = self.engine_exe_override.trim();
        if !o.is_empty() { o } else { EnginePreset::default_exe_for_kind(self.effective_engine_kind()) }
    }

    pub fn engine_badge_name(&self) -> &str {
        let l = self.engine_label.trim();
        if !l.is_empty() { l } else if self.effective_engine_kind() == "custom" { self.effective_engine_exe() } else { "llama.cpp" }
    }

    pub fn help_engine_tag(&self) -> &'static str {
        let hay = format!(
            "{} {} {}",
            self.engine_label, self.engine_dir_override, self.engine_exe_override
        ).to_ascii_lowercase();
        if hay.contains("rusting") { "rustingstrata" }
        else if hay.contains("turbo") { "turboquant" }
        else { "llama.cpp" }
    }

    pub fn swap_model_id(&self) -> String {
        if self.single.use_alias && !self.single.alias.trim().is_empty() {
            self.single.alias.trim().to_string()
        } else if !self.id.trim().is_empty() {
            self.id.trim().to_string()
        } else {
            slugify(&self.name)
        }
    }

    pub fn should_disable_cuda_pinned(&self) -> bool {
        self.single.disable_cuda_pinned
    }


}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelGroup {
    pub model_title: String,
    pub subtitle: String,
    pub profiles: Vec<ModelProfile>,
}

fn default_peer_enabled() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SwapPeer {
    #[serde(default = "default_peer_enabled")]
    pub enabled: bool,
    pub name: String,
    pub proxy: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub models: Vec<String>,
}

impl Default for SwapPeer {
    fn default() -> Self {
        Self {
            enabled: true,
            name: String::new(),
            proxy: String::new(),
            api_key: String::new(),
            models: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SwapGroup {
    pub name: String,
    #[serde(default)]
    pub swap: bool,
    #[serde(default)]
    pub exclusive: bool,
    #[serde(default)]
    pub persistent: bool,
    #[serde(default)]
    pub members: Vec<String>,
}

impl Default for SwapGroup {
    fn default() -> Self {
        Self {
            name: "concurrent".to_string(),
            swap: false,
            exclusive: false,
            persistent: false,
            members: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RoutingSet {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default = "default_set_mode")]
    pub mode: String, // "llama_swap" | "llama_ini"
    #[serde(default)]
    pub no_models_autoload: bool,
    pub profile_ids: Vec<String>,
    #[serde(default)]
    pub peers: Vec<SwapPeer>,
    #[serde(default)]
    pub concurrent_groups: Vec<SwapGroup>,
}

pub fn extract_normalized_host(endpoint_or_url: &str) -> Option<String> {
    let mut s = endpoint_or_url.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s
        .strip_prefix("http://")
        .or_else(|| s.strip_prefix("https://"))
        .or_else(|| s.strip_prefix("HTTP://"))
        .or_else(|| s.strip_prefix("HTTPS://"))
    {
        s = rest;
    }
    if let Some((before_slash, _)) = s.split_once('/') {
        s = before_slash;
    }
    if let Some((_, after_at)) = s.rsplit_once('@') {
        s = after_at;
    }
    let host = if let Some(rest) = s.strip_prefix('[') {
        rest.split_once(']')?.0.trim()
    } else if let Some((h, _)) = s.rsplit_once(':') {
        h.trim()
    } else {
        s.trim()
    };
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

fn default_secondary_label() -> String {
    "Secondary Node".to_string()
}
fn default_rpc_port() -> u16 {
    50052
}
fn default_peer_port() -> u16 {
    8080
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RpcFallbackPolicy {
    #[default]
    Auto,
    Strict,
}

impl RpcFallbackPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (120ms fallback)",
            Self::Strict => "Strict (require node)",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProfileRpcPolicy {
    #[default]
    Auto,
    Strict,
    PairedFallback,
}

impl ProfileRpcPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Strip --rpc)",
            Self::Strict => "Strict (Require RPC)",
            Self::PairedFallback => "Paired Fallback (Local Twin)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Strict => "Strict",
            Self::PairedFallback => "Paired",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum NodeRole {
    #[default]
    Standalone,
    Primary,
    Secondary,
}

impl NodeRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standalone => "Standalone (Single PC)",
            Self::Primary => "Primary (Controller)",
            Self::Secondary => "Secondary (LAN Worker)",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SecondaryMode {
    #[default]
    Standby,
    Peer,
    Rpc,
}

impl SecondaryMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standby => "standby",
            Self::Peer => "peer",
            Self::Rpc => "rpc",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "standby" => Some(Self::Standby),
            "peer" => Some(Self::Peer),
            "rpc" => Some(Self::Rpc),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standby => "Standby",
            Self::Peer => "Peer",
            Self::Rpc => "RPC",
        }
    }
}

fn default_node_control_port() -> u16 {
    11450
}

fn default_node_bind_ip() -> String {
    "0.0.0.0".to_string()
}

fn default_node_rpc_cache() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SecondaryNodeConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_secondary_label")]
    pub label: String,
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_rpc_port")]
    pub rpc_port: u16,
    #[serde(default = "default_peer_port")]
    pub peer_port: u16,
    #[serde(default)]
    pub rpc_fallback: RpcFallbackPolicy,
    #[serde(default)]
    pub role: NodeRole,
    #[serde(default = "default_node_control_port")]
    pub control_port: u16,
    #[serde(default)]
    pub node_auth_token: String,
    #[serde(default = "default_node_bind_ip")]
    pub bind_ip: String,
    #[serde(default)]
    pub rpc_server_exe: String,
    #[serde(default = "default_node_rpc_cache")]
    pub rpc_enable_cache: bool,
    #[serde(default)]
    pub allowed_primary_ip: String,
    #[serde(default)]
    pub pre_rpc_cleanup_enabled: bool,
    #[serde(default)]
    pub pre_rpc_close_processes: Vec<String>,
}

impl Default for SecondaryNodeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            label: default_secondary_label(),
            host: String::new(),
            rpc_port: default_rpc_port(),
            peer_port: default_peer_port(),
            rpc_fallback: RpcFallbackPolicy::Auto,
            role: NodeRole::Standalone,
            control_port: default_node_control_port(),
            node_auth_token: String::new(),
            bind_ip: default_node_bind_ip(),
            rpc_server_exe: String::new(),
            rpc_enable_cache: default_node_rpc_cache(),
            allowed_primary_ip: String::new(),
            pre_rpc_cleanup_enabled: false,
            pre_rpc_close_processes: Vec::new(),
        }
    }
}

impl SecondaryNodeConfig {
    pub fn control_endpoint(&self) -> Option<String> {
        let host = self.host.trim();
        if host.is_empty() || self.control_port == 0 {
            return None;
        }
        if host.contains(':') && !host.starts_with('[') {
            Some(format!("[{host}]:{}", self.control_port))
        } else {
            Some(format!("{host}:{}", self.control_port))
        }
    }

    pub fn rpc_endpoint(&self) -> Option<String> {
        let host = self.host.trim();
        if !self.enabled || host.is_empty() || self.rpc_port == 0 {
            return None;
        }
        if host.contains(':') && !host.starts_with('[') {
            Some(format!("[{host}]:{}", self.rpc_port))
        } else {
            Some(format!("{host}:{}", self.rpc_port))
        }
    }

    pub fn parse_host_port(endpoint: &str) -> Option<(String, u16)> {
        let s = endpoint.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(rest) = s.strip_prefix('[') {
            let (h, p) = rest.split_once("]:")?;
            let port = p.trim().parse::<u16>().ok()?;
            if h.trim().is_empty() || port == 0 {
                return None;
            }
            return Some((h.trim().to_string(), port));
        }
        let (h, p) = s.rsplit_once(':')?;
        let port = p.trim().parse::<u16>().ok()?;
        if h.trim().is_empty() || port == 0 {
            return None;
        }
        Some((h.trim().to_string(), port))
    }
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelDirs<'a> {
    pub models: &'a str,
    pub mmproj: &'a str,
    pub mtp: &'a str,
}

impl<'a> ModelDirs<'a> {
    pub fn from_models_only(models: &'a str) -> Self {
        Self {
            models,
            mmproj: models,
            mtp: models,
        }
    }

    pub fn effective_mmproj(&self) -> &'a str {
        let d = self.mmproj.trim();
        if d.is_empty() {
            self.models
        } else {
            d
        }
    }

    pub fn effective_mtp(&self) -> &'a str {
        let d = self.mtp.trim();
        if d.is_empty() {
            self.models
        } else {
            d
        }
    }
}

impl ModelSpec {
    pub fn is_mtp_draft_enabled(&self) -> bool {
        self.use_mtp_draft_model
            .unwrap_or_else(|| !self.mtp_draft_model_rel.trim().is_empty())
    }
}

impl StackConfig {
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

    pub fn load() -> Self {
        Self::load_with_hooks(None, None, None)
    }

    pub fn load_with_hooks(
        default_fn: Option<fn() -> StackConfig>,
        migrator_fn: Option<LegacyMigratorFn>,
        post_load_fn: Option<fn(&mut StackConfig)>,
    ) -> Self {
        let v3_path = Self::config_path();
        let mut preserved_theme: Option<(ThemeMode, [u8; 3])> = None;

        if let Ok(raw) = fs::read_to_string(&v3_path) {
            if let Ok(mut cfg) = toml::from_str::<StackConfig>(&raw) {
                if !cfg.groups.is_empty() {
                    if cfg.selected_group_idx >= cfg.groups.len() { cfg.selected_group_idx = 0; }
                    let plen = cfg.groups[cfg.selected_group_idx].profiles.len();
                    if plen > 0 && cfg.selected_profile_idx >= plen { cfg.selected_profile_idx = 0; }
                    if !cfg.routing_sets.is_empty() && cfg.selected_set_idx >= cfg.routing_sets.len() {
                        cfg.selected_set_idx = 0;
                    }
                    if !cfg.theme_user_override && cfg.theme_mode == ThemeMode::Grey {
                        cfg.theme_user_override = true;
                    }
                    cfg.migrate_legacy_rpc_to_secondary_node();
                    if let Some(post) = post_load_fn { post(&mut cfg); }
                    cfg.ensure_engine_families_migrated();
                    return cfg;
                }
            } else {
                if let Ok(flat_meta) = toml::from_str::<FlatThemeHint>(&raw) {
                    preserved_theme = Some((flat_meta.theme_mode, flat_meta.accent_rgb));
                }
                let bak = Self::exe_dir().join("control_center_config_v3.flat.bak.toml");
                if !bak.exists() { let _ = fs::copy(&v3_path, &bak); }
            }
        }

        let v2_path = Self::exe_dir().join(LEGACY_V2_CFG);
        if let Ok(raw) = fs::read_to_string(&v2_path) {
            let res = match migrator_fn {
                Some(f) => f(&raw),
                None => migrate_from_v2(&raw),
            };
            if let Ok(mut migrated) = res {
                if let Some((tm, acc)) = preserved_theme {
                    migrated.theme_mode = tm;
                    migrated.accent_rgb = acc;
                }
                migrated.migrate_legacy_rpc_to_secondary_node();
                if let Some(post) = post_load_fn { post(&mut migrated); }
                migrated.ensure_engine_families_migrated();
                let _ = migrated.save();
                return migrated;
            }
        }

        let mut def = match default_fn {
            Some(f) => f(),
            None => Self::default(),
        };
        if let Some((tm, acc)) = preserved_theme {
            def.theme_mode = tm;
            def.accent_rgb = acc;
        }
        if let Some(post) = post_load_fn { post(&mut def); }
        def.ensure_engine_families_migrated();
        let _ = def.save();
        def
    }

    pub fn save(&self) -> Result<(), String> {
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(Self::config_path(), raw).map_err(|e| e.to_string())
    }
}

impl Default for StackConfig {
    fn default() -> Self {
        let llama_exe = crate::platform::default_exe_name("llama-server");
        let swap_exe = crate::platform::default_exe_name("llama-swap");

        let starter_profile = ModelProfile {
            id: "starter-model".to_string(),
            name: "Default Profile".to_string(),
            role_tag: "Starter Profile".to_string(),
            packed_description: "Enable Edit Mode to pick a GGUF file, configure engines, and add more profiles.".to_string(),
            engine_label: "llama.cpp".to_string(),
            engine_kind: "llama_cpp".to_string(),
            engine_dir_override: String::new(),
            engine_exe_override: llama_exe.clone(),
            ..ModelProfile::default()
        };

        let groups = vec![ModelGroup {
            model_title: "My First Model".to_string(),
            subtitle: "Starter Model Family (click Edit Mode to customize)".to_string(),
            profiles: vec![starter_profile],
        }];

        Self {
            app_title: "AI Control Center".to_string(),
            theme_mode: ThemeMode::OledBlack,
            theme_user_override: false,
            accent_rgb: default_accent(),
            accent_oled_rgb: None,
            accent_grey_rgb: None,
            accent_light_rgb: None,
            show_vram_sparkline: false,
            llama_dir: String::new(),
            llama_swap_exe: swap_exe,
            llama_swap_yaml_path: "llama-swap.yaml".to_string(),
            help_md_path: "help.md".to_string(),
            saved_engines: vec![EnginePreset {
                label: "llama.cpp".to_string(),
                engine_kind: "llama_cpp".to_string(),
                dir_path: String::new(),
                exe_name: llama_exe.clone(),
                color_rgb: Some([59, 130, 246]),
                default_args: String::new(),
            }],
            engine_families: vec![EngineFamily::default_llama_cpp(&llama_exe)],
            models_dir: String::new(),
            mmproj_dir: String::new(),
            mtp_dir: String::new(),
            owu_scripts_dir: String::new(),
            update_owu_bat: String::new(),
            update_python_bat: String::new(),
            favicon_path: String::new(),
            router_ini_path: "models.ini".to_string(),
            server_host: "127.0.0.1".to_string(),
            server_port: 8080,
            owu_port: 3000,
            frontend_name: String::new(),
            frontend_exe: String::new(),
            frontend_args: String::new(),
            frontend_url: "http://127.0.0.1:{port}".to_string(),
            companion_services: Vec::new(),
            quick_scripts: Vec::new(),
            enable_mcpo_toggle: false,
            mcpo_port: 8000,
            mcpo_url: String::new(),
            use_external_cmd_windows: false,
            minimize_to_tray: false,
            selected_set_idx: 0,
            selected_group_idx: 0,
            selected_profile_idx: 0,
            secondary_node: SecondaryNodeConfig::default(),
            routing_sets: vec![RoutingSet {
                id: "default-set".to_string(),
                name: "Default Set".to_string(),
                description: "Starter Routing Set.".to_string(),
                mode: "llama_swap".to_string(),
                no_models_autoload: false,
                profile_ids: vec!["starter-model".to_string()],
                peers: Vec::new(),
                concurrent_groups: Vec::new(),
            }],
            groups,
        }
    }
}

impl StackConfig {
    /// Resolves active theme: follows OS (Light -> Warm Matte Light, Dark -> OLED Black)
    /// until the user explicitly chooses a fixed theme once (`theme_user_override = true`).
    pub fn effective_theme_mode(&self, system_prefers_light: bool) -> ThemeMode {
        if self.theme_user_override {
            self.theme_mode
        } else if system_prefers_light {
            ThemeMode::Light
        } else {
            ThemeMode::OledBlack
        }
    }
}

#[cfg(test)]
mod theme_override_tests {
    use super::*;

    #[test]
    fn effective_theme_follows_system_until_overridden() {
        let mut cfg = StackConfig::default();
        assert!(!cfg.theme_user_override);
        assert_eq!(cfg.effective_theme_mode(true), ThemeMode::Light);
        assert_eq!(cfg.effective_theme_mode(false), ThemeMode::OledBlack);

        cfg.theme_user_override = true;
        cfg.theme_mode = ThemeMode::Grey;
        assert_eq!(cfg.effective_theme_mode(true), ThemeMode::Grey);
        assert_eq!(cfg.effective_theme_mode(false), ThemeMode::Grey);

        cfg.theme_mode = ThemeMode::OledBlack;
        assert_eq!(cfg.effective_theme_mode(true), ThemeMode::OledBlack);
    }
}

#[derive(Deserialize)]
struct FlatThemeHint {
    #[serde(default)]
    theme_mode: ThemeMode,
    #[serde(default = "default_accent")]
    accent_rgb: [u8; 3],
}

#[derive(Deserialize, Default)]
struct LegacyV2Profile {
    #[serde(default)] name: String,
    #[serde(default)] role_tag: String,
    #[serde(default)] packed_description: String,
    #[serde(default)] is_router_mode: bool,
    #[serde(default)] engine_label: String,
    #[serde(default)] engine_kind: String,
    #[serde(default)] engine_dir_override: String,
    #[serde(default)] engine_exe_override: String,
    #[serde(default = "default_host")] host: String,
    #[serde(default = "default_port")] port: u16,
    #[serde(default)] single: ModelSpec,
}

#[derive(Deserialize, Default)]
struct LegacyV2Group {
    #[serde(default)] model_title: String,
    #[serde(default)] subtitle: String,
    #[serde(default)] profiles: Vec<LegacyV2Profile>,
}

#[derive(Deserialize, Default)]
struct LegacyV2Config {
    #[serde(default)] app_title: String,
    #[serde(default)] llama_dir: String,
    #[serde(default)] saved_engines: Vec<EnginePreset>,
    #[serde(default)] models_dir: String,
    #[serde(default)] owu_scripts_dir: String,
    #[serde(default)] update_owu_bat: String,
    #[serde(default)] update_python_bat: String,
    #[serde(default)] favicon_path: String,
    #[serde(default)] router_ini_path: String,
    #[serde(default)] owu_port: u16,
    #[serde(default)] enable_mcpo_toggle: bool,
    #[serde(default)] mcpo_port: u16,
    #[serde(default)] mcpo_url: String,
    #[serde(default)] use_external_cmd_windows: bool,
    #[serde(default)] groups: Vec<LegacyV2Group>,
}

fn migrate_from_v2(raw: &str) -> Result<StackConfig, String> {
    let old: LegacyV2Config = toml::from_str(raw).map_err(|e| e.to_string())?;
    if old.groups.is_empty() {
        return Err("Empty v2 config".to_string());
    }
    let mut cfg = StackConfig::default();
    if !old.app_title.is_empty() { cfg.app_title = old.app_title; }
    if !old.llama_dir.is_empty() { cfg.llama_dir = migrate_engine_path(&old.llama_dir); }
    if !old.models_dir.is_empty() { cfg.models_dir = old.models_dir; }
    if !old.owu_scripts_dir.is_empty() { cfg.owu_scripts_dir = old.owu_scripts_dir; }
    if !old.update_owu_bat.is_empty() { cfg.update_owu_bat = old.update_owu_bat; }
    if !old.update_python_bat.is_empty() { cfg.update_python_bat = old.update_python_bat; }
    if !old.favicon_path.is_empty() { cfg.favicon_path = old.favicon_path; }
    if !old.router_ini_path.is_empty() { cfg.router_ini_path = old.router_ini_path; }
    if old.owu_port > 0 { cfg.owu_port = old.owu_port; }
    cfg.enable_mcpo_toggle = old.enable_mcpo_toggle;
    if old.mcpo_port > 0 { cfg.mcpo_port = old.mcpo_port; }
    if !old.mcpo_url.is_empty() { cfg.mcpo_url = old.mcpo_url; }
    cfg.use_external_cmd_windows = old.use_external_cmd_windows;

    if !old.saved_engines.is_empty() {
        cfg.saved_engines = old
            .saved_engines
            .into_iter()
            .map(|mut e| {
                e.dir_path = migrate_engine_path(&e.dir_path);
                e
            })
            .collect();
    }

    let mut migrated_groups = Vec::new();
    let mut seen_ids = HashSet::new();

    for g in old.groups {
        let mut sub_profiles = Vec::new();
        for p in &g.profiles {
            if p.is_router_mode { continue; }
            let full_label = format!("{} {}", g.model_title, p.name);
            let mut base_id = slugify(&full_label);
            if base_id.is_empty() { base_id = format!("profile-{}", seen_ids.len() + 1); }
            let mut id = base_id.clone();
            let mut n = 2;
            while seen_ids.contains(&id) {
                id = format!("{base_id}-{n}");
                n += 1;
            }
            seen_ids.insert(id.clone());
            let help_key = guess_help_key(&full_label, &p.single.model_rel_path);

            sub_profiles.push(ModelProfile {
                id,
                name: p.name.clone(),
                role_tag: p.role_tag.clone(),
                packed_description: p.packed_description.clone(),
                help_key,
                help_variant: String::new(),
                ttl_seconds: 600,
                check_endpoint: String::new(),
                engine_label: p.engine_label.clone(),
                engine_kind: p.engine_kind.clone(),
                engine_dir_override: migrate_engine_path(&p.engine_dir_override),
                engine_exe_override: p.engine_exe_override.clone(),
                engine_family_id: String::new(),
                engine_version_id: String::new(),
                host: p.host.clone(),
                port: p.port,
                use_manual_flags: false,
                manual_flags: String::new(),
                use_advanced_flags: false,
                advanced_flags: String::new(),
                single: p.single.clone(),
            });
        }

        if !sub_profiles.is_empty() {
            migrated_groups.push(ModelGroup {
                model_title: g.model_title,
                subtitle: g.subtitle,
                profiles: sub_profiles,
            });
        }
    }

    if !migrated_groups.is_empty() {
        cfg.groups = migrated_groups;
    }
    Ok(cfg)
}

pub type LegacyMigratorFn = fn(&str) -> Result<StackConfig, String>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PortableProfileBundle {
    #[serde(default = "default_bundle_version")]
    pub format_version: u32,
    #[serde(default)]
    pub model_filename_hint: String,
    pub profile: ModelProfile,
}

fn default_bundle_version() -> u32 {
    1
}

fn file_basename_only(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

impl ModelProfile {
    /// Returns a shareable copy with machine-local folders and LAN endpoints stripped.
    pub fn to_portable_bundle(&self) -> PortableProfileBundle {
        let mut clean = self.clone();
        clean.engine_dir_override.clear();
        let model_hint = file_basename_only(&clean.single.model_rel_path);
        clean.single.model_rel_path = model_hint.clone();
        clean.single.mmproj_rel_path = file_basename_only(&clean.single.mmproj_rel_path);
        clean.single.mtp_draft_model_rel = file_basename_only(&clean.single.mtp_draft_model_rel);
        clean.single.rpc_endpoint.clear();
        PortableProfileBundle {
            format_version: 1,
            model_filename_hint: model_hint,
            profile: clean,
        }
    }

    pub fn to_portable_toml(&self) -> Result<String, String> {
        toml::to_string_pretty(&self.to_portable_bundle()).map_err(|e| e.to_string())
    }

    pub fn from_portable_toml(raw: &str, scanned_models: &[String]) -> Result<ModelProfile, String> {
        let bundle: PortableProfileBundle =
            toml::from_str(raw).map_err(|e| format!("Invalid profile TOML: {e}"))?;
        let mut prof = bundle.profile;
        prof.engine_dir_override.clear();
        prof.single.rpc_endpoint.clear();

        let hint = if !bundle.model_filename_hint.trim().is_empty() {
            file_basename_only(&bundle.model_filename_hint)
        } else {
            file_basename_only(&prof.single.model_rel_path)
        };
        if !hint.is_empty() {
            let matched = scanned_models.iter().find(|m| {
                file_basename_only(m).eq_ignore_ascii_case(&hint)
            });
            prof.single.model_rel_path = matched.cloned().unwrap_or(hint);
        }
        Ok(prof)
    }
}

pub fn profile_matches_search(group_title: &str, group_subtitle: &str, prof: &ModelProfile, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    group_title.to_ascii_lowercase().contains(&q)
        || group_subtitle.to_ascii_lowercase().contains(&q)
        || prof.name.to_ascii_lowercase().contains(&q)
        || prof.role_tag.to_ascii_lowercase().contains(&q)
        || prof.single.alias.to_ascii_lowercase().contains(&q)
        || prof.single.model_rel_path.to_ascii_lowercase().contains(&q)
        || prof.engine_badge_name().to_ascii_lowercase().contains(&q)
}

impl StackConfig {
    pub fn ensure_engine_families_migrated(&mut self) {
        if self.engine_families.is_empty() {
            if self.saved_engines.is_empty() {
                let llama_exe = crate::platform::default_exe_name("llama-server");
                self.engine_families
                    .push(EngineFamily::default_llama_cpp(&llama_exe));
            } else {
                for (idx, preset) in self.saved_engines.iter().enumerate() {
                    let lbl = preset.label.trim();
                    let name = if lbl.is_empty() {
                        format!("Engine {}", idx + 1)
                    } else {
                        lbl.to_string()
                    };
                    let schema_id =
                        infer_schema_id(&name, &preset.engine_kind, &preset.exe_name);
                    let mut fam_id = slugify(&name);
                    if fam_id.is_empty() {
                        fam_id = format!("engine-{}", idx + 1);
                    }
                    let base_id = fam_id.clone();
                    let mut suffix = 2usize;
                    while self.engine_families.iter().any(|f| f.id == fam_id) {
                        fam_id = format!("{base_id}-{suffix}");
                        suffix += 1;
                    }
                    let ver_id = format!("{fam_id}-v1");
                    self.engine_families.push(EngineFamily {
                        id: fam_id,
                        name,
                        schema_id,
                        color_rgb: preset.color_rgb,
                        default_env: std::collections::BTreeMap::new(),
                        versions: vec![EngineVersion {
                            id: ver_id,
                            version_label: "Default".to_string(),
                            dir_path: preset.dir_path.clone(),
                            exe_name: preset.exe_name.clone(),
                            default_args: preset.default_args.clone(),
                            color_rgb_override: None,
                            env_vars: std::collections::BTreeMap::new(),
                            detected_version: String::new(),
                            probed_flags: Vec::new(),
                        }],
                    });
                }
            }
        }

        // Link unbound profiles to migrated (engine_family_id, engine_version_id)
        let lookup: Vec<(String, String, String, String, String)> = self
            .engine_families
            .iter()
            .flat_map(|f| {
                f.versions.iter().map(move |v| {
                    (
                        f.id.clone(),
                        v.id.clone(),
                        f.preset_label_for(v),
                        v.dir_path.clone(),
                        v.exe_name.clone(),
                    )
                })
            })
            .collect();

        for grp in &mut self.groups {
            for prof in &mut grp.profiles {
                if !prof.engine_family_id.trim().is_empty()
                    && !prof.engine_version_id.trim().is_empty()
                {
                    continue;
                }
                let plbl = prof.engine_label.trim();
                let found = lookup
                    .iter()
                    .find(|(_, _, lbl, _, _)| !plbl.is_empty() && lbl.eq_ignore_ascii_case(plbl))
                    .or_else(|| {
                        let pdir = prof.engine_dir_override.trim();
                        let pexe = prof.engine_exe_override.trim();
                        if pdir.is_empty() {
                            None
                        } else {
                            lookup.iter().find(|(_, _, _, dir, exe)| {
                                dir.eq_ignore_ascii_case(pdir)
                                    && (pexe.is_empty() || exe.eq_ignore_ascii_case(pexe))
                            })
                        }
                    });
                if let Some((fid, vid, _, _, _)) = found {
                    prof.engine_family_id = fid.clone();
                    prof.engine_version_id = vid.clone();
                }
            }
        }
    }

    pub fn sync_saved_engines_from_families(&mut self) {
        let mut rebuilt: Vec<EnginePreset> = Vec::new();
        for fam in &self.engine_families {
            let kind = if schema_is_llama_cpp(&fam.schema_id) {
                "llama_cpp".to_string()
            } else {
                "custom".to_string()
            };
            for ver in &fam.versions {
                let lbl = fam.preset_label_for(ver);
                rebuilt.push(EnginePreset {
                    label: lbl.clone(),
                    engine_kind: kind.clone(),
                    dir_path: ver.dir_path.clone(),
                    exe_name: ver.exe_name.clone(),
                    color_rgb: fam.effective_color_for(ver),
                    default_args: ver.default_args.clone(),
                });
                for grp in &mut self.groups {
                    for prof in &mut grp.profiles {
                        if prof.engine_family_id == fam.id && prof.engine_version_id == ver.id {
                            prof.engine_label = lbl.clone();
                            prof.engine_kind = kind.clone();
                            prof.engine_dir_override = ver.dir_path.clone();
                            prof.engine_exe_override = ver.exe_name.clone();
                        }
                    }
                }
            }
        }
        self.saved_engines = rebuilt;
    }

    pub fn find_engine_version(
        &self,
        family_id: &str,
        version_id: &str,
    ) -> Option<(&EngineFamily, &EngineVersion)> {
        let fam = self.engine_families.iter().find(|f| f.id == family_id)?;
        let ver = fam.versions.iter().find(|v| v.id == version_id)?;
        Some((fam, ver))
    }

    pub fn find_engine_version_mut(
        &mut self,
        family_id: &str,
        version_id: &str,
    ) -> Option<&mut EngineVersion> {
        self.engine_families
            .iter_mut()
            .find(|f| f.id == family_id)
            .and_then(|f| f.versions.iter_mut().find(|v| v.id == version_id))
    }

    pub fn resolve_profile_engine_schema_id(&self, prof: &ModelProfile) -> String {
        if !prof.engine_family_id.trim().is_empty()
            && let Some(fam) = self
                .engine_families
                .iter()
                .find(|f| f.id == prof.engine_family_id)
        {
            return fam.schema_id.clone();
        }
        let lbl = prof.engine_label.trim();
        if !lbl.is_empty() {
            for fam in &self.engine_families {
                if fam.name.eq_ignore_ascii_case(lbl)
                    || fam
                        .versions
                        .iter()
                        .any(|v| fam.preset_label_for(v).eq_ignore_ascii_case(lbl))
                {
                    return fam.schema_id.clone();
                }
            }
        }
        infer_schema_id(lbl, prof.effective_engine_kind(), &prof.engine_exe_override)
    }
}
impl StackConfig {
    pub fn accent_for_theme(&self, mode: ThemeMode) -> [u8; 3] {
        let saved = match mode {
            ThemeMode::OledBlack => self.accent_oled_rgb,
            ThemeMode::Grey => self.accent_grey_rgb,
            ThemeMode::Light => self.accent_light_rgb,
        };
        saved.unwrap_or(self.accent_rgb)
    }

    pub fn set_accent_for_theme(&mut self, mode: ThemeMode, rgb: [u8; 3]) {
        match mode {
            ThemeMode::OledBlack => self.accent_oled_rgb = Some(rgb),
            ThemeMode::Grey => self.accent_grey_rgb = Some(rgb),
            ThemeMode::Light => self.accent_light_rgb = Some(rgb),
        }
    }
}

#[cfg(test)]
mod per_theme_accent_tests {
    use super::*;

    #[test]
    fn each_theme_persists_its_own_accent_color() {
        let mut cfg = StackConfig::default();
        cfg.set_accent_for_theme(ThemeMode::OledBlack, [139, 92, 246]);
        cfg.set_accent_for_theme(ThemeMode::Light, [16, 185, 129]);
        cfg.set_accent_for_theme(ThemeMode::Grey, [245, 158, 11]);

        assert_eq!(cfg.accent_for_theme(ThemeMode::OledBlack), [139, 92, 246]);
        assert_eq!(cfg.accent_for_theme(ThemeMode::Light), [16, 185, 129]);
        assert_eq!(cfg.accent_for_theme(ThemeMode::Grey), [245, 158, 11]);
    }
}