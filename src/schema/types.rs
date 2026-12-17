//! MODULE: src/schema/types.rs
//! OWNS: Data structures for declarative engine schemas, capability predicates, and KV mode helpers.
//! DEPENDS_ON: serde
//! INVARIANTS: `serve_subcommand` MUST carry field-level `#[serde(default)]` so omitted keys parse as None.
//! TESTS: tests/schema_gguf_tests.rs

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const SCHEMA_FORMAT_VERSION: u32 = 21;

pub const BUILTIN_SCHEMA_IDS: [&str; 7] = [
    "llama_cpp",
    "ik_llama",
    "polystrata",
    "rustingstrata",
    "strata",
    "basalt",
    "generic_custom",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortStyle {
    HostAndPort,
    Addr,
    PortOnly,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    Bool,
    Int,
    Float,
    Select,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapReq {
    Moe,
    Reasoning,
    BinaryReasoning,
    EffortReasoning,
    NumericReasoning,
    Swa,
    Recurrent,
    BakedMtp,
}

impl CapReq {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "moe" | "is_moe" | "requires_moe" => Some(Self::Moe),
            "reasoning" | "requires_reasoning" | "any_reasoning" => Some(Self::Reasoning),
            "binary_reasoning" | "reasoning_binary" => Some(Self::BinaryReasoning),
            "effort_reasoning" | "reasoning_effort" | "discrete_reasoning" => {
                Some(Self::EffortReasoning)
            }
            "numeric_reasoning" | "reasoning_numeric" => Some(Self::NumericReasoning),
            "swa" | "has_swa" | "requires_swa" => Some(Self::Swa),
            "recurrent" | "is_recurrent" | "requires_recurrent" | "ssm" => Some(Self::Recurrent),
            "mtp" | "baked_mtp" | "has_baked_mtp" | "requires_mtp" => Some(Self::BakedMtp),
            _ => None,
        }
    }
}

/// Top-level `engine_schemas.toml` container holding all editable engine definitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSchemasFile {
    pub schema_version: u32,
    pub engines: BTreeMap<String, EngineSchema>,
}

impl Default for EngineSchemasFile {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_FORMAT_VERSION,
            engines: BTreeMap::new(),
        }
    }
}

/// Declarative definition for one inference backend (CLI conventions + Simple Mode UI sections).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSchema {
    pub schema_id: String,
    pub display_name: String,
    pub supports_rpc: bool,
    pub uses_llama_cpp_inspector: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serve_subcommand: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed_leading_args: Vec<String>,
    pub port_style: String,
    pub model_flag: String,
    pub positional_model: bool,
    pub ctx_flag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mmproj_flag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtp_flag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_flag: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default_check_endpoint: String,
    pub model_format: String,
    #[serde(default)]
    pub sections: Vec<EngineSection>,
}

impl Default for EngineSchema {
    fn default() -> Self {
        Self {
            schema_id: "generic_custom".to_string(),
            display_name: "Generic / Custom".to_string(),
            supports_rpc: false,
            uses_llama_cpp_inspector: false,
            serve_subcommand: None,
            fixed_leading_args: Vec::new(),
            port_style: "host_and_port".to_string(),
            model_flag: "-m".to_string(),
            positional_model: false,
            ctx_flag: "-c".to_string(),
            mmproj_flag: None,
            mtp_flag: None,
            parallel_flag: None,
            default_check_endpoint: String::new(),
            model_format: "gguf".to_string(),
            sections: Vec::new(),
        }
    }
}

impl EngineSchema {
    /// Parses `port_style` string into a typed `PortStyle`.
    pub fn port_style_kind(&self) -> PortStyle {
        match self.port_style.trim().to_ascii_lowercase().as_str() {
            "host_and_port" | "host_port" => PortStyle::HostAndPort,
            "addr" | "addr_combined" | "combined_addr" | "addr_flag" | "host_colon_port" => PortStyle::Addr,
            "port_only" | "port" => PortStyle::PortOnly,
            "none" | "" => PortStyle::None,
            _ => PortStyle::HostAndPort,
        }
    }

