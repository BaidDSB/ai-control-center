//! MODULE: src/config/node.rs
//! OWNS: Secondary LAN node settings (RPC + Plus orchestration) and Plus companion services/scripts.
//! DEPENDS_ON: config::engine::RpcBackendKind, serde
//! INVARIANTS: Standalone is default; auth tokens and private IPs are blank in public defaults.
//! TESTS: tests/config_tests.rs

use super::engine::RpcBackendKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeRole {
    #[default]
    Standalone,
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RpcFallbackPolicy {
    #[default]
    Auto,
    Strict,
}

/// Centralized Secondary LAN machine settings for GPU RPC pooling and Plus orchestration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecondaryNodeConfig {
    pub enabled: bool,
    pub role: NodeRole,
    pub label: String,
    pub host: String,
    pub control_port: u16,
    pub rpc_port: u16,
    pub peer_port: u16,
    pub auth_token: String,
    pub bind_ip: String,
    pub allowed_primary_ip: String,
    pub llama_rpc_exe: String,
    pub ik_rpc_exe: String,
    pub active_rpc_backend: RpcBackendKind,
    pub rpc_enable_cache: bool,
    pub rpc_fallback: RpcFallbackPolicy,
    pub pre_rpc_cleanup_enabled: bool,
    pub pre_rpc_close_processes: Vec<String>,
}

impl Default for SecondaryNodeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            role: NodeRole::Standalone,
            label: "Secondary Node".to_string(),
            host: String::new(),
            control_port: 11450,
            rpc_port: 50052,
            peer_port: 8080,
            auth_token: String::new(),
            bind_ip: "0.0.0.0".to_string(),
            allowed_primary_ip: String::new(),
            llama_rpc_exe: String::new(),
            ik_rpc_exe: String::new(),
            active_rpc_backend: RpcBackendKind::LlamaCpp,
            rpc_enable_cache: true,
            rpc_fallback: RpcFallbackPolicy::Auto,
            pre_rpc_cleanup_enabled: false,
            pre_rpc_close_processes: Vec::new(),
        }
    }
}

impl SecondaryNodeConfig {
    /// Returns `"<host>:<rpc_port>"` when Secondary RPC is enabled and configured.
    pub fn rpc_endpoint(&self) -> Option<String> {
        let host = self.host.trim();
        if !self.enabled || host.is_empty() || self.rpc_port == 0 {
            return None;
        }
        Some(format!("{host}:{}", self.rpc_port))
    }

    /// Returns the configured executable path for `backend` on a Secondary node.
    pub fn rpc_exe_for(&self, backend: RpcBackendKind) -> &str {
        match backend {
            RpcBackendKind::LlamaCpp => self.llama_rpc_exe.trim(),
            RpcBackendKind::IkLlama => self.ik_rpc_exe.trim(),
        }
    }

    /// Lists RPC backends that have a non-empty executable path configured on Secondary.
    pub fn available_rpc_backends(&self) -> Vec<RpcBackendKind> {
        let mut out = Vec::new();
        if !self.llama_rpc_exe.trim().is_empty() {
            out.push(RpcBackendKind::LlamaCpp);
        }
        if !self.ik_rpc_exe.trim().is_empty() {
            out.push(RpcBackendKind::IkLlama);
        }
        out
    }
}

/// Optional background daemon managed via the Plus `Services` header popover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionService {
    pub name: String,
    pub start_cmd: String,
    pub stop_cmd: String,
    pub check_port: u16,
    pub check_process: String,
    pub url: String,
    pub enabled: bool,
}

impl Default for CompanionService {
    fn default() -> Self {
        Self {
            name: String::new(),
            start_cmd: String::new(),
            stop_cmd: String::new(),
            check_port: 0,
            check_process: String::new(),
            url: String::new(),
            enabled: true,
        }
    }
}

/// One-click interactive terminal script shown inside the Plus Tools popover.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickScript {
    pub label: String,
    pub path: String,
}

/// Plus-tier workstation convenience settings (compiled in, surfaced only under `--features plus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlusConfig {
    pub companion_services: Vec<CompanionService>,
    pub quick_scripts: Vec<QuickScript>,
    pub enable_mcpo: bool,
    pub mcpo_exe: String,
    pub mcpo_port: u16,
    pub mcpo_url: String,
}

impl Default for PlusConfig {
    fn default() -> Self {
        Self {
            companion_services: Vec::new(),
            quick_scripts: Vec::new(),
            enable_mcpo: false,
            mcpo_exe: String::new(),
            mcpo_port: 8000,
            mcpo_url: "http://127.0.0.1:8000".to_string(),
        }
    }
}