use serde::{Deserialize, Serialize};
use super::*;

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

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RpcBackendKind {
    #[default]
    LlamaCpp,
    IkLlama,
}

impl RpcBackendKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LlamaCpp => "llama_cpp",
            Self::IkLlama => "ik_llama",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "llama_cpp" | "llama" | "llamacpp" => Some(Self::LlamaCpp),
            "ik_llama" | "ik" | "ikllama" => Some(Self::IkLlama),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LlamaCpp => "llama.cpp",
            Self::IkLlama => "ik_llama.cpp",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::LlamaCpp => "llama",
            Self::IkLlama => "ik_llama",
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
    #[serde(default)]
    pub ik_rpc_server_exe: String,
    #[serde(default)]
    pub active_rpc_backend: RpcBackendKind,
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
            ik_rpc_server_exe: String::new(),
            active_rpc_backend: RpcBackendKind::LlamaCpp,
            rpc_enable_cache: default_node_rpc_cache(),
            allowed_primary_ip: String::new(),
            pre_rpc_cleanup_enabled: false,
            pre_rpc_close_processes: Vec::new(),
        }
    }
}

impl SecondaryNodeConfig {
    pub fn rpc_exe_for_backend(&self, backend: RpcBackendKind) -> &str {
        match backend {
            RpcBackendKind::LlamaCpp => self.rpc_server_exe.trim(),
            RpcBackendKind::IkLlama => self.ik_rpc_server_exe.trim(),
        }
    }

    pub fn available_rpc_backends(&self) -> Vec<RpcBackendKind> {
        let mut out = Vec::new();
        if !self.rpc_server_exe.trim().is_empty() {
            out.push(RpcBackendKind::LlamaCpp);
        }
        if !self.ik_rpc_server_exe.trim().is_empty() {
            out.push(RpcBackendKind::IkLlama);
        }
        out
    }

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