    /// File extensions scanned in the models directory for this engine.
    pub fn model_extensions(&self) -> &'static [&'static str] {
        match self.model_format.trim().to_ascii_lowercase().as_str() {
            "basalt" => &["basalt"],
            "json" | "config_json" => &["json"],
            "gguf_or_basalt" => &["gguf", "basalt"],
            "any" => &["gguf", "basalt", "json"],
            _ => &["gguf"],
        }
    }

    /// True if this engine accepts `.gguf` files (enabling GGUF capability probing and VRAM estimation).
    pub fn uses_gguf(&self) -> bool {
        self.model_extensions().contains(&"gguf")
    }

    /// Iterates every option across all sections in declaration order.
    pub fn all_options(&self) -> impl Iterator<Item = &EngineOption> {
        self.sections.iter().flat_map(|s| s.options.iter())
    }

    /// Looks up an option by its unique key.
    pub fn find_option(&self, key: &str) -> Option<&EngineOption> {
        self.all_options().find(|o| o.key == key)
    }

    /// True when an option is visible for the given cached `--help` probe flags.
    pub fn is_option_probed_visible(opt: &EngineOption, probed_flags: &HashSet<String>) -> bool {
        let Some(req) = opt.required_probed_flag.as_deref() else {
            return true;
        };
        if probed_flags.is_empty() || req.trim().is_empty() {
            return true;
        }
        probed_flags.contains(req)
    }
}

/// Collapsible Inspector section inside an engine schema.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSection {
    pub title: String,
    pub default_open: bool,
    #[serde(default)]
    pub options: Vec<EngineOption>,
}

/// Single declarative flag/widget binding inside an `EngineSection`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineOption {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint_tag: String,
    pub cli_flag: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default)]
    pub default: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub placeholder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    pub omit_default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_probed_flag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_model_cap: Option<String>,
}

impl EngineOption {
    pub fn option_kind(&self) -> OptionKind {
        match self.kind.trim().to_ascii_lowercase().as_str() {
            "bool" | "bool_flag" => OptionKind::Bool,
            "int" | "int_range" => OptionKind::Int,
            "float" | "float_range" => OptionKind::Float,
            "select" => OptionKind::Select,
            _ => OptionKind::Text,
        }
    }

    pub fn cap_req(&self) -> Option<CapReq> {
        self.requires_model_cap.as_deref().and_then(CapReq::parse)
    }

    /// True if `val` equals this option's default value (numeric-aware for floats/ints).
    pub fn is_default_value(&self, val: &str) -> bool {
        let v = val.trim();
        let d = self.default.trim();
        if v.eq_ignore_ascii_case(d) {
            return true;
        }
        if matches!(self.option_kind(), OptionKind::Float)
            && let (Ok(vf), Ok(df)) = (v.parse::<f64>(), d.parse::<f64>())
        {
            return (vf - df).abs() < 1e-6;
        }
        false
    }
}

/// True when RustingStrata is set to separate K/V mode (`--k` / `--v`) instead of unified (`--kv`).
pub fn rustingstrata_kv_is_separate(opts: &BTreeMap<String, String>) -> bool {
    if let Some(mode) = opts.get("kv_mode") {
        return mode.trim().eq_ignore_ascii_case("separate");
    }
    opts.get("kv_k")
        .is_some_and(|v| !v.trim().is_empty() && !v.eq_ignore_ascii_case("default"))
        || opts
            .get("kv_v")
            .is_some_and(|v| !v.trim().is_empty() && !v.eq_ignore_ascii_case("default"))
}

/// True when llama.cpp / ik_llama is set to separate K/V mode (`-ctk` / `-ctv`) instead of unified (`K=V`).
pub fn llama_kv_is_separate(opts: &BTreeMap<String, String>) -> bool {
    if let Some(mode) = opts.get("kv_mode") {
        return mode.trim().eq_ignore_ascii_case("separate");
    }
    let norm = |k: &str| -> &str {
        match opts.get(k).map(|s| s.trim()) {
            Some(v) if !v.is_empty() && !v.eq_ignore_ascii_case("default") => v,
            _ => "default",
        }
    };
    !norm("cache_type_k").eq_ignore_ascii_case(norm("cache_type_v"))
}