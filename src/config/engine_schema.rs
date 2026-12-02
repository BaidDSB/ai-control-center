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

// =========================================================================
// 1. LLAMA.CPP (MAINLINE / TURBOQUANT / IK_LLAMA)
// =========================================================================

pub static SCHEMA_LLAMA_CPP: EngineSchema = EngineSchema {
    schema_id: "llama_cpp",
    display_name: "llama.cpp (Mainline / TurboQuant / ik_llama)",
    supports_rpc: true,
    uses_llama_cpp_inspector: true,
    serve_subcommand: None,
    fixed_leading_args: &[],
    port_style: EnginePortStyle::HostAndPort,
    model_flag: "-m",
    positional_model: false,
    ctx_flag: "-c",
    mmproj_flag: Some("--mmproj"),
    mtp_flag: Some("--model-draft"),
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/health",
    model_format: EngineModelFormat::Gguf,
    presets: &[],
    sections: &[],
};

// =========================================================================
// 2. POLYSTRATA (STRATA-POLY)
// =========================================================================

static POLYSTRATA_PRESETS: &[EnginePresetMacro] = &[
    EnginePresetMacro {
        id: "small_card",
        label: "Small-Card Preset (8 GB)",
        tooltip: "Applies --kv fp8 --attn-requant q5_0 --loop-bf16 --tail-skip 4 --vram-pool --vram-reserve-mib 768 for 6-8 GB GPUs.",
        reset_others: false,
        values: &[
            ("kv", "fp8"),
            ("attn_requant", "q5_0"),
            ("loop_bf16", "true"),
            ("tail_skip", "4"),
            ("vram_pool", "true"),
            ("vram_reserve_mib", "768"),
        ],
    },
    EnginePresetMacro {
        id: "no_swap_speed",
        label: "Zero-Swap Speed",
        tooltip: "Sets --expert-swaps 0 --attn-requant q5_0 --tail-skip 4 --kv fp8 to avoid PCIe swap stalls on MoE models like Inkling 2 Mini.",
        reset_others: false,
        values: &[
            ("kv", "fp8"),
            ("attn_requant", "q5_0"),
            ("expert_swaps", "0"),
            ("tail_skip", "4"),
        ],
    },
    EnginePresetMacro {
        id: "reset_defaults",
        label: "Reset Defaults",
        tooltip: "Clears all PolyStrata tuning overrides back to engine defaults.",
        reset_others: true,
        values: &[],
    },
];

static POLYSTRATA_TUNING_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "attn_requant",
        label: "Attn Requant",
        tooltip: "Requantizes attention matrices on load (`q5_0` / `q5_k`) to cut bandwidth and free VRAM for extra cached experts.",
        hint_tag: "[VRAM]",
        cli_flag: "--attn-requant",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["off", "q6_k", "q5_k", "q5_0", "q8_0"],
            default: "off",
        },
        required_probed_flag: Some("--attn-requant"),
    },
    EngineOptionSpec {
        key: "loop_bf16",
        label: "Loop BF16",
        tooltip: "Keeps Inkling looped-layer activations in BF16 for higher precision alongside small-card compression.",
        hint_tag: "[Quality]",
        cli_flag: "--loop-bf16",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--loop-bf16"),
    },
    EngineOptionSpec {
        key: "expert_swaps",
        label: "Expert Swaps",
        tooltip: "Max expert VRAM swaps per token. `-1` = engine default (64), `0` = compute misses on CPU without PCIe swap stalls.",
        hint_tag: "[Speed]",
        cli_flag: "--expert-swaps",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 256,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--expert-swaps"),
    },
    EngineOptionSpec {
        key: "tail_skip",
        label: "Tail Skip",
        tooltip: "Skips non-resident lower-ranked routed experts (e.g. `4` skips cold 5th-8th experts) for major tok/s gains.",
        hint_tag: "[Speed]",
        cli_flag: "--tail-skip",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--tail-skip"),
    },
    EngineOptionSpec {
        key: "vram_pool",
        label: "VRAM Pool",
        tooltip: "Enables PolyStrata pooled VRAM allocator for tight 6-8 GB cards.",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-pool",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--vram-pool"),
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "Headroom reserved for OS/compositor to prevent WDDM Shared GPU spillover (e.g. `768` on 8 GB Windows cards).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8192,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--vram-reserve-mib"),
    },
    EngineOptionSpec {
        key: "pcie_frac",
        label: "PCIe Fraction",
        tooltip: "Fraction of expert cache transfers allowed over PCIe (`0.00` = engine default).",
        hint_tag: "[Speed]",
        cli_flag: "--pcie-frac",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 1.0,
            step: 0.05,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: Some("--pcie-frac"),
    },
];

