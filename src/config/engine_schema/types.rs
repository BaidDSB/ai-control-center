use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnginePortStyle {
    /// `--host <host> --port <port>` (llama.cpp, Project Maya)
    HostAndPort,
    /// `--addr <host>:<port>` (RustingStrata, Generic custom)
    CombinedAddr,
    /// `--port <port>` (PolyStrata, Strata, Basalt)
    PortOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapRequirement {
    /// Option applies only to Mixture-of-Experts models (`expert_count > 1`).
    Moe,
    /// Option applies only when the model is not confirmed pure-instruct.
    Reasoning,
    /// Option applies only to sliding-window attention models.
    Swa,
    /// Option applies only to recurrent / hybrid SSM / DeltaNet models.
    Recurrent,
    /// Option applies only to models with baked-in MTP layers.
    Mtp,
}

impl ModelCapRequirement {
    /// Returns true when the option should be shown for the probed model capabilities.
    /// Non-probed / non-GGUF models (`!caps.probed`) always return true so nothing is hidden blindly.
    pub fn matches(self, caps: &crate::config::ModelCapabilities) -> bool {
        if !caps.probed {
            return true;
        }
        match self {
            Self::Moe => caps.is_moe,
            Self::Reasoning => !caps.reasoning_is_absent(),
            Self::Swa => caps.has_swa,
            Self::Recurrent => caps.is_recurrent,
            Self::Mtp => caps.has_baked_mtp,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineModelFormat {
    Gguf,
    Basalt,
    JsonOrGguf,
    Any,
}

impl EngineModelFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gguf => ".gguf",
            Self::Basalt => ".basalt",
            Self::JsonOrGguf => ".gguf / .json",
            Self::Any => "any model file",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Gguf => &["gguf"],
            Self::Basalt => &["basalt"],
            Self::JsonOrGguf => &["gguf", "json"],
            Self::Any => &["gguf", "basalt", "json", "safetensors", "bin"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineOptionKind {
    BoolFlag {
        default: bool,
    },
    IntRange {
        min: i32,
        max: i32,
        default: i32,
        /// When true, `default` value means "omit CLI flag".
        omit_default: bool,
    },
    FloatRange {
        min: f32,
        max: f32,
        step: f32,
        default: f32,
        omit_default: bool,
    },
    Select {
        options: &'static [&'static str],
        default: &'static str,
    },
    Text {
        placeholder: &'static str,
        default: &'static str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineOptionSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub tooltip: &'static str,
    pub hint_tag: &'static str,
    pub cli_flag: &'static str,
    pub aliases: &'static [&'static str],
    pub kind: EngineOptionKind,
    pub required_probed_flag: Option<&'static str>,
}

impl EngineOptionSpec {
    pub fn is_visible_for_probed(&self, probed_flags: &[String]) -> bool {
        if probed_flags.is_empty() {
            return true;
        }
        let Some(req) = self.required_probed_flag else {
            return true;
        };
        probed_flags
            .iter()
            .any(|f| f == req || self.aliases.contains(&f.as_str()))
    }

    pub fn default_value_string(&self) -> String {
        match self.kind {
            EngineOptionKind::BoolFlag { default } => {
                if default { "true" } else { "false" }.to_string()
            }
            EngineOptionKind::IntRange { default, .. } => default.to_string(),
            EngineOptionKind::FloatRange { default, .. } => format!("{default:.2}"),
            EngineOptionKind::Select { default, .. } => default.to_string(),
            EngineOptionKind::Text { default, .. } => default.to_string(),
        }
    }

    pub fn parse_bool(raw: &str, default: bool) -> bool {
        match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" => false,
            _ => default,
        }
    }

    pub fn is_default_value(&self, raw: &str) -> bool {
        let t = raw.trim();
        match self.kind {
            EngineOptionKind::BoolFlag { default } => Self::parse_bool(t, default) == default,
            EngineOptionKind::IntRange { default, .. } => {
                t.is_empty() || t.parse::<i32>().map(|v| v == default).unwrap_or(false)
            }
            EngineOptionKind::FloatRange { default, .. } => {
                t.is_empty()
                    || t.parse::<f32>()
                        .map(|v| (v - default).abs() < 1e-4)
                        .unwrap_or(false)
            }
            EngineOptionKind::Select { default, .. } => {
                t.is_empty() || t.eq_ignore_ascii_case(default)
            }
            EngineOptionKind::Text { default, .. } => t == default,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineSectionSpec {
    pub title: &'static str,
    pub default_open: bool,
    pub options: &'static [EngineOptionSpec],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnginePresetMacro {
    pub id: &'static str,
    pub label: &'static str,
    pub tooltip: &'static str,
    pub reset_others: bool,
    pub values: &'static [(&'static str, &'static str)],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineSchema {
    pub schema_id: &'static str,
    pub display_name: &'static str,
    pub supports_rpc: bool,
    pub uses_llama_cpp_inspector: bool,
    pub serve_subcommand: Option<&'static str>,
    pub fixed_leading_args: &'static [&'static str],
    pub port_style: EnginePortStyle,
    pub model_flag: &'static str,
    pub positional_model: bool,
    pub ctx_flag: &'static str,
    pub mmproj_flag: Option<&'static str>,
    pub mtp_flag: Option<&'static str>,
    pub parallel_flag: Option<&'static str>,
    pub default_check_endpoint: &'static str,
    pub model_format: EngineModelFormat,
    pub presets: &'static [EnginePresetMacro],
    pub sections: &'static [EngineSectionSpec],
}

impl EngineSchema {
    pub fn find_option_by_key(&self, key: &str) -> Option<&'static EngineOptionSpec> {
        for sec in self.sections {
            for opt in sec.options {
                if opt.key == key {
                    return Some(opt);
                }
            }
        }
        None
    }

    pub fn find_option_by_flag(&self, flag: &str) -> Option<&'static EngineOptionSpec> {
        let needle = flag.trim();
        if needle.is_empty() {
            return None;
        }
        for sec in self.sections {
            for opt in sec.options {
                if opt.cli_flag == needle || opt.aliases.contains(&needle) {
                    return Some(opt);
                }
            }
        }
        None
    }

    pub fn unused_options_for_version(
        &self,
        engine_opts: &BTreeMap<String, String>,
        probed_flags: &[String],
    ) -> Vec<&'static EngineOptionSpec> {
        if probed_flags.is_empty() {
            return Vec::new();
        }
        let mut hidden = Vec::new();
        for sec in self.sections {
            for opt in sec.options {
                if !opt.is_visible_for_probed(probed_flags)
                    && let Some(val) = engine_opts.get(opt.key)
                    && !opt.is_default_value(val)
                {
                    hidden.push(opt);
                }
            }
        }
        hidden
    }

    pub fn apply_preset(
        &self,
        preset_id: &str,
        engine_opts: &mut BTreeMap<String, String>,
    ) -> bool {
        let Some(preset) = self.presets.iter().find(|p| p.id == preset_id) else {
            return false;
        };
        if preset.reset_others {
            engine_opts.clear();
        }
        for (k, v) in preset.values {
            engine_opts.insert((*k).to_string(), (*v).to_string());
        }
        true
    }
}

