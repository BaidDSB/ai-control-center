//! MODULE: src/config/engine.rs
//! OWNS: Engine families, installed build versions, RPC backend enum, badge colors, and exe schema guesser.
//! DEPENDS_ON: platform::default_exe_name, serde
//! INVARIANTS: Engine families mirror ModelGroups (Family -> Versions) with per-family env vars & probed flags.
//! TESTS: tests/config_tests.rs

use crate::platform::default_exe_name;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ENGINE_COLOR_PALETTE: [[u8; 3]; 8] = [
    [59, 130, 246],  // Blue (llama.cpp)
    [249, 115, 22],  // Orange (RustingStrata)
    [168, 85, 247],  // Purple (PolyStrata)
    [20, 184, 166],  // Teal (ik_llama)
    [234, 179, 8],   // Amber (Strata)
    [236, 72, 153],  // Pink (Basalt)
    [34, 197, 94],   // Emerald (Maya)
    [99, 102, 241],  // Indigo (Custom)
];

/// Deterministic fallback badge color derived from an engine name or schema ID.
pub fn default_engine_rgb(key: &str) -> [u8; 3] {
    match key.trim().to_ascii_lowercase().as_str() {
        "llama_cpp" | "llama.cpp" => ENGINE_COLOR_PALETTE[0],
        "rustingstrata" => ENGINE_COLOR_PALETTE[1],
        "polystrata" => ENGINE_COLOR_PALETTE[2],
        "ik_llama" | "ik_llama.cpp" => ENGINE_COLOR_PALETTE[3],
        "strata" => ENGINE_COLOR_PALETTE[4],
        "basalt" => ENGINE_COLOR_PALETTE[5],
        "maya" | "project maya" => ENGINE_COLOR_PALETTE[6],
        other => {
            let hash = other
                .bytes()
                .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(usize::from(b)));
            ENGINE_COLOR_PALETTE[hash % ENGINE_COLOR_PALETTE.len()]
        }
    }
}

/// Supported LAN RPC worker protocols (mainline `llama.cpp` and `ik_llama.cpp` are wire-incompatible).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
            "llama" | "llama_cpp" | "llama.cpp" => Some(Self::LlamaCpp),
            "ik" | "ik_llama" | "ik_llama.cpp" => Some(Self::IkLlama),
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
            Self::IkLlama => "ik",
        }
    }
}

/// One installed executable build inside an `EngineFamily`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineVersion {
    pub id: String,
    pub label: String,
    pub dir_path: String,
    pub exe_name: String,
    pub default_args: String,
    pub env_vars: BTreeMap<String, String>,
    pub probed_version: String,
    pub probed_flags: BTreeSet<String>,
}

impl Default for EngineVersion {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            label: "Default".to_string(),
            dir_path: String::new(),
            exe_name: default_exe_name("llama-server"),
            default_args: String::new(),
            env_vars: BTreeMap::new(),
            probed_version: String::new(),
            probed_flags: BTreeSet::new(),
        }
    }
}

/// Logical engine family (e.g. `llama.cpp`, `ik_llama.cpp`, `RustingStrata`) holding 1+ versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineFamily {
    pub id: String,
    pub name: String,
    pub schema_id: String,
    pub color_rgb: [u8; 3],
    pub default_env: BTreeMap<String, String>,
    pub versions: Vec<EngineVersion>,
}

impl Default for EngineFamily {
    fn default() -> Self {
        Self {
            id: "llama_cpp".to_string(),
            name: "llama.cpp".to_string(),
            schema_id: "llama_cpp".to_string(),
            color_rgb: ENGINE_COLOR_PALETTE[0],
            default_env: BTreeMap::new(),
            versions: vec![EngineVersion::default()],
        }
    }
}

impl EngineFamily {
    /// Finds a version by ID, falling back to the first version in the family.
    pub fn find_version(&self, version_id: &str) -> Option<&EngineVersion> {
        if !version_id.trim().is_empty()
            && let Some(v) = self.versions.iter().find(|v| v.id == version_id)
        {
            return Some(v);
        }
        self.versions.first()
    }

    /// Merges family-level `default_env` with version-level `env_vars` (version wins on conflict).
    pub fn merged_env(&self, version: Option<&EngineVersion>) -> Vec<(String, String)> {
        let mut map = self.default_env.clone();
        if let Some(v) = version {
            for (k, val) in &v.env_vars {
                map.insert(k.clone(), val.clone());
            }
        }
        map.into_iter().collect()
    }
}

/// Guesses the built-in schema ID from an executable filename or directory path.
pub fn detect_schema_id_for_exe(dir_or_exe: &str) -> &'static str {
    let lower = dir_or_exe.to_ascii_lowercase();
    if lower.contains("ik_llama") || lower.contains("ik-llama") {
        "ik_llama"
    } else if lower.contains("rustingstrata") || lower.contains("rusting-strata") {
        "rustingstrata"
    } else if lower.contains("polystrata") || lower.contains("strata-poly") {
        "polystrata"
    } else if lower.contains("strata") {
        "strata"
    } else if lower.contains("basalt") {
        "basalt"
    } else if lower.contains("maya") {
        "maya"
    } else if lower.contains("llama-server") || lower.contains("llama.cpp") {
        "llama_cpp"
    } else {
        "generic_custom"
    }
}