static POLYSTRATA_KV_SPEC_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "reasoning_effort",
        label: "Thinking Effort",
        tooltip: "Inkling 2 Mini thinking level (`default (auto)` lets PolyStrata pick 0.4 on Q3/Q4, 0.2 on Q2, or omit on other models).",
        hint_tag: "[Quality]",
        cli_flag: "--reasoning-effort",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &[
                "default (auto)",
                "none (0)",
                "minimal (0.1)",
                "low (0.2)",
                "medium (0.4)",
                "medium-high (0.7)",
                "high (0.9)",
                "xhigh (0.99)",
            ],
            default: "default (auto)",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "loopcd_hidden",
        label: "LoopCD-Hidden",
        tooltip: "Optional LoopCD-Hidden extrapolation at loop exit (`0.00` = off; e.g. `0.20` on UD-Q2_K_XL or low thinking effort).",
        hint_tag: "[Quality]",
        cli_flag: "--loopcd-hidden",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 1.0,
            step: 0.05,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "kv",
        label: "KV Cache Type",
        tooltip: "KV cache precision (`fp8` / `q8_0` saves ~50% KV VRAM at 128k-256k context).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "fp8", "q8_0", "q4_0", "k8v4", "int8", "int8k", "fp16"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "kv_resident",
        label: "KV Resident",
        tooltip: "Pins KV cache permanently in GPU VRAM instead of streaming.",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-resident",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--kv-resident"),
    },
    EngineOptionSpec {
        key: "kv_grow",
        label: "KV Grow",
        tooltip: "Allocates KV cache dynamically as context grows instead of up-front.",
        hint_tag: "[RAM]",
        cli_flag: "--kv-grow",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--kv-grow"),
    },
    EngineOptionSpec {
        key: "window",
        label: "Spec Window",
        tooltip: "Draft / lookup speculation window (`0` = default, `1-4` for DSpark / speculative drafting).",
        hint_tag: "[Speed]",
        cli_flag: "--window",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--window"),
    },
    EngineOptionSpec {
        key: "no_draft",
        label: "No Draft",
        tooltip: "Explicitly disables speculative drafting even if a drafter is detected.",
        hint_tag: "[Speed]",
        cli_flag: "--no-draft",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--no-draft"),
    },
    EngineOptionSpec {
        key: "lookup",
        label: "Prompt Lookup",
        tooltip: "Enables n-gram prompt lookup drafting (zero extra VRAM).",
        hint_tag: "[Speed]",
        cli_flag: "--lookup",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--lookup"),
    },
];

static POLYSTRATA_MGPU_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "gpus",
        label: "Local GPUs",
        tooltip: "Comma-separated local GPU indices inside the same PC (e.g. `0,1`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpus",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "0,1",
            default: "",
        },
        required_probed_flag: Some("--gpus"),
    },
    EngineOptionSpec {
        key: "gpu_roles",
        label: "GPU Roles",
        tooltip: "Assign main/helper roles across local GPUs (e.g. `1=main,0=helper`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu-roles",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "1=main,0=helper",
            default: "",
        },
        required_probed_flag: Some("--gpu-roles"),
    },
    EngineOptionSpec {
        key: "remote_expert_opt",
        label: "Helper-GPU Expert Opt",
        tooltip: "Optimizes expert caching across a local secondary helper GPU over PCIe/NVLink.",
        hint_tag: "[Speed]",
        cli_flag: "--remote-expert-opt",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--remote-expert-opt"),
    },
];

