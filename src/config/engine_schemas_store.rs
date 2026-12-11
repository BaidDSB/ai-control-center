use super::engine_schema::{
    ALL_ENGINE_SCHEMAS, EngineModelFormat, EngineOptionKind, EngineOptionSpec, EnginePortStyle,
    EngineSchema, ModelCapRequirement, SCHEMA_GENERIC_CUSTOM,
};
#[cfg(target_os = "windows")]
use crate::platform::CommandExtPlatform;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{OnceLock, RwLock};

pub const ENGINE_SCHEMAS_FILENAME: &str = "engine_schemas.toml";

const FILE_HEADER_COMMENT: &str = "# AI Control Center — Unified Engine Schemas (Core / Plus / Personal)\n\
# Single source of truth for all Simple Mode dropdowns, flags, presets, and CLI builders.\n\
# Edit any engine (`llama_cpp`, `ik_llama`, `polystrata`, `rustingstrata`, `strata`, `basalt`,\n\
# `maya`, `generic_custom`), save this file, and click \"Reload Schemas\" in the app.\n\n";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSchemasFile {
    pub schema_version: u32,
    pub llama_cpp: LlamaCppSchemaConfig,
    pub engines: BTreeMap<String, LiveEngineSchema>,
}

impl Default for EngineSchemasFile {
    fn default() -> Self {
        Self::built_in_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LlamaCppSchemaConfig {
    pub ctx_presets: Vec<u32>,
    pub kv_cache_types: Vec<String>,
    pub flash_attn: Vec<String>,
    pub load_modes: Vec<String>,
    pub ngl_modes: Vec<String>,
    pub fit_modes: Vec<String>,
    pub reasoning_families: Vec<String>,
    pub reasoning_efforts: Vec<String>,
    pub reasoning_binary: Vec<String>,
    pub reasoning_formats: Vec<String>,
    pub spec_types: Vec<String>,
    /// Additional Simple Mode sections rendered inside the llama.cpp inspector.
    pub sections: Vec<LiveEngineSection>,
}

impl Default for LlamaCppSchemaConfig {
    fn default() -> Self {
        Self {
            ctx_presets: vec![8192, 16384, 32768, 65536, 131072, 262144],
            kv_cache_types: vec![
                "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "iq4_nl", "turbo4", "turbo3", "turbo2",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            flash_attn: vec!["on", "off", "auto"].into_iter().map(String::from).collect(),
            load_modes: vec!["auto", "none", "mmap", "mlock", "dio"]
                .into_iter()
                .map(String::from)
                .collect(),
            ngl_modes: vec!["auto", "custom"].into_iter().map(String::from).collect(),
            fit_modes: vec!["default", "on", "off"].into_iter().map(String::from).collect(),
            reasoning_families: vec!["none", "binary", "effort3"]
                .into_iter()
                .map(String::from)
                .collect(),
            reasoning_efforts: vec!["xhigh", "medium", "low", "off"]
                .into_iter()
                .map(String::from)
                .collect(),
            reasoning_binary: vec!["on", "off"].into_iter().map(String::from).collect(),
            reasoning_formats: vec!["deepseek", "default", "none"]
                .into_iter()
                .map(String::from)
                .collect(),
            spec_types: vec!["off", "draft-mtp", "ngram-simple", "ngram-mod"]
                .into_iter()
                .map(String::from)
                .collect(),
            sections: vec![LiveEngineSection {
                title: "Extra llama.cpp Flags (engine_schemas.toml)".to_string(),
                default_open: false,
                options: vec![
                    LiveEngineOption {
                        key: "no_warmup".to_string(),
                        label: "Skip Warmup".to_string(),
                        tooltip: "Skips dummy warmup pass on model load (--no-warmup).".to_string(),
                        hint_tag: "[Speed]".to_string(),
                        cli_flag: "--no-warmup".to_string(),
                        aliases: Vec::new(),
                        kind: "bool".to_string(),
                        options: Vec::new(),
                        default: "false".to_string(),
                        placeholder: String::new(),
                        min: None,
                        max: None,
                        step: None,
                        omit_default: true,
                        required_probed_flag: None,
                        requires_model_cap: None,
                    },
                    LiveEngineOption {
                        key: "cache_reuse".to_string(),
                        label: "Cache Reuse Min Chunk".to_string(),
                        tooltip: "Minimum token chunk size for KV prompt cache reuse (0 = disabled)."
                            .to_string(),
                        hint_tag: "[Speed]".to_string(),
                        cli_flag: "--cache-reuse".to_string(),
                        aliases: Vec::new(),
                        kind: "int".to_string(),
                        options: Vec::new(),
                        default: "0".to_string(),
                        placeholder: String::new(),
                        min: Some(0.0),
                        max: Some(4096.0),
                        step: None,
                        omit_default: true,
                        required_probed_flag: None,
                        requires_model_cap: None,
                    },
                    LiveEngineOption {
                        key: "kv_stream_arena_mib".to_string(),
                        label: "KV Stream Arena (MiB — TQP)".to_string(),
                        tooltip: "TurboQuant Plus shared CUDA arena for block-streaming KV in MiB (0 = off)."
                            .to_string(),
                        hint_tag: "[VRAM]".to_string(),
                        cli_flag: "--kv-stream-arena-mib".to_string(),
                        aliases: Vec::new(),
                        kind: "int".to_string(),
                        options: Vec::new(),
                        default: "0".to_string(),
                        placeholder: String::new(),
                        min: Some(0.0),
                        max: Some(16384.0),
                        step: None,
                        omit_default: true,
                        required_probed_flag: Some("--kv-stream-arena-mib".to_string()),
                        requires_model_cap: None,
                    },
                ],
            }],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveEngineSchema {
    pub schema_id: String,
    pub display_name: String,
    pub supports_rpc: bool,
    pub uses_llama_cpp_inspector: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    pub serve_subcommand: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fixed_leading_args: Vec<String>,
    pub port_style: EnginePortStyle,
    pub model_flag: String,
    pub positional_model: bool,
    pub ctx_flag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mmproj_flag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtp_flag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallel_flag: Option<String>,
    pub default_check_endpoint: String,
    pub model_format: EngineModelFormat,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<LiveEnginePreset>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<LiveEngineSection>,
}

impl Default for LiveEngineSchema {
    fn default() -> Self {
        Self::from_static(&SCHEMA_GENERIC_CUSTOM)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LiveEnginePreset {
    pub id: String,
    pub label: String,
    pub tooltip: String,
    pub reset_others: bool,
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LiveEngineSection {
    pub title: String,
    pub default_open: bool,
    pub options: Vec<LiveEngineOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveEngineOption {
    pub key: String,
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hint_tag: String,
    pub cli_flag: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// One of: "bool", "int", "float", "select", "text"
    pub kind: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    pub default: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub placeholder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    pub omit_default: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_probed_flag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    pub requires_model_cap: Option<ModelCapRequirement>,
}

impl Default for LiveEngineOption {
    fn default() -> Self {
        Self {
            key: String::new(),
            label: String::new(),
            tooltip: String::new(),
            hint_tag: String::new(),
            cli_flag: String::new(),
            aliases: Vec::new(),
            kind: "text".to_string(),
            options: Vec::new(),
            default: String::new(),
            placeholder: String::new(),
            min: None,
            max: None,
            step: None,
            omit_default: true,
            required_probed_flag: None,
            requires_model_cap: None,
        }
    }
}

fn infer_builtin_model_cap(key: &str) -> Option<ModelCapRequirement> {
    match key {
        // MoE-only expert routing, offload, and expert-cache controls
        "cpu_moe"
        | "n_cpu_moe"
        | "moe_cache_mib"
        | "disable_fused_moe"
        | "smart_expert_reduction"
        | "ram_experts_mib"
        | "lock_experts"
        | "cold_lut"
        | "cold_q2_lut"
        | "expert_profile"
        | "expert_profile_save"
        | "expert_profile_save_every"
        | "expert_swaps"
        | "no_gpu_experts"
        | "defer_rank"
        | "tail_skip"
        | "skip_weight"
        | "cache_bias"
        | "route_top"
        | "expert_gpu"
        | "expert_gpu_reserve_mib"
        | "fixed_experts"
        | "resident_experts"
        | "resident_cpu_experts"
        | "mmap_experts"
        | "expert_cache"
        | "expert_cache_per_layer"
        | "dump_routing"
        | "adapt_every"
        | "adapt_swaps"
        | "adapt_decay"
        | "adapt_min_gain"
        | "adapt_async"
        | "peer_adapt_swaps"
        | "expert_cache_remote_placement"
        | "draft_experts"
        | "route_prior"
        | "route_tail_skip" => Some(ModelCapRequirement::Moe),

        // Reasoning / thinking controls (hidden on confirmed pure-instruct models)
        "reasoning"
        | "reasoning_effort"
        | "reasoning_format"
        | "reasoning_budget_tokens"
        | "think"
        | "preserve_thinking"
        | "thinking_budget"
        | "thinking_loop_tokens"
        | "answer_room" => Some(ModelCapRequirement::Reasoning),

        // Baked-in MTP controls (external draft_model remains visible)
        "mtp"
        | "mtp_max_t"
        | "mtp_q4"
        | "mtp_draft_vocab"
        | "mtp_hnorm"
        | "batch_mtp" => Some(ModelCapRequirement::Mtp),

        _ => None,
    }
}

impl LiveEngineOption {
    pub fn from_static(opt: &EngineOptionSpec) -> Self {
        let mut out = Self {
            key: opt.key.to_string(),
            label: opt.label.to_string(),
            tooltip: opt.tooltip.to_string(),
            hint_tag: opt.hint_tag.to_string(),
            cli_flag: opt.cli_flag.to_string(),
            aliases: opt.aliases.iter().map(|s| (*s).to_string()).collect(),
            required_probed_flag: opt.required_probed_flag.map(String::from),
            requires_model_cap: infer_builtin_model_cap(opt.key),
            ..Self::default()
        };
        match opt.kind {
            EngineOptionKind::BoolFlag { default } => {
                out.kind = "bool".to_string();
                out.default = if default { "true" } else { "false" }.to_string();
                out.omit_default = true;
            }
            EngineOptionKind::IntRange {
                min,
                max,
                default,
                omit_default,
            } => {
                out.kind = "int".to_string();
                out.min = Some(min as f64);
                out.max = Some(max as f64);
                out.default = default.to_string();
                out.omit_default = omit_default;
            }
            EngineOptionKind::FloatRange {
                min,
                max,
                step,
                default,
                omit_default,
            } => {
                out.kind = "float".to_string();
                out.min = Some(min as f64);
                out.max = Some(max as f64);
                out.step = Some(step as f64);
                out.default = format!("{default:.2}");
                out.omit_default = omit_default;
            }
            EngineOptionKind::Select { options, default } => {
                out.kind = "select".to_string();
                out.options = options.iter().map(|s| (*s).to_string()).collect();
                out.default = default.to_string();
                out.omit_default = true;
            }
            EngineOptionKind::Text {
                placeholder,
                default,
            } => {
                out.kind = "text".to_string();
                out.placeholder = placeholder.to_string();
                out.default = default.to_string();
                out.omit_default = true;
            }
        }
        out
    }

    pub fn kind_norm(&self) -> &str {
        self.kind.trim()
    }

    pub fn is_bool(&self) -> bool {
        self.kind_norm().eq_ignore_ascii_case("bool")
    }

    pub fn default_bool(&self) -> bool {
        EngineOptionSpec::parse_bool(&self.default, false)
    }

    pub fn default_i32(&self) -> i32 {
        self.default.trim().parse::<i32>().unwrap_or(0)
    }

    pub fn default_f32(&self) -> f32 {
        self.default.trim().parse::<f32>().unwrap_or(0.0)
    }

    pub fn is_visible_for_probed(&self, probed_flags: &[String]) -> bool {
        if probed_flags.is_empty() {
            return true;
        }
        let Some(req) = self.required_probed_flag.as_deref().filter(|s| !s.trim().is_empty())
        else {
            return true;
        };
        probed_flags
            .iter()
            .any(|f| f == req || self.aliases.iter().any(|a| a == f))
    }

    pub fn is_visible_for_caps(
        &self,
        caps: &super::gguf::ModelCapabilities,
        show_all: bool,
    ) -> bool {
        if show_all {
            return true;
        }
        match self.requires_model_cap {
            Some(req) => req.matches(caps),
            None => true,
        }
    }

    pub fn is_default_value(&self, raw: &str) -> bool {
        let t = raw.trim();
        match self.kind_norm().to_ascii_lowercase().as_str() {
            "bool" => EngineOptionSpec::parse_bool(t, self.default_bool()) == self.default_bool(),
            "int" => t.is_empty() || t.parse::<i32>().map(|v| v == self.default_i32()).unwrap_or(false),
            "float" => {
                t.is_empty()
                    || t.parse::<f32>()
                        .map(|v| (v - self.default_f32()).abs() < 1e-4)
                        .unwrap_or(false)
            }
            "select" => t.is_empty() || t.eq_ignore_ascii_case(self.default.trim()),
            _ => t == self.default.trim(),
        }
    }

    pub fn push_cli_args(&self, raw: Option<&str>, args: &mut Vec<String>) {
        let flag = self.cli_flag.trim();
        if flag.is_empty() {
            return;
        }
        match self.kind_norm().to_ascii_lowercase().as_str() {
            "bool" => {
                let def = self.default_bool();
                let enabled = raw
                    .map(|r| EngineOptionSpec::parse_bool(r, def))
                    .unwrap_or(def);
                if enabled {
                    args.push(flag.to_string());
                }
            }
            "int" => {
                let def = self.default_i32();
                if let Some(r) = raw
                    && let Ok(v) = r.trim().parse::<i32>()
                    && (!self.omit_default || v != def)
                {
                    args.push(flag.to_string());
                    args.push(v.to_string());
                }
            }
            "float" => {
                let def = self.default_f32();
                if let Some(r) = raw
                    && let Ok(v) = r.trim().parse::<f32>()
                    && (!self.omit_default || (v - def).abs() >= 1e-4)
                {
                    args.push(flag.to_string());
                    args.push(format!("{v:.2}"));
                }
            }
            "select" => {
                if let Some(r) = raw {
                    let val = r.trim();
                    if !val.is_empty()
                        && (!self.omit_default || !val.eq_ignore_ascii_case(self.default.trim()))
                    {
                        args.push(flag.to_string());
                        args.push(val.to_string());
                    }
                }
            }
            _ => {
                if let Some(r) = raw {
                    let val = r.trim();
                    if !val.is_empty() && (!self.omit_default || val != self.default.trim()) {
                        args.push(flag.to_string());
                        args.push(val.to_string());
                    }
                }
            }
        }
    }
}

impl LiveEngineSchema {
    pub fn from_static(s: &EngineSchema) -> Self {
        Self {
            schema_id: s.schema_id.to_string(),
            display_name: s.display_name.to_string(),
            supports_rpc: s.supports_rpc,
            uses_llama_cpp_inspector: s.uses_llama_cpp_inspector,
            serve_subcommand: s.serve_subcommand.map(String::from),
            fixed_leading_args: s.fixed_leading_args.iter().map(|x| (*x).to_string()).collect(),
            port_style: s.port_style,
            model_flag: s.model_flag.to_string(),
            positional_model: s.positional_model,
            ctx_flag: s.ctx_flag.to_string(),
            mmproj_flag: s.mmproj_flag.map(String::from),
            mtp_flag: s.mtp_flag.map(String::from),
            parallel_flag: s.parallel_flag.map(String::from),
            default_check_endpoint: s.default_check_endpoint.to_string(),
            model_format: s.model_format,
            presets: s
                .presets
                .iter()
                .map(|p| LiveEnginePreset {
                    id: p.id.to_string(),
                    label: p.label.to_string(),
                    tooltip: p.tooltip.to_string(),
                    reset_others: p.reset_others,
                    values: p
                        .values
                        .iter()
                        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                        .collect(),
                })
                .collect(),
            sections: s
                .sections
                .iter()
                .map(|sec| LiveEngineSection {
                    title: sec.title.to_string(),
                    default_open: sec.default_open,
                    options: sec
                        .options
                        .iter()
                        .map(LiveEngineOption::from_static)
                        .collect(),
                })
                .collect(),
        }
    }

    pub fn find_option_by_flag(&self, flag: &str) -> Option<&LiveEngineOption> {
        let needle = flag.trim();
        if needle.is_empty() {
            return None;
        }
        for sec in &self.sections {
            for opt in &sec.options {
                if opt.cli_flag == needle || opt.aliases.iter().any(|a| a == needle) {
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
    ) -> Vec<&LiveEngineOption> {
        if probed_flags.is_empty() {
            return Vec::new();
        }
        let mut hidden = Vec::new();
        for sec in &self.sections {
            for opt in &sec.options {
                if !opt.is_visible_for_probed(probed_flags)
                    && let Some(val) = engine_opts.get(&opt.key)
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
        for (k, v) in &preset.values {
            engine_opts.insert(k.clone(), v.clone());
        }
        true
    }
}

impl EngineSchemasFile {
    pub fn built_in_default() -> Self {
        let mut engines = BTreeMap::new();
        for &s in ALL_ENGINE_SCHEMAS {
            engines.insert(s.schema_id.to_string(), LiveEngineSchema::from_static(s));
        }
        Self {
            schema_version: 13,
            llama_cpp: LlamaCppSchemaConfig::default(),
            engines,
        }
    }

    pub fn to_pretty_toml(&self) -> Result<String, String> {
        let raw_body = toml::to_string_pretty(self)
            .map_err(|e| format!("Failed serializing {ENGINE_SCHEMAS_FILENAME}: {e}"))?;
        let annotated = annotate_engine_schemas_toml(&raw_body);
        Ok(format!("{FILE_HEADER_COMMENT}{annotated}"))
    }
}

static SCHEMAS_STORE: OnceLock<RwLock<EngineSchemasFile>> = OnceLock::new();
static SCHEMAS_STATUS: OnceLock<RwLock<String>> = OnceLock::new();

fn store() -> &'static RwLock<EngineSchemasFile> {
    SCHEMAS_STORE.get_or_init(|| RwLock::new(EngineSchemasFile::built_in_default()))
}

fn set_status(msg: String) {
    let lock = SCHEMAS_STATUS.get_or_init(|| RwLock::new(String::new()));
    if let Ok(mut guard) = lock.write() {
        *guard = msg;
    }
}

pub fn last_engine_schemas_status() -> String {
    SCHEMAS_STATUS
        .get_or_init(|| RwLock::new(String::new()))
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn default_engine_schemas_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        if dir.join(super::schema::CONFIG_FILE_V3).is_file() {
            return dir.join(ENGINE_SCHEMAS_FILENAME);
        }
        if let Ok(cwd) = std::env::current_dir()
            && cwd.join(super::schema::CONFIG_FILE_V3).is_file()
        {
            return cwd.join(ENGINE_SCHEMAS_FILENAME);
        }
        return dir.join(ENGINE_SCHEMAS_FILENAME);
    }
    PathBuf::from(ENGINE_SCHEMAS_FILENAME)
}

pub fn ensure_default_engine_schemas_file(path: &Path) -> Result<bool, String> {
    if path.exists() {
        return Ok(false);
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating schema dir {}: {e}", parent.display()))?;
    }
    let content = EngineSchemasFile::built_in_default().to_pretty_toml()?;
    fs::write(path, content).map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    Ok(true)
}

fn engine_banner_comment(engine_id: &str) -> &'static str {
    match engine_id {
        "basalt" => "\n\
# ==============================================================================\n\
# ENGINE: BASALT  (jesdga95/basalt — Blackwell sm_120, serves .basalt packs)\n\
# Launch style: basalt serve <model.basalt> --max-context <ctx> --port <port>\n\
# Edit presets or options below, save, and click \"Reload Schemas\" in the app.\n\
# ==============================================================================\n",
        "generic_custom" => "\n\
# ==============================================================================\n\
# ENGINE: GENERIC / CUSTOM CLI  (Fallback for any arbitrary user backend)\n\
# Uses Extra/Custom Flags template ({model}, {ctx}, {host}, {port}, {addr}).\n\
# ==============================================================================\n",
        "ik_llama" => "\n\
# ==============================================================================\n\
# ENGINE: IK_LLAMA.CPP  (Isolated fork — Fused MoE / MLA / RTR / Graph Split)\n\
# Launch style: llama-server -m <model.gguf> -c <ctx> --host <h> --port <p>\n\
# ==============================================================================\n",
        "llama_cpp" => "\n\
# ==============================================================================\n\
# ENGINE: LLAMA.CPP  (Mainline / TurboQuant — main dropdowns & extra flags are\n\
# above under the top-level [llama_cpp] block.)\n\
# ==============================================================================\n",
        "maya" => "\n\
# ==============================================================================\n\
# ENGINE: PROJECT MAYA  (mw00/project-maya — maya / maya-ik2)\n\
# Launch style: START-MAYA.bat --model <gguf/json> --max-context <ctx> --host <h> --port <p>\n\
# ==============================================================================\n",
        "polystrata" => "\n\
# ==============================================================================\n\
# ENGINE: POLYSTRATA  (strata-poly — Inkling / Qwen / MoE)\n\
# Launch style: strata --engine strata-poly --model <gguf> --max-context <ctx> --port <p>\n\
# ==============================================================================\n",
        "rustingstrata" => "\n\
# ==============================================================================\n\
# ENGINE: RUSTINGSTRATA  (Rust MoE / GGUF server)\n\
# Launch style: rustingstrata serve --model <gguf> --gpu --ctx <ctx> --addr <h:p>\n\
# ==============================================================================\n",
        "strata" => "\n\
# ==============================================================================\n\
# ENGINE: STRATA  (Niko1221/Strata — Qwen3.8-Flash-Next / QFN & MoE)\n\
# Multi-file / 3-shard GGUF note:\n\
#   - Pick ONLY Shard 1 (...-00001-of-00003.gguf) in Model File; keep all shards\n\
#     in the same folder and Strata loads the remaining shards automatically.\n\
#   - If you have a separate PLE table GGUF, set it in --ple-gguf.\n\
#   - If launching via server.py, pass your strata-<model>.json in --config.\n\
# ==============================================================================\n",
        _ => "\n\
# ==============================================================================\n\
# CUSTOM USER ENGINE SCHEMA\n\
# ==============================================================================\n",
    }
}

fn engine_short_tag(engine_id: &str) -> &'static str {
    match engine_id {
        "basalt" => "BASALT",
        "generic_custom" => "GENERIC / CUSTOM",
        "ik_llama" => "IK_LLAMA.CPP",
        "llama_cpp" => "LLAMA.CPP",
        "maya" => "PROJECT MAYA",
        "polystrata" => "POLYSTRATA",
        "rustingstrata" => "RUSTINGSTRATA",
        "strata" => "STRATA (Niko1221 / QFN)",
        _ => "CUSTOM ENGINE",
    }
}

fn annotate_engine_schemas_toml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4096);
    out.push_str(
        "# ------------------------------------------------------------------------------\n\
# QUICK EDIT GUIDE:\n\
#   - Every engine below is clearly separated by a `# === ENGINE: ... ===` banner.\n\
#   - Add new dropdown items inside `options = [...]` or new `[[engines.<id>.sections.options]]`.\n\
#   - Save this file and click \"Reload Schemas\" in Setup -> Engines & Schemas.\n\
# ------------------------------------------------------------------------------\n\n",
    );

    let mut seen_preset_hdr: std::collections::HashSet<String> = std::collections::HashSet::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "[llama_cpp]" {
            out.push_str(
                "\n# ==============================================================================\n\
# ENGINE: LLAMA.CPP  (Mainline / TurboQuant)\n\
# Controls Simple Mode dropdowns (ctx_presets, kv_cache_types, flash_attn,\n\
# load_modes, reasoning, spec_types) and optional extra sections below.\n\
# ==============================================================================\n",
            );
        } else if trimmed == "[[llama_cpp.sections]]" {
            out.push_str("\n# --- [LLAMA.CPP] Extra Simple Mode Section ---\n");
        } else if let Some(rest) = trimmed.strip_prefix("[engines.")
            && let Some(eid) = rest.strip_suffix(']')
            && !eid.contains('.')
        {
            out.push_str(engine_banner_comment(eid));
        } else if let Some(rest) = trimmed.strip_prefix("[[engines.")
            && let Some(eid) = rest.strip_suffix(".presets]]")
            && !eid.contains('.')
        {
            if seen_preset_hdr.insert(eid.to_string()) {
                out.push_str(&format!(
                    "\n# --- [{}] One-Click Presets (shown at top of Profile Inspector) ---\n",
                    engine_short_tag(eid)
                ));
            }
        } else if let Some(rest) = trimmed.strip_prefix("[[engines.")
            && let Some(eid) = rest.strip_suffix(".sections]]")
            && !eid.contains('.')
        {
            out.push_str(&format!(
                "\n# --- [{}] Inspector Collapsible Section ---\n",
                engine_short_tag(eid)
            ));
        }

        out.push_str(line);
        out.push('\n');
    }
    out
}

fn merge_built_in_updates_if_older(parsed: &mut EngineSchemasFile) -> bool {
    let builtin = EngineSchemasFile::built_in_default();
    if parsed.schema_version >= builtin.schema_version {
        return false;
    }

    // v8 clean engine isolation migration:
    // - Replaces built-in engine schemas with deduplicated, binary-verified v8 definitions
    // - Adds isolated `ik_llama` engine schema
    // - Preserves any genuinely user-authored custom options not in the built-in or retired sets
    let retired: std::collections::HashSet<&str> = [
        "fused_moe",
        "rpc",
        "conv_cache",
        "kv_streaming",
        "low_ram",
        "gpu_roles",
        "remote_expert_opt",
        "pcie_frac",
        "kv_grow",
        "idle_sleep",
        "tune",
        "access",
    ]
    .into_iter()
    .collect();

    for sid in [
        "llama_cpp",
        "ik_llama",
        "polystrata",
        "rustingstrata",
        "strata",
        "basalt",
        "maya",
    ] {
        let Some(b_eng) = builtin.engines.get(sid) else {
            continue;
        };
        let builtin_keys: std::collections::HashSet<&str> = b_eng
            .sections
            .iter()
            .flat_map(|s| s.options.iter().map(|o| o.key.as_str()))
            .collect();
        let mut custom_opts: Vec<LiveEngineOption> = Vec::new();
        if let Some(old_eng) = parsed.engines.get(sid) {
            for sec in &old_eng.sections {
                for opt in &sec.options {
                    let k = opt.key.as_str();
                    if !builtin_keys.contains(k) && !retired.contains(k) {
                        custom_opts.push(opt.clone());
                    }
                }
            }
        }
        let mut upgraded = b_eng.clone();
        if !custom_opts.is_empty() {
            upgraded.sections.push(LiveEngineSection {
                title: "Custom User Options".to_string(),
                default_open: false,
                options: custom_opts,
            });
        }
        parsed.engines.insert(sid.to_string(), upgraded);
    }

    // Add any new llama.cpp extra options (e.g. --kv-stream-arena-mib) non-destructively
    let existing_llama_keys: std::collections::HashSet<String> = parsed
        .llama_cpp
        .sections
        .iter()
        .flat_map(|s| s.options.iter().map(|o| o.key.clone()))
        .collect();
    for bsec in &builtin.llama_cpp.sections {
        let missing: Vec<LiveEngineOption> = bsec
            .options
            .iter()
            .filter(|o| !existing_llama_keys.contains(&o.key))
            .cloned()
            .collect();
        if missing.is_empty() {
            continue;
        }
        if let Some(sec0) = parsed.llama_cpp.sections.first_mut() {
            sec0.options.extend(missing);
        } else {
            parsed.llama_cpp.sections.push(LiveEngineSection {
                title: bsec.title.clone(),
                default_open: bsec.default_open,
                options: missing,
            });
        }
    }

    parsed.schema_version = builtin.schema_version;
    true
}

pub fn reload_engine_schemas_from(path: &Path) -> Result<usize, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let mut parsed = toml::from_str::<EngineSchemasFile>(&raw)
        .map_err(|e| format!("TOML error in {ENGINE_SCHEMAS_FILENAME}: {e}"))?;
    let old_ver = parsed.schema_version;
    let mut upgraded_note = String::new();
    if merge_built_in_updates_if_older(&mut parsed) {
        let bak_ext = format!("toml.v{old_ver}.bak");
        let bak = path.with_extension(&bak_ext);
        let _ = fs::copy(path, &bak);
        if let Ok(updated_toml) = parsed.to_pretty_toml() {
            let _ = fs::write(path, updated_toml);
            upgraded_note = format!(
                " (auto-upgraded v{old_ver} -> v{}; backup: .{bak_ext})",
                parsed.schema_version
            );
        }
    }
    let engine_count = parsed.engines.len();
    let option_count: usize = parsed.llama_cpp.sections.iter().map(|s| s.options.len()).sum::<usize>()
        + parsed
            .engines
            .values()
            .flat_map(|e| e.sections.iter())
            .map(|s| s.options.len())
            .sum::<usize>();
    if let Ok(mut guard) = store().write() {
        *guard = parsed;
    }
    set_status(format!(
        "Loaded {engine_count} engines ({option_count} options) from {ENGINE_SCHEMAS_FILENAME}{upgraded_note}"
    ));
    Ok(option_count)
}

pub fn init_engine_schemas() {
    let path = default_engine_schemas_path();
    if let Err(err) = ensure_default_engine_schemas_file(&path) {
        set_status(err);
        return;
    }
    if let Err(err) = reload_engine_schemas_from(&path) {
        set_status(err);
    }
}

pub fn reload_default_engine_schemas() {
    let path = default_engine_schemas_path();
    if let Err(err) = ensure_default_engine_schemas_file(&path) {
        set_status(err);
        return;
    }
    if let Err(err) = reload_engine_schemas_from(&path) {
        set_status(err);
    }
}

pub fn reset_default_engine_schemas() {
    let path = default_engine_schemas_path();
    if path.is_file() {
        let bak = path.with_extension("toml.bak");
        let _ = fs::copy(&path, &bak);
    }
    match EngineSchemasFile::built_in_default().to_pretty_toml() {
        Ok(content) => {
            if let Err(e) = fs::write(&path, content) {
                set_status(format!("Failed writing {}: {e}", path.display()));
                return;
            }
            if let Err(err) = reload_engine_schemas_from(&path) {
                set_status(err);
            } else {
                set_status(format!(
                    "Reset {ENGINE_SCHEMAS_FILENAME} to defaults (backup saved as .toml.bak)"
                ));
            }
        }
        Err(err) => set_status(err),
    }
}

pub fn open_engine_schemas_in_editor() {
    let path = default_engine_schemas_path();
    if let Err(err) = ensure_default_engine_schemas_file(&path) {
        set_status(err);
        return;
    }
    #[cfg(target_os = "windows")]
    let spawn_res = Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .no_window()
        .spawn();
    #[cfg(target_os = "macos")]
    let spawn_res = Command::new("open").arg(&path).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let spawn_res = Command::new("xdg-open").arg(&path).spawn();

    if let Err(e) = spawn_res {
        set_status(format!("Could not open {}: {e}", path.display()));
    }
}

pub fn get_live_engine_schema(schema_id: &str) -> LiveEngineSchema {
    let key = schema_id.trim();
    if let Ok(guard) = store().read() {
        if let Some(found) = guard.engines.get(key) {
            return found.clone();
        }
        if let Some((_, found)) = guard
            .engines
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
        {
            return found.clone();
        }
        if let Some(generic) = guard.engines.get("generic_custom") {
            return generic.clone();
        }
    }
    LiveEngineSchema::from_static(&SCHEMA_GENERIC_CUSTOM)
}

pub fn get_live_llama_cpp_schema() -> LlamaCppSchemaConfig {
    store()
        .read()
        .map(|g| g.llama_cpp.clone())
        .unwrap_or_default()
}

pub fn append_llama_cpp_schema_section_args<'a, F>(mut get_opt: F, out: &mut Vec<String>)
where
    F: FnMut(&str) -> Option<&'a str>,
{
    let llama = get_live_llama_cpp_schema();
    for sec in &llama.sections {
        for opt in &sec.options {
            opt.push_cli_args(get_opt(&opt.key), out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_engine_schemas_toml_round_trips_all_engines() {
        let def = EngineSchemasFile::built_in_default();
        let toml_str = def.to_pretty_toml().expect("serialize default engine_schemas.toml");
        let parsed: EngineSchemasFile =
            toml::from_str(&toml_str).expect("parse serialized engine_schemas.toml");
        assert_eq!(parsed.engines.len(), ALL_ENGINE_SCHEMAS.len());
        assert!(parsed.llama_cpp.kv_cache_types.contains(&"q8_0".to_string()));
        let ik = parsed.engines.get("ik_llama").expect("ik_llama engine");
        assert!(!ik.uses_llama_cpp_inspector);
        assert!(ik.supports_rpc);
        assert!(ik.find_option_by_flag("-no-fmoe").is_some());
        assert!(ik.find_option_by_flag("-rtr").is_some());
        assert!(ik.find_option_by_flag("-mla").is_some());

        let poly = parsed.engines.get("polystrata").expect("polystrata engine");
        assert!(!poly.presets.is_empty());
        let kv_opt = poly.find_option_by_flag("--kv").expect("polystrata --kv");
        assert!(kv_opt.options.contains(&"q8_0".to_string()));
        assert!(kv_opt.options.contains(&"q4_0".to_string()));
        assert!(kv_opt.options.contains(&"fp8".to_string()));
        assert!(!kv_opt.options.contains(&"k8v4".to_string()));
        assert_eq!(poly.find_option_by_flag("--kv-resident").unwrap().kind_norm(), "int");
        assert!(poly.find_option_by_flag("--ram-experts-mib").is_some());
        assert!(poly.find_option_by_flag("--expert-profile").is_some());
        assert!(poly.find_option_by_flag("--conversation-cache-mib").is_some());

        let rs = parsed.engines.get("rustingstrata").expect("rustingstrata engine");
        assert!(rs.find_option_by_flag("--vram-margin").is_some());
        assert!(rs.find_option_by_flag("--think").is_some());
        assert!(rs.find_option_by_flag("--kv").unwrap().options.contains(&"q2".to_string()));
        assert!(rs.find_option_by_flag("--kv").unwrap().options.contains(&"turbo4".to_string()));
        assert!(rs.find_option_by_flag("--k").unwrap().options.contains(&"turbo4".to_string()));
        assert!(rs.find_option_by_flag("--v").unwrap().options.contains(&"q4".to_string()));
        assert!(rs.find_option_by_flag("--backend").unwrap().options.contains(&"hip".to_string()));
        assert!(rs.find_option_by_flag("--fast-cpu").is_some());
        assert!(rs.find_option_by_flag("--min-p").is_some());
        assert!(rs.find_option_by_flag("--reasoning-effort").is_some());

        assert!(toml_str.contains("# ENGINE: IK_LLAMA.CPP"));
        assert!(toml_str.contains("# ENGINE: STRATA"));
        assert!(toml_str.contains("# ENGINE: BASALT"));
        assert!(toml_str.contains("# ENGINE: PROJECT MAYA"));
        assert!(toml_str.contains("# --- [STRATA (Niko1221 / QFN)]"));

        let strata = parsed.engines.get("strata").expect("strata engine");
        assert_eq!(strata.ctx_flag, "--max-context");
        assert_eq!(strata.default_check_endpoint, "/health");
        assert!(!strata.presets.is_empty());
        for flag in [
            "--config",
            "--pack",
            "--native",
            "--ple-gguf",
            "--ple-io",
            "--ple-row-cache",
            "--vision",
            "--kv",
            "--kv-resident",
            "--kv-grow",
            "--vram-reserve-mib",
            "--vram-elastic",
            "--yarn-orig-ctx",
            "--rope-freq-base",
            "--rope-freq-scale",
            "--resident-budget-gib",
            "--ram-keep-gib",
            "--resident-experts",
            "--mmap-experts",
            "--expert-cache",
            "--expert-profile-save",
            "--reasoning-effort",
            "--reasoning-budget-tokens",
            "--spec",
            "--spec-min-p",
            "--draft",
            "--draft-conf",
            "--mtp-q4",
            "--suffix-draft",
            "--adapt-swaps",
            "--adapt-async",
            "--deterministic",
            "--prompt-cache",
            "--conversation-cache-mib",
            "--conversation-cache-slots",
            "--gpu",
            "--peer-device",
            "--batch",
            "--batch-mtp",
            "--batch-groups",
            "--idle-unload",
            "--lazy",
            "--strict-model",
            "--api-key",
            "--no-api-key",
        ] {
            let opt = strata
                .find_option_by_flag(flag)
                .unwrap_or_else(|| panic!("Strata schema missing expected flag {flag}"));
            assert!(
                opt.required_probed_flag.is_none(),
                "Strata flag {flag} should not be gated on strata generate --help probing"
            );
        }
        assert_eq!(
            strata.find_option_by_flag("--spec").unwrap().kind_norm(),
            "int"
        );
        assert_eq!(
            strata.find_option_by_flag("--resident-budget-gib").unwrap().kind_norm(),
            "int"
        );

        let basalt = parsed.engines.get("basalt").expect("basalt engine");
        assert!(!basalt.presets.is_empty());
        assert_eq!(basalt.sections.len(), 4);
        assert!(basalt.find_option_by_flag("--ram-reserve-mib").is_some());
        assert!(basalt.find_option_by_flag("--prefill-cpu-share").is_some());
        assert!(basalt.find_option_by_flag("--suffix-draft").is_some());
        assert!(basalt.find_option_by_flag("--vram-elastic").is_some());
        assert!(basalt.find_option_by_flag("--idle-unload").is_some());

        let maya = parsed.engines.get("maya").expect("maya engine");
        assert_eq!(maya.ctx_flag, "--max-context");
        assert!(!maya.presets.is_empty());
        assert_eq!(maya.sections.len(), 2);
        assert!(maya.find_option_by_flag("--kv").is_some());
        assert!(maya.find_option_by_flag("--ple-io").is_some());
        assert!(maya.find_option_by_flag("--vram-reserve-later-mib").is_some());
        assert_eq!(maya.find_option_by_flag("--expert-cache").unwrap().kind_norm(), "text");
    }
}