//! MODULE: src/config/routing.rs
//! OWNS: Routing sets (`llama-swap` / `models.ini`), remote peers, concurrent groups, and host normalization.
//! DEPENDS_ON: serde
//! INVARIANTS: Preserves session `1st` preload helper and IPv6-safe host normalization for collision guards.
//! TESTS: tests/config_tests.rs

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingMode {
    #[default]
    LlamaSwap,
    LlamaIni,
}

impl RoutingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LlamaSwap => "llama_swap",
            Self::LlamaIni => "llama_ini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LlamaSwap => "llama-swap",
            Self::LlamaIni => "models.ini",
        }
    }
}

/// Remote OpenAI-compatible peer forwarded by `llama-swap` (`peers:`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwapPeer {
    pub enabled: bool,
    pub name: String,
    pub proxy: String,
    pub api_key: String,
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

/// Concurrent model group in `llama-swap` (`groups:`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwapGroup {
    pub name: String,
    pub swap: bool,
    pub exclusive: bool,
    pub persistent: bool,
    pub members: Vec<String>,
}

impl Default for SwapGroup {
    fn default() -> Self {
        Self {
            name: String::new(),
            swap: true,
            exclusive: true,
            persistent: false,
            members: Vec::new(),
        }
    }
}

/// Named collection of linked model profiles launched together via `llama-swap` or `models.ini`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoutingSet {
    pub id: String,
    pub name: String,
    pub description: String,
    pub mode: RoutingMode,
    pub no_models_autoload: bool,
    pub profile_ids: Vec<String>,
    pub peers: Vec<SwapPeer>,
    pub concurrent_groups: Vec<SwapGroup>,
}

impl Default for RoutingSet {
    fn default() -> Self {
        Self {
            id: "default-set".to_string(),
            name: "Default Set".to_string(),
            description: String::new(),
            mode: RoutingMode::LlamaSwap,
            no_models_autoload: false,
            profile_ids: vec!["default-profile".to_string()],
            peers: Vec::new(),
            concurrent_groups: Vec::new(),
        }
    }
}

impl RoutingSet {
    /// Resolves the startup `1st` profile ID, honoring a valid ephemeral session override if set.
    pub fn effective_initial_pid<'a>(&'a self, session_override: Option<&'a str>) -> Option<&'a str> {
        if let Some(ov) = session_override
            && self.profile_ids.iter().any(|p| p == ov)
        {
            return Some(ov);
        }
        self.profile_ids.first().map(String::as_str)
    }
}

/// Extracts a lowercased host/IP from a URL or `host:port` string (IPv6-safe).
pub fn extract_normalized_host(endpoint_or_url: &str) -> Option<String> {
    let mut s = endpoint_or_url.trim();
    if s.is_empty() {
        return None;
    }
    if let Some((_, rest)) = s.split_once("://") {
        s = rest;
    }
    if let Some((before_slash, _)) = s.split_once('/') {
        s = before_slash;
    }
    if let Some((_, after_at)) = s.rsplit_once('@') {
        s = after_at;
    }
    let host = if let Some(rest) = s.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else if s.matches(':').count() == 1 {
        s.split_once(':').map(|(h, _)| h).unwrap_or(s)
    } else {
        s
    };
    let clean = host.trim().to_ascii_lowercase();
    if clean.is_empty() { None } else { Some(clean) }
}