static POLYSTRATA_SECTIONS: &[EngineSectionSpec] = &[
    EngineSectionSpec {
        title: "PolyStrata Expert Cache & Speed Tuning",
        default_open: true,
        options: POLYSTRATA_TUNING_OPTS,
    },
    EngineSectionSpec {
        title: "Context, KV Cache & Speculative",
        default_open: true,
        options: POLYSTRATA_KV_SPEC_OPTS,
    },
    EngineSectionSpec {
        title: "Local Multi-GPU (Same PC)",
        default_open: false,
        options: POLYSTRATA_MGPU_OPTS,
    },
];

pub static SCHEMA_POLYSTRATA: EngineSchema = EngineSchema {
    schema_id: "polystrata",
    display_name: "PolyStrata (strata-poly)",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: None,
    fixed_leading_args: &["--engine", "strata-poly"],
    port_style: EnginePortStyle::PortOnly,
    model_flag: "--model",
    positional_model: false,
    ctx_flag: "--max-context",
    mmproj_flag: None,
    mtp_flag: Some("--draft-model"),
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/v1/models",
    model_format: EngineModelFormat::JsonOrGguf,
    presets: POLYSTRATA_PRESETS,
    sections: POLYSTRATA_SECTIONS,
};

// =========================================================================
// 3. RUSTINGSTRATA
// =========================================================================

static RUSTINGSTRATA_HW_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "gpu",
        label: "Enable GPU (--gpu)",
        tooltip: "Enables GPU acceleration for attention & cached experts.",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: true },
        required_probed_flag: Some("--gpu"),
    },
    EngineOptionSpec {
        key: "backend",
        label: "Backend",
        tooltip: "Selects GPU compute backend (`auto`, `cuda`, `vulkan`, `hip`).",
        hint_tag: "[Speed]",
        cli_flag: "--backend",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["auto", "cuda", "vulkan", "hip"],
            default: "auto",
        },
        required_probed_flag: Some("--backend"),
    },
    EngineOptionSpec {
        key: "device",
        label: "GPU Device",
        tooltip: "Optional GPU device index (e.g. `0`). Leave blank for default.",
        hint_tag: "[VRAM]",
        cli_flag: "--device",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "0",
            default: "",
        },
        required_probed_flag: Some("--device"),
    },
    EngineOptionSpec {
        key: "vram_margin",
        label: "VRAM Margin (MiB)",
        tooltip: "Safety VRAM headroom left free on GPU (`0` = engine default).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-margin",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 4096,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--vram-margin"),
    },
    EngineOptionSpec {
        key: "cache_ram",
        label: "Cache RAM (MiB)",
        tooltip: "Host RAM budget for expert/prompt caching (`-1` = default, `0` = off).",
        hint_tag: "[RAM]",
        cli_flag: "--cache-ram",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 32768,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--cache-ram"),
    },
    EngineOptionSpec {
        key: "chunk",
        label: "Prefill Chunk",
        tooltip: "Prompt prefill chunk size (`0` = engine default). Lower values cut peak scratch VRAM.",
        hint_tag: "[VRAM]",
        cli_flag: "--chunk",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 4096,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--chunk"),
    },
];

static RUSTINGSTRATA_KV_SPEC_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "kv",
        label: "KV Precision",
        tooltip: "KV cache format (`f16`, `q8`, `q4`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "f16", "q8", "q4"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "mtp",
        label: "MTP Mode",
        tooltip: "Controls baked-in/external MTP drafting (`0` = off, `1` = on).",
        hint_tag: "[Speed]",
        cli_flag: "--mtp",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "0", "1"],
            default: "default",
        },
        required_probed_flag: Some("--mtp"),
    },
    EngineOptionSpec {
        key: "spec_type",
        label: "Speculative Type",
        tooltip: "Prompt/text speculative strategy (`suffix`, `ngram-simple`, `ngram-mod`, `ngram-cache`).",
        hint_tag: "[Speed]",
        cli_flag: "--spec-type",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["off", "suffix", "ngram-simple", "ngram-mod", "ngram-cache"],
            default: "off",
        },
        required_probed_flag: Some("--spec-type"),
    },
    EngineOptionSpec {
        key: "threads",
        label: "CPU Threads",
        tooltip: "CPU thread count for offloaded experts (`0` = auto).",
        hint_tag: "[Speed]",
        cli_flag: "--threads",
        aliases: &["-t"],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 64,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--threads"),
    },
    EngineOptionSpec {
        key: "auto_unload",
        label: "Auto Unload (s)",
        tooltip: "Automatically unloads model after N idle seconds (`0` = disabled).",
        hint_tag: "[VRAM]",
        cli_flag: "--auto-unload",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 3600,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--auto-unload"),
    },
];

static RUSTINGSTRATA_SECTIONS: &[EngineSectionSpec] = &[
    EngineSectionSpec {
        title: "RustingStrata Hardware & Memory",
        default_open: true,
        options: RUSTINGSTRATA_HW_OPTS,
    },
    EngineSectionSpec {
        title: "KV Cache, Speculative & Serving",
        default_open: true,
        options: RUSTINGSTRATA_KV_SPEC_OPTS,
    },
];

pub static SCHEMA_RUSTINGSTRATA: EngineSchema = EngineSchema {
    schema_id: "rustingstrata",
    display_name: "RustingStrata",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: Some("serve"),
    fixed_leading_args: &[],
    port_style: EnginePortStyle::CombinedAddr,
    model_flag: "--model",
    positional_model: false,
    ctx_flag: "--ctx",
    mmproj_flag: Some("--mmproj"),
    mtp_flag: Some("--mtp-model"),
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/health",
    model_format: EngineModelFormat::Gguf,
    presets: &[],
    sections: RUSTINGSTRATA_SECTIONS,
};

// =========================================================================
// 4. STRATA (NIKO1221)
// =========================================================================

static STRATA_MEM_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "config",
        label: "Config JSON",
        tooltip: "Optional Strata JSON config file path (`--config`).",
        hint_tag: "[RAM]",
        cli_flag: "--config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "strata-config.json",
            default: "",
        },
        required_probed_flag: Some("--config"),
    },
    EngineOptionSpec {
        key: "kv",
        label: "KV Cache Type",
        tooltip: "KV cache precision (`int8`, `fp8`, `fp16`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "int8", "fp8", "fp16"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "vram_elastic",
        label: "VRAM Elastic",
        tooltip: "Dynamically adjusts resident expert count to fit available VRAM.",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-elastic",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--vram-elastic"),
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "Free VRAM reserve kept for OS/display (`0` = default).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8192,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--vram-reserve-mib"),
    },
    EngineOptionSpec {
        key: "kv_streaming",
        label: "KV Streaming",
        tooltip: "Streams KV cache across host RAM for ultra-long contexts on small GPUs.",
        hint_tag: "[RAM]",
        cli_flag: "--kv-streaming",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--kv-streaming"),
    },
    EngineOptionSpec {
        key: "kv_resident",
        label: "KV Resident",
        tooltip: "Keeps KV cache resident in GPU VRAM.",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-resident",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--kv-resident"),
    },
    EngineOptionSpec {
        key: "kv_grow",
        label: "KV Grow",
        tooltip: "Grows KV allocation lazily instead of reserving max context upfront.",
        hint_tag: "[RAM]",
        cli_flag: "--kv-grow",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--kv-grow"),
    },
    EngineOptionSpec {
        key: "resident_experts",
        label: "Resident Experts",
        tooltip: "Number of hot experts pinned in GPU VRAM (`0` = auto).",
        hint_tag: "[VRAM]",
        cli_flag: "--resident-experts",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 512,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--resident-experts"),
    },
    EngineOptionSpec {
        key: "pcie_frac",
        label: "PCIe Fraction",
        tooltip: "PCIe expert transfer fraction (`0.00` = default).",
        hint_tag: "[Speed]",
        cli_flag: "--pcie-frac",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 1.0,
            step: 0.05,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: Some("--pcie-frac"),
    },
];

static STRATA_EXTRA_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "mtp",
        label: "Enable MTP",
        tooltip: "Enables Multi-Token Prediction drafting (e.g. for QFN / Qwen MoE).",
        hint_tag: "[Speed]",
        cli_flag: "--mtp",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--mtp"),
    },
    EngineOptionSpec {
        key: "spec",
        label: "Speculative",
        tooltip: "Enables speculative decoding when supported by the loaded model.",
        hint_tag: "[Speed]",
        cli_flag: "--spec",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--spec"),
    },
    EngineOptionSpec {
        key: "vision",
        label: "Vision",
        tooltip: "Enables multimodal vision projector handling.",
        hint_tag: "[VRAM]",
        cli_flag: "--vision",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--vision"),
    },
    EngineOptionSpec {
        key: "gpu_roles",
        label: "GPU Roles",
        tooltip: "Same-PC multi-GPU roles (e.g. `0=main,1=helper`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu-roles",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "0=main,1=helper",
            default: "",
        },
        required_probed_flag: Some("--gpu-roles"),
    },
];

static STRATA_SECTIONS: &[EngineSectionSpec] = &[
    EngineSectionSpec {
        title: "Strata Memory, KV & Expert Tiering",
        default_open: true,
        options: STRATA_MEM_OPTS,
    },
    EngineSectionSpec {
        title: "Speculative, Vision & Multi-GPU",
        default_open: false,
        options: STRATA_EXTRA_OPTS,
    },
];

pub static SCHEMA_STRATA: EngineSchema = EngineSchema {
    schema_id: "strata",
    display_name: "Strata (Niko1221)",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: None,
    fixed_leading_args: &["--engine", "strata"],
    port_style: EnginePortStyle::PortOnly,
    model_flag: "--model",
    positional_model: false,
    ctx_flag: "--context",
    mmproj_flag: None,
    mtp_flag: None,
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/v1/models",
    model_format: EngineModelFormat::JsonOrGguf,
    presets: &[],
    sections: STRATA_SECTIONS,
};

// =========================================================================
// 5. BASALT (BLACKWELL SM_120)
// =========================================================================

static BASALT_MEM_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "config",
        label: "Config JSON",
        tooltip: "Optional `basalt_config.json` path (`--config`).",
        hint_tag: "[RAM]",
        cli_flag: "--config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "basalt_config.json",
            default: "",
        },
        required_probed_flag: Some("--config"),
    },
    EngineOptionSpec {
        key: "kv",
        label: "KV Cache Type",
        tooltip: "KV cache precision (`fp16`, `int8`, `q4_0`, `fp8`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "fp16", "int8", "q4_0", "fp8"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "Headroom kept free in VRAM (`0` = default).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16384,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--vram-reserve-mib"),
    },
    EngineOptionSpec {
        key: "resident_experts",
        label: "Resident Experts",
        tooltip: "Experts pinned in VRAM (`0` = auto).",
        hint_tag: "[VRAM]",
        cli_flag: "--resident-experts",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 512,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--resident-experts"),
    },
];

static BASALT_SERVE_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "gpu",
        label: "GPU Index",
        tooltip: "Blackwell GPU index or comma list (e.g. `0` or `0,1`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "0",
            default: "",
        },
        required_probed_flag: Some("--gpu"),
    },
    EngineOptionSpec {
        key: "gpu_mode",
        label: "GPU Mode",
        tooltip: "Multi-GPU mode inside one host (`peer` or `split`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu-mode",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "peer", "split"],
            default: "default",
        },
        required_probed_flag: Some("--gpu-mode"),
    },
    EngineOptionSpec {
        key: "vision",
        label: "Vision Mode",
        tooltip: "Vision encoder placement (`off`, `dynamic`, `cpu`).",
        hint_tag: "[VRAM]",
        cli_flag: "--vision",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "off", "dynamic", "cpu"],
            default: "default",
        },
        required_probed_flag: Some("--vision"),
    },
    EngineOptionSpec {
        key: "relaxed_drafting",
        label: "Relaxed Drafting",
        tooltip: "Relaxes speculative draft acceptance threshold for faster throughput.",
        hint_tag: "[Speed]",
        cli_flag: "--relaxed-drafting",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--relaxed-drafting"),
    },
    EngineOptionSpec {
        key: "idle_sleep",
        label: "Idle Sleep (s)",
        tooltip: "Releases idle GPU buffers after N seconds (`0` = disabled).",
        hint_tag: "[VRAM]",
        cli_flag: "--idle-sleep",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 3600,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--idle-sleep"),
    },
];

static BASALT_SECTIONS: &[EngineSectionSpec] = &[
    EngineSectionSpec {
        title: "Basalt Pack, KV & Experts (Blackwell)",
        default_open: true,
        options: BASALT_MEM_OPTS,
    },
    EngineSectionSpec {
        title: "GPU, Vision & Serving",
        default_open: true,
        options: BASALT_SERVE_OPTS,
    },
];

pub static SCHEMA_BASALT: EngineSchema = EngineSchema {
    schema_id: "basalt",
    display_name: "Basalt (Blackwell sm_120)",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: Some("serve"),
    fixed_leading_args: &[],
    port_style: EnginePortStyle::PortOnly,
    model_flag: "",
    positional_model: true,
    ctx_flag: "--max-context",
    mmproj_flag: None,
    mtp_flag: None,
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/health",
    model_format: EngineModelFormat::Basalt,
    presets: &[],
    sections: BASALT_SECTIONS,
};

// =========================================================================
// 6. PROJECT MAYA (MAYA / MAYA-IK2)
// =========================================================================

static MAYA_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "config",
        label: "Maya Config JSON",
        tooltip: "Path to Maya profile JSON (e.g. `ik2-mini-8gb.json` or `maya-*.json`).",
        hint_tag: "[RAM]",
        cli_flag: "--config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "ik2-mini-8gb.json",
            default: "",
        },
        required_probed_flag: Some("--config"),
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "Headroom reserved for OS/display (`0` = config default).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8192,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--vram-reserve-mib"),
    },
    EngineOptionSpec {
        key: "expert_cache",
        label: "Expert Cache (MiB)",
        tooltip: "Override GPU expert cache budget in MiB (`0` = auto).",
        hint_tag: "[VRAM]",
        cli_flag: "--expert-cache",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 32768,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--expert-cache"),
    },
    EngineOptionSpec {
        key: "api_key",
        label: "API Key",
        tooltip: "Optional OpenAI/Anthropic API key passed via `--api-key`.",
        hint_tag: "[RAM]",
        cli_flag: "--api-key",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "",
            default: "",
        },
        required_probed_flag: Some("--api-key"),
    },
];

static MAYA_SECTIONS: &[EngineSectionSpec] = &[EngineSectionSpec {
    title: "Project Maya Config & Expert Tiering",
    default_open: true,
    options: MAYA_OPTS,
}];

pub static SCHEMA_MAYA: EngineSchema = EngineSchema {
    schema_id: "maya",
    display_name: "Project Maya (maya / maya-ik2)",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: None,
    fixed_leading_args: &[],
    port_style: EnginePortStyle::HostAndPort,
    model_flag: "--model",
    positional_model: false,
    ctx_flag: "",
    mmproj_flag: None,
    mtp_flag: None,
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/v1/models",
    model_format: EngineModelFormat::JsonOrGguf,
    presets: &[],
    sections: MAYA_SECTIONS,
};

// =========================================================================
// 7. GENERIC / CUSTOM CLI
// =========================================================================

pub static SCHEMA_GENERIC_CUSTOM: EngineSchema = EngineSchema {
    schema_id: "generic_custom",
    display_name: "Generic / Custom CLI",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: Some("serve"),
    fixed_leading_args: &[],
    port_style: EnginePortStyle::CombinedAddr,
    model_flag: "--model",
    positional_model: false,
    ctx_flag: "--ctx",
    mmproj_flag: Some("--mmproj"),
    mtp_flag: Some("--model-draft"),
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "",
    model_format: EngineModelFormat::Any,
    presets: &[],
    sections: &[],
};

pub static ALL_ENGINE_SCHEMAS: &[&EngineSchema] = &[
    &SCHEMA_LLAMA_CPP,
    &SCHEMA_POLYSTRATA,
    &SCHEMA_RUSTINGSTRATA,
    &SCHEMA_STRATA,
    &SCHEMA_BASALT,
    &SCHEMA_MAYA,
    &SCHEMA_GENERIC_CUSTOM,
];

pub fn get_engine_schema(schema_id: &str) -> &'static EngineSchema {
    let key = schema_id.trim();
    ALL_ENGINE_SCHEMAS
        .iter()
        .copied()
        .find(|s| s.schema_id.eq_ignore_ascii_case(key))
        .unwrap_or(&SCHEMA_GENERIC_CUSTOM)
}
