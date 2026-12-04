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
// 4. STRATA (NIKO1221/STRATA — VERIFIED v0.1.73 + SERVER.PY FULL COVERAGE)
// =========================================================================

static STRATA_PRESETS: &[EnginePresetMacro] = &[
    EnginePresetMacro {
        id: "qfn_32gb_8gb",
        label: "32 GB RAM / 8 GB VRAM (QFN)",
        tooltip: "Unlocks GPU expert slots + 15 GiB RAM resident tier on 8 GB cards: --draft off --vram-reserve-mib 600 --kv q4_0 --kv-resident 20480 --resident-budget-gib 15 --conversation-cache-mib 512 --reasoning-effort medium --lookup-max-t 0 --expert-cache auto --prefill auto --ple-io direct.",
        reset_others: false,
        values: &[
            ("draft", "off"),
            ("reasoning_effort", "medium"),
            ("kv", "q4_0"),
            ("kv_resident", "20480"),
            ("vram_reserve_mib", "600"),
            ("resident_budget_gib", "15"),
            ("conversation_cache_mib", "512"),
            ("lookup_max_t", "0"),
            ("expert_cache", "auto"),
            ("prefill", "auto"),
            ("ple_io", "direct"),
        ],
    },
    EnginePresetMacro {
        id: "small_card_8_12gb",
        label: "8-12 GB Card (Int8 + KV Stream)",
        tooltip: "Applies --kv int8 --kv-resident 32768 --vram-reserve-mib 1024 --expert-cache auto --prefill auto.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("kv_resident", "32768"),
            ("vram_reserve_mib", "1024"),
            ("expert_cache", "auto"),
            ("prefill", "auto"),
        ],
    },
    EnginePresetMacro {
        id: "long_ctx_grow",
        label: "Long Context (k8v4 + KV Grow)",
        tooltip: "Applies --kv k8v4 --kv-grow --vram-reserve-mib 1024 --expert-cache auto --prefill auto for 128K-256K sessions.",
        reset_others: false,
        values: &[
            ("kv", "k8v4"),
            ("kv_grow", "true"),
            ("vram_reserve_mib", "1024"),
            ("expert_cache", "auto"),
            ("prefill", "auto"),
        ],
    },
    EnginePresetMacro {
        id: "reset_defaults",
        label: "Reset Defaults",
        tooltip: "Clear all Strata tuning overrides back to engine defaults.",
        reset_others: true,
        values: &[],
    },
];

static STRATA_PACK_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "config",
        label: "Strata Config JSON",
        tooltip: "Optional raw `strata-<model>.json` passthrough path for `server.py --config` (leave blank to let AI Control Center generate it from these switches).",
        hint_tag: "[RAM]",
        cli_flag: "--config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional strata-*.json",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pack",
        label: "Native Pack Folder",
        tooltip: "Override path to a Strata native pack directory (auto-detected from `Strata-data\\packs\\` when blank).",
        hint_tag: "[RAM]",
        cli_flag: "--pack",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto-detected pack dir",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "native",
        label: "Native Shard-1 GGUF",
        tooltip: "Override Shard-1 `.gguf` path (`...-00001-of-00003.gguf`); auto-filled from Model File when blank.",
        hint_tag: "[RAM]",
        cli_flag: "--native",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto from Model File",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "ple_gguf",
        label: "PLE / Engram GGUF",
        tooltip: "Optional explicit PLE n-gram table GGUF path (auto-detected from multi-shard `--native` set when blank).",
        hint_tag: "[RAM]",
        cli_flag: "--ple-gguf",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto from shards",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "ple_io",
        label: "PLE / N-gram Table I/O",
        tooltip: "How the PLE/engram table is read: `direct` (NVMe unbuffered, 0 RAM), `mmap` (OS page cache), or `ram` (locked in RAM).",
        hint_tag: "[RAM]",
        cli_flag: "--ple-io",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "direct", "mmap", "ram"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "ple_row_cache",
        label: "PLE Row Cache Entries",
        tooltip: "Bounded cache of fetched PLE rows, 90 B each (`-1` = default 1048576, `0` = off).",
        hint_tag: "[RAM]",
        cli_flag: "--ple-row-cache",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 4194304,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "ple_inflight",
        label: "PLE Inflight SSD Reads",
        tooltip: "Maximum outstanding async SSD reads for PLE lookups (`0` = default 256).",
        hint_tag: "[Speed]",
        cli_flag: "--ple-inflight",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 2048,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "no_ple",
        label: "Disable PLE Layer",
        tooltip: "Diagnostic ablation that disables the PLE/engram table (`--no-ple`). Leave OFF for normal runs.",
        hint_tag: "[Quality]",
        cli_flag: "--no-ple",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "embd_gguf",
        label: "BF16 Embedding GGUF",
        tooltip: "Optional separate BF16 token embedding GGUF (`--embd-gguf`, mapped host memory, 0 VRAM).",
        hint_tag: "[Quality]",
        cli_flag: "--embd-gguf",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional embd-bf16.gguf",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "vision",
        label: "Enable Vision Input",
        tooltip: "Enable multimodal image input via `strata-vision` (`--vision`).",
        hint_tag: "[VRAM]",
        cli_flag: "--vision",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
];

static STRATA_MEM_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "kv",
        label: "KV Cache Format",
        tooltip: "KV cache precision: `int8` (recommended), `k8v4` (INT8 K + Q4 V, 23% smaller), `q4_0` (smallest), `fp16`, or `fp8`.",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "int8", "k8v4", "q4_0", "fp16", "fp8"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "kv_resident",
        label: "KV Resident Cells (Stream)",
        tooltip: "KV streaming: keep N cells in VRAM (min `20480`) and full KV in pinned RAM; freed VRAM boosts expert cache (`0` = all in VRAM).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-resident",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 262144,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "kv_grow",
        label: "Elastic KV Grow",
        tooltip: "Allocate KV VRAM lazily as context grows so unused KV space boosts the GPU expert cache (`--kv-grow`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-grow",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "Free VRAM headroom kept for OS/display (try `1024`-`1500` on a display GPU if screen stutters; `0` = engine default).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16384,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "vram_elastic",
        label: "VRAM Elastic Segments",
        tooltip: "Allocate expert cache in reclaimable segments so `/v1/vram` can return VRAM to other apps between requests (`--vram-elastic`).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-elastic",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "rope_scaling",
        label: "RoPE Scaling",
        tooltip: "Extend context past trained window: `none`, `yarn` (recommended for >256K), or `linear`.",
        hint_tag: "[Quality]",
        cli_flag: "--rope-scaling",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "none", "yarn", "linear"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "rope_scale",
        label: "RoPE Scale Factor",
        tooltip: "Multiplier for linear/YaRN extension (e.g. `2.0` doubles 262K to 524K; `0.00` = omit).",
        hint_tag: "[Quality]",
        cli_flag: "--rope-scale",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 8.0,
            step: 0.25,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "yarn_orig_ctx",
        label: "YaRN Original Context",
        tooltip: "Trained base context anchor for YaRN scaling (e.g. `262144` for QFN; `0` = model default).",
        hint_tag: "[Quality]",
        cli_flag: "--yarn-orig-ctx",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 262144,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "rope_freq_base",
        label: "RoPE Freq Base",
        tooltip: "Raw ggml RoPE frequency base override (blank = model default, e.g. `10000000`).",
        hint_tag: "[Quality]",
        cli_flag: "--rope-freq-base",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 10000000",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "rope_freq_scale",
        label: "RoPE Freq Scale",
        tooltip: "Raw ggml RoPE angle shrink override (blank = `1/--rope-scale`).",
        hint_tag: "[Quality]",
        cli_flag: "--rope-freq-scale",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 0.5",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "yarn_ext_factor",
        label: "YaRN Ext Factor",
        tooltip: "Optional YaRN `--yarn-ext-factor` override (default `-1` = auto).",
        hint_tag: "[Quality]",
        cli_flag: "--yarn-ext-factor",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto (-1)",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "yarn_attn_factor",
        label: "YaRN Attn Factor",
        tooltip: "Optional YaRN `--yarn-attn-factor` override (default `1`).",
        hint_tag: "[Quality]",
        cli_flag: "--yarn-attn-factor",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "default (1)",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "yarn_beta_fast",
        label: "YaRN Beta Fast",
        tooltip: "Optional YaRN `--yarn-beta-fast` override (default `32`).",
        hint_tag: "[Quality]",
        cli_flag: "--yarn-beta-fast",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "default (32)",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "yarn_beta_slow",
        label: "YaRN Beta Slow",
        tooltip: "Optional YaRN `--yarn-beta-slow` override (default `1`).",
        hint_tag: "[Quality]",
        cli_flag: "--yarn-beta-slow",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "default (1)",
            default: "",
        },
        required_probed_flag: None,
    },
];

static STRATA_TIER_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "resident_budget_gib",
        label: "RAM Resident Budget (GiB)",
        tooltip: "Max system RAM (GiB) pinned for hot experts before streaming cold experts from SSD (e.g. `15` on 32 GB RAM; `0` = auto).",
        hint_tag: "[RAM]",
        cli_flag: "--resident-budget-gib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 512,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "ram_keep_gib",
        label: "RAM Keep Free (GiB)",
        tooltip: "System RAM (GiB) left free for Windows and other apps (`--ram-keep-gib`; `0` = default headroom).",
        hint_tag: "[RAM]",
        cli_flag: "--ram-keep-gib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 256,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "memory_limit_mib",
        label: "Memory Limit Cap (MiB)",
        tooltip: "Hard total RAM ceiling in MiB used by parking/session guards (`--memory-limit-mib`; `0` = none).",
        hint_tag: "[RAM]",
        cli_flag: "--memory-limit-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 524288,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "expert_cache",
        label: "GPU Expert Cache",
        tooltip: "VRAM expert cache size (`auto`, slot count like `2048`, or blank for default `auto`).",
        hint_tag: "[VRAM]",
        cli_flag: "--expert-cache",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto or slot count",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "expert_cache_per_layer",
        label: "Per-Layer Expert Slots",
        tooltip: "Give each transformer layer its own dedicated expert cache slots (`--expert-cache-per-layer`).",
        hint_tag: "[Speed]",
        cli_flag: "--expert-cache-per-layer",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "resident_experts",
        label: "Low-RAM Resident Mode",
        tooltip: "Low-RAM PC resident mode: `--mmap-experts` + `--resident-cpu-experts` with page-locking when possible (`--resident-experts`).",
        hint_tag: "[RAM]",
        cli_flag: "--resident-experts",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "resident_cpu_experts",
        label: "Resident CPU Experts",
        tooltip: "With mmap and a static profile, keep non-GPU experts resident in ordinary RAM (`--resident-cpu-experts`).",
        hint_tag: "[RAM]",
        cli_flag: "--resident-cpu-experts",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mmap_experts",
        label: "Mmap Cold Experts",
        tooltip: "Opt out of the resident arena and stream cold experts via OS memory mapping (`--mmap-experts`).",
        hint_tag: "[RAM]",
        cli_flag: "--mmap-experts",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "prefill",
        label: "Prefill Chunk Mode",
        tooltip: "Batched prompt chunk sizing: `auto` (up to 8192), `auto:16384`, `auto:32768`, or fixed token count.",
        hint_tag: "[Speed]",
        cli_flag: "--prefill",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &[
                "default",
                "auto",
                "auto:16384",
                "auto:32768",
                "512",
                "1024",
                "2048",
                "4096",
                "8192",
            ],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "prefill_head_alias",
        label: "Prefill Head Alias",
        tooltip: "Temporarily unload the output head during fresh prompt prefill to free VRAM buffers (`--prefill-head-alias`).",
        hint_tag: "[VRAM]",
        cli_flag: "--prefill-head-alias",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "short_read",
        label: "Short Read Threshold",
        tooltip: "Read up to N fresh tokens through decode windows instead of batched prefill (`-1` = default 64, `0` = off).",
        hint_tag: "[Speed]",
        cli_flag: "--short-read",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 512,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pcie_frac",
        label: "PCIe Compute Fraction",
        tooltip: "Share of uncached expert work streamed over PCIe vs CPU (`0.00` = auto/default).",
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
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pool_workers",
        label: "CPU Pool Workers",
        tooltip: "CPU threads computing RAM-tier experts (`0` = auto physical cores minus host thread).",
        hint_tag: "[Speed]",
        cli_flag: "--pool-workers",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 64,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pool_tasks",
        label: "CPU Pool Tasks",
        tooltip: "Batched CPU expert tasks per GU/Down phase (`0` = default 3 per thread).",
        hint_tag: "[Speed]",
        cli_flag: "--pool-tasks",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 4096,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pool_affinity",
        label: "CPU Pool Affinity",
        tooltip: "Worker CPU affinity mode: `all`, `auto`, `p-cores`, or `measure` (hybrid CPUs).",
        hint_tag: "[Speed]",
        cli_flag: "--pool-affinity",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "all", "auto", "p-cores", "measure"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "host_core",
        label: "Host Thread Core",
        tooltip: "Pin host thread to `first`, `last`, or `sibling` (SMT sibling to avoid Windows GPU IRQ stalls).",
        hint_tag: "[Speed]",
        cli_flag: "--host-core",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "first", "last", "sibling"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pool_cores",
        label: "Pin Worker Core List",
        tooltip: "Explicit logical CPU list for pool workers (e.g. `0,2,4,6` or `2-10:2`).",
        hint_tag: "[Speed]",
        cli_flag: "--pool-cores",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 0,2,4,6",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "aux_cpus",
        label: "Aux Thread CPUs",
        tooltip: "Where background/driver/adaptive helper threads run (`off`, `auto`, or CPU list).",
        hint_tag: "[Speed]",
        cli_flag: "--aux-cpus",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "off, auto, or list",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "expert_profile",
        label: "Expert Profile File",
        tooltip: "Path to `expert-profile.bin` to pre-rank hot VRAM experts at startup (auto-filled when blank).",
        hint_tag: "[Speed]",
        cli_flag: "--expert-profile",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto expert-profile.bin",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "expert_profile_save",
        label: "Save Learned Profile",
        tooltip: "Persist the runtime adaptive expert heat map across restarts (`--expert-profile-save`).",
        hint_tag: "[Speed]",
        cli_flag: "--expert-profile-save",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "learned-profile.bin",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "expert_profile_save_every",
        label: "Profile Save Interval (min)",
        tooltip: "Minutes between periodic saves of the learned profile (`-1` = default 10 min, `0` = on QUIT only).",
        hint_tag: "[Speed]",
        cli_flag: "--expert-profile-save-every",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 1440,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "dump_routing",
        label: "Dump Routing Trace",
        tooltip: "Optional output path (`trace.bin`) to record expert routing traces for custom `make_profile.py` builds.",
        hint_tag: "[Speed]",
        cli_flag: "--dump-routing",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "trace.bin",
            default: "",
        },
        required_probed_flag: None,
    },
];

static STRATA_DRAFT_ADAPT_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "reasoning_effort",
        label: "Reasoning / Thinking Effort",
        tooltip: "Default thinking level written to Strata JSON (`none` = no thinking, `low`, `medium`, `high`; clients can still override per request). Default if omitted is `high`.",
        hint_tag: "[Quality]",
        cli_flag: "--reasoning-effort",
        aliases: &["--thinking"],
        kind: EngineOptionKind::Select {
            options: &["default", "none", "low", "medium", "high"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "reasoning_budget_tokens",
        label: "Reasoning Token Budget",
        tooltip: "Optional hard cap on thinking tokens written to Strata JSON (`reasoning_budget_tokens`; `0` = no hard cap).",
        hint_tag: "[Speed]",
        cli_flag: "--reasoning-budget-tokens",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 65536,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "spec",
        label: "Speculative Window",
        tooltip: "MTP/speculative verify window size: tokens proposed per check (setup writes `4`; `0` = omit/default).",
        hint_tag: "[Speed]",
        cli_flag: "--spec",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "spec_min_p",
        label: "Speculative Min-P",
        tooltip: "Draft confidence needed to extend a verify window (setup writes `0.50`; `0.00` = default).",
        hint_tag: "[Speed]",
        cli_flag: "--spec-min-p",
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
        key: "draft",
        label: "Drafter Engine",
        tooltip: "Speculative draft source: `off` (frees ~1.18 GiB VRAM for GPU expert cache + RAM tier on 8 GB cards), `mtp`, `dflash2`, or `auto`.",
        hint_tag: "[VRAM]",
        cli_flag: "--draft",
        aliases: &["--drafter"],
        kind: EngineOptionKind::Select {
            options: &["default", "off", "mtp", "dflash2", "auto"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "draft_model",
        label: "DFlash2 Pack Path",
        tooltip: "Path to DFlash2 drafter pack directory when `--draft dflash2` or `auto` is enabled (`--draft-model`).",
        hint_tag: "[Speed]",
        cli_flag: "--draft-model",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "path to dflash2 pack",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "draft_fallback",
        label: "Draft Fallback",
        tooltip: "With `--draft dflash2`: `none` (0.9 GiB VRAM freed for experts) or `mtp` (keep MTP loaded as fallback).",
        hint_tag: "[VRAM]",
        cli_flag: "--draft-fallback",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "none", "mtp"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "draft_conf",
        label: "DFlash2 Confidence",
        tooltip: "Selector probability threshold for DFlash2 verify window (`0.00` = fall back to `--spec-min-p`).",
        hint_tag: "[Speed]",
        cli_flag: "--draft-conf",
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
        key: "draft_cap",
        label: "DFlash2 Window Cap",
        tooltip: "Widest verify window with `--draft dflash2` (`0` = card default).",
        hint_tag: "[Speed]",
        cli_flag: "--draft-cap",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mtp",
        label: "MTP Drafter Path",
        tooltip: "Path to MTP weights directory (e.g. `rt` or `/path/to/mtp/rt`).",
        hint_tag: "[Speed]",
        cli_flag: "--mtp",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "rt or /path/to/mtp/rt",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mtp_max_t",
        label: "MTP Max Tokens",
        tooltip: "Cap MTP verify windows at M tokens (`0` = use `--spec`; longer windows come from suffix lookup).",
        hint_tag: "[Speed]",
        cli_flag: "--mtp-max-t",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mtp_q4",
        label: "MTP 4-Bit Quant",
        tooltip: "Keep MTP projections and/or draft head as 4-bit copies to save VRAM (`all`, `proj`, or `head`).",
        hint_tag: "[VRAM]",
        cli_flag: "--mtp-q4",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "all", "proj", "head"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mtp_draft_vocab",
        label: "MTP Draft Vocab File",
        tooltip: "Token subset file for the draft head (`draft_vocab.bin`) to trim VRAM on 8 GB cards.",
        hint_tag: "[VRAM]",
        cli_flag: "--mtp-draft-vocab",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "draft_vocab.bin",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mtp_hnorm",
        label: "MTP Hidden Norm",
        tooltip: "Draft layer hidden-input norm: `pooled` (default) or `stream` (llama.cpp MTP graph).",
        hint_tag: "[Quality]",
        cli_flag: "--mtp-hnorm",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "pooled", "stream"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "suffix_draft",
        label: "Suffix Lookup Min Match",
        tooltip: "Prompt-lookup drafting from earlier repeats of N+ tokens (`-1` = default 3, `0` = MTP only).",
        hint_tag: "[Speed]",
        cli_flag: "--suffix-draft",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 32,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "lookup_max_t",
        label: "Lookup Max Window",
        tooltip: "Prompt-lookup window cap up to 16 tokens (`-1` = default 12, `0` = off; saves ~20-35 MiB VRAM/graph).",
        hint_tag: "[VRAM]",
        cli_flag: "--lookup-max-t",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 16,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "lookup_sizes",
        label: "Lookup Window Sizes",
        tooltip: "Explicit comma-separated lookup window sizes past MTP (e.g. `5,6,12`).",
        hint_tag: "[Speed]",
        cli_flag: "--lookup-sizes",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 5,6,12",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "lookup_chain",
        label: "Lookup Chain Extend",
        tooltip: "Add up to K prompt-lookup drafts continuing MTP drafts (`0` = off).",
        hint_tag: "[Speed]",
        cli_flag: "--lookup-chain",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "lookup_chain_min",
        label: "Lookup Chain Min Match",
        tooltip: "Shortest context match `--lookup-chain` extends on (`0` = default 3).",
        hint_tag: "[Speed]",
        cli_flag: "--lookup-chain-min",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "coupled_draft",
        label: "Coupled Draft Sampling",
        tooltip: "Enable coupled draft sampling for MTP under non-greedy sampling (`--coupled-draft`).",
        hint_tag: "[Quality]",
        cli_flag: "--coupled-draft",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "no_coupled_draft",
        label: "Disable Coupled Draft",
        tooltip: "Force argmax draft proposals (`--no-coupled-draft`).",
        hint_tag: "[Speed]",
        cli_flag: "--no-coupled-draft",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "adapt_every",
        label: "Adapt Interval",
        tooltip: "Decode steps between adaptive VRAM expert cache rebalances (`-1` = default, `0` = off).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-every",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 1024,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "adapt_swaps",
        label: "Adapt Swaps Budget",
        tooltip: "Max expert swaps per rebalance (`-1` = default, `0` = freeze VRAM cache for zero PCIe stalls).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-swaps",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 256,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "adapt_decay",
        label: "Adapt Decay",
        tooltip: "Exponential decay factor for expert hit counters (`0.00` = default).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-decay",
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
        key: "adapt_min_gain",
        label: "Adapt Min Gain",
        tooltip: "Swap an expert in only when its decayed score beats the evicted one by more than F (`0.0` = default 1.5).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-min-gain",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 10.0,
            step: 0.1,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "adapt_async",
        label: "Async Cache Adaptation",
        tooltip: "Overlap adaptive VRAM swaps between verify windows (`0` = always blocking, `1` = always async).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-async",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "0", "1"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "deterministic",
        label: "Deterministic Decode",
        tooltip: "Bit-exact repeatable answers by computing missed experts on GPU (`--deterministic`).",
        hint_tag: "[Quality]",
        cli_flag: "--deterministic",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
];

static STRATA_CACHE_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "prompt_cache",
        label: "Prompt Cache Checkpoints",
        tooltip: "Keep N conversation checkpoints (~118 MB RAM each; `-1` = default 6, `0` = off).",
        hint_tag: "[RAM]",
        cli_flag: "--prompt-cache",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 64,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "prompt_cache_every",
        label: "Checkpoint Every N Tokens",
        tooltip: "Also checkpoint every N fresh prompt tokens (`-1` = default 16384, `0` = off).",
        hint_tag: "[RAM]",
        cli_flag: "--prompt-cache-every",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 262144,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "prompt_cache_tail",
        label: "Prompt Cache Tail",
        tooltip: "Add one extra checkpoint near the prompt's end at a chunk boundary (`--prompt-cache-tail`).",
        hint_tag: "[Speed]",
        cli_flag: "--prompt-cache-tail",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "prompt_cache_spread",
        label: "Spread Checkpoints",
        tooltip: "Distribute checkpoints back from the end of history to speed up edits/rewrites (`--prompt-cache-spread`).",
        hint_tag: "[Speed]",
        cli_flag: "--prompt-cache-spread",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_mib",
        label: "Conversation Cache (MiB)",
        tooltip: "RAM budget for parked conversations (`-1` = auto up to 8192 MiB, `0` = off to save RAM on 32 GB rigs).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 65536,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_slots",
        label: "Conversation Cache Slots",
        tooltip: "Max parked conversations in RAM (`-1` = default 4, `0` = disable).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-slots",
        aliases: &["--conv-cache"],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 64,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_min_free_mib",
        label: "Cache Min Free RAM (MiB)",
        tooltip: "RAM floor kept free when parking or restoring sessions (`0` = default 2560 MiB).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-min-free-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 65536,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_min_tokens",
        label: "Cache Min Tokens",
        tooltip: "Park only conversations of at least N tokens (`0` = park any).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-min-tokens",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 262144,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_park_gain",
        label: "Cache Park Gain Tokens",
        tooltip: "Park only after advancing N tokens past the previous snapshot (`0` = park every turn).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-park-gain",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 65536,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_rewind_keep",
        label: "Cache Rewind Keep Tokens",
        tooltip: "Skip parking when a client strips up to N trailing reasoning tokens (`0` = park).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-rewind-keep",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 65536,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "conversation_cache_swap_block_mib",
        label: "KV Exchange Block (MiB)",
        tooltip: "Host K/V exchange block size 0..256 MiB (`0` = off).",
        hint_tag: "[RAM]",
        cli_flag: "--conversation-cache-swap-block-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 256,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "session_min_free_mib",
        label: "Session Disk Floor (MiB)",
        tooltip: "Minimum free disk space left by session SAVE (`-1` = default 4096 MiB, `0` = no check).",
        hint_tag: "[RAM]",
        cli_flag: "--session-min-free-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 65536,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "session_save_reclaim",
        label: "Session Save Reclaim",
        tooltip: "Reclaim unpinned host caches if session SAVE needs RAM (`--session-save-reclaim`).",
        hint_tag: "[RAM]",
        cli_flag: "--session-save-reclaim",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
];

static STRATA_MGPU_SERVE_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "gpus",
        label: "GPU Devices",
        tooltip: "Comma-separated GPU indices on this host (e.g. `0` or `0,1`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu",
        aliases: &["--gpus"],
        kind: EngineOptionKind::Text {
            placeholder: "0 or 0,1",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "layer_split",
        label: "Layer Split",
        tooltip: "Manual transformer layer split index across multi-GPU cards (e.g. `auto` or `24`).",
        hint_tag: "[VRAM]",
        cli_flag: "--layer-split",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto or e.g. 24",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "peer_device",
        label: "Peer GPU Device",
        tooltip: "Second GPU index used as a P2P adaptive expert-cache tier (`--peer-device`, not with `--layer-split`).",
        hint_tag: "[VRAM]",
        cli_flag: "--peer-device",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 1",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "peer_reserve_mib",
        label: "Peer VRAM Reserve (MiB)",
        tooltip: "Free VRAM headroom kept on the peer GPU (`0` = default 600 MiB).",
        hint_tag: "[VRAM]",
        cli_flag: "--peer-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16384,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "peer_slots",
        label: "Peer Expert Slots",
        tooltip: "Expert cache slot count on the peer GPU (`0` = auto-fit).",
        hint_tag: "[VRAM]",
        cli_flag: "--peer-slots",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8192,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "peer_adapt_swaps",
        label: "Peer Adapt Swaps",
        tooltip: "Peer cache swaps per adaptation step (`0` = match `--adapt-swaps`).",
        hint_tag: "[Speed]",
        cli_flag: "--peer-adapt-swaps",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 256,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "peer_prefill_rows",
        label: "Peer Prefill Rows",
        tooltip: "Prompt rows per layer computed by peer GPU (`-1` = default half, `0` = primary only).",
        hint_tag: "[Speed]",
        cli_flag: "--peer-prefill-rows",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 65536,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "remote_expert_opt",
        label: "Remote Expert Opt",
        tooltip: "Optimize expert transfers across helper GPUs in multi-GPU rigs (`--remote-expert-opt`).",
        hint_tag: "[Speed]",
        cli_flag: "--remote-expert-opt",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "expert_cache_remote_placement",
        label: "Remote Expert Placement",
        tooltip: "How experts distribute across helper GPUs: `stripe` (default) or `layer`.",
        hint_tag: "[Speed]",
        cli_flag: "--expert-cache-remote-placement",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "stripe", "layer"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "pipeline_windows",
        label: "Pipeline Windows",
        tooltip: "Overlap 2-GPU layer-split verify windows (`0` = off, `1` = prompt reads, `2` = prompt + decode).",
        hint_tag: "[Speed]",
        cli_flag: "--pipeline-windows",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "0", "1", "2"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "no_trim_stage_weights",
        label: "Keep All Stage Weights",
        tooltip: "Disable layer-split dense weight trimming so every GPU keeps full dense weights (`--no-trim-stage-weights`).",
        hint_tag: "[VRAM]",
        cli_flag: "--no-trim-stage-weights",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "batch",
        label: "Engine Batch Slots",
        tooltip: "Concurrent decode batch slots passed directly to `strata.exe --batch N` (`0` = omit/default).",
        hint_tag: "[Speed]",
        cli_flag: "--batch",
        aliases: &["--slots"],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "batch_mtp",
        label: "Batch MTP Verification",
        tooltip: "Verify one MTP proposal per slot during batched decode (`--batch-mtp`, needs `--batch` & `--spec`).",
        hint_tag: "[Speed]",
        cli_flag: "--batch-mtp",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "batch_groups",
        label: "Batch Groups",
        tooltip: "Multi-GPU pipelined batch grouping (`auto`, `1`, `2`, `4`) for concurrent requests.",
        hint_tag: "[Speed]",
        cli_flag: "--batch-groups",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "auto", "1", "2", "4"],
            default: "default",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "replicas",
        label: "Server Replicas",
        tooltip: "`server.py`: split GPUs into N data-parallel engine replicas (`0` = off).",
        hint_tag: "[Speed]",
        cli_flag: "--replicas",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 8,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "split_serve",
        label: "Split Serve (Prefill,Decode)",
        tooltip: "`server.py`: dedicate one GPU to prefill and another to decode (e.g. `0,1`).",
        hint_tag: "[Speed]",
        cli_flag: "--split-serve",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 0,1",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "idle_unload",
        label: "Idle Auto-Unload (s)",
        tooltip: "`server.py`: unload the model after N idle seconds so games/apps can reclaim VRAM (`0` = never).",
        hint_tag: "[VRAM]",
        cli_flag: "--idle-unload",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 86400,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "min_free_vram_mib",
        label: "Min Free VRAM To Load (MiB)",
        tooltip: "`server.py`: refuse reload with HTTP 503 unless at least this much VRAM is free (`0` = always load).",
        hint_tag: "[VRAM]",
        cli_flag: "--min-free-vram-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 32768,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "lazy",
        label: "Lazy Load on First Request",
        tooltip: "`server.py`: start API immediately unloaded and boot `strata.exe` on first request (`--lazy`).",
        hint_tag: "[VRAM]",
        cli_flag: "--lazy",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "no_fit_max_tokens",
        label: "Strict Context Reject (400)",
        tooltip: "`server.py`: return HTTP 400 when prompt + max_tokens exceeds context instead of clamping (`--no-fit-max-tokens`).",
        hint_tag: "[Quality]",
        cli_flag: "--no-fit-max-tokens",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "strict_model",
        label: "Strict Model ID Check",
        tooltip: "`server.py`: reject API requests whose model name does not match the loaded model (`--strict-model`).",
        hint_tag: "[Quality]",
        cli_flag: "--strict-model",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "api_monitor",
        label: "Enable /api-monitor",
        tooltip: "`server.py`: keep the last 100 requests' prompts and answers inspectable at `/api-monitor` (`--api-monitor`).",
        hint_tag: "[RAM]",
        cli_flag: "--api-monitor",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "offline",
        label: "Offline Mode",
        tooltip: "`server.py`: block remote image URL fetches and MCP/tool subprocesses (`--offline`).",
        hint_tag: "[RAM]",
        cli_flag: "--offline",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "max_queue",
        label: "Max Waiting Queue",
        tooltip: "`server.py`: max inference requests queued beyond active slots (`-1` = default, `0` = refuse overload).",
        hint_tag: "[RAM]",
        cli_flag: "--max-queue",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 256,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "queue_timeout",
        label: "Queue Timeout (s)",
        tooltip: "`server.py`: max seconds waiting for first engine turn (`0.0` = off).",
        hint_tag: "[RAM]",
        cli_flag: "--queue-timeout",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 600.0,
            step: 5.0,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "shutdown_timeout",
        label: "Graceful Shutdown (s)",
        tooltip: "`server.py`: drain deadline in seconds before cancelling in-flight requests (`0` = default).",
        hint_tag: "[RAM]",
        cli_flag: "--shutdown-timeout",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 300,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "slot_save_path",
        label: "Slot Save Directory",
        tooltip: "`server.py`: enable `/slots/0?action=save|restore` conversation persistence in this folder (`--slot-save-path`).",
        hint_tag: "[RAM]",
        cli_flag: "--slot-save-path",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional save folder",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "mcp_config",
        label: "MCP Config JSON",
        tooltip: "`server.py`: Claude Desktop-format MCP server config JSON (`--mcp-config`).",
        hint_tag: "[RAM]",
        cli_flag: "--mcp-config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional mcp.json",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "api_key",
        label: "API Key",
        tooltip: "`server.py`: require this API key on `/v1/*` (`--api-key`, comma-separated for multiple keys).",
        hint_tag: "[RAM]",
        cli_flag: "--api-key",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional API key",
            default: "",
        },
        required_probed_flag: None,
    },
    EngineOptionSpec {
        key: "no_api_key",
        label: "Disable API Key Check",
        tooltip: "`server.py`: allow LAN requests without an API key (`--no-api-key`).",
        hint_tag: "[RAM]",
        cli_flag: "--no-api-key",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: None,
    },
];

static STRATA_SECTIONS: &[EngineSectionSpec] = &[
    EngineSectionSpec {
        title: "Strata Config, Native Pack, Multi-Shard & PLE",
        default_open: true,
        options: STRATA_PACK_OPTS,
    },
    EngineSectionSpec {
        title: "KV Cache, Streaming & YaRN / RoPE",
        default_open: true,
        options: STRATA_MEM_OPTS,
    },
    EngineSectionSpec {
        title: "Expert Tiering, RAM Budget, CPU Pool & Profiles",
        default_open: true,
        options: STRATA_TIER_OPTS,
    },
    EngineSectionSpec {
        title: "Reasoning / Thinking, Speculative Drafting & Adaptive Cache",
        default_open: true,
        options: STRATA_DRAFT_ADAPT_OPTS,
    },
    EngineSectionSpec {
        title: "Prompt & Conversation Caching",
        default_open: false,
        options: STRATA_CACHE_OPTS,
    },
    EngineSectionSpec {
        title: "Multi-GPU, Batching & Server (server.py) Controls",
        default_open: false,
        options: STRATA_MGPU_SERVE_OPTS,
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
    ctx_flag: "--max-context",
    mmproj_flag: None,
    mtp_flag: None,
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/health",
    model_format: EngineModelFormat::JsonOrGguf,
    presets: STRATA_PRESETS,
    sections: STRATA_SECTIONS,
};
// =========================================================================
// 5. BASALT (JESDGA95/BASALT — BLACKWELL SM_120)
// =========================================================================

static BASALT_PRESETS: &[EnginePresetMacro] = &[
    EnginePresetMacro {
        id: "balanced_single_gpu",
        label: "Balanced Single-GPU (Int8 + Direct PLE)",
        tooltip: "Applies --kv int8 --ple-io direct --prefill auto --vram-reserve-mib 1024 --ram-reserve-mib 2048.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("ple_io", "direct"),
            ("prefill", "auto"),
            ("vram_reserve_mib", "1024"),
            ("ram_reserve_mib", "2048"),
        ],
    },
    EnginePresetMacro {
        id: "long_ctx_k8v4",
        label: "Long Context (k8v4 + 32k KV)",
        tooltip: "Applies --kv k8v4 --kv-resident 32768 --ple-io direct --prefill auto --vram-reserve-mib 1024.",
        reset_others: false,
        values: &[
            ("kv", "k8v4"),
            ("kv_resident", "32768"),
            ("ple_io", "direct"),
            ("prefill", "auto"),
            ("vram_reserve_mib", "1024"),
        ],
    },
    EnginePresetMacro {
        id: "max_speed_draft",
        label: "Max Speed (Relaxed Draft + RAM PLE)",
        tooltip: "Applies --kv int8 --ple-io ram --prefill auto --relaxed-drafting --spec 8.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("ple_io", "ram"),
            ("prefill", "auto"),
            ("relaxed_drafting", "true"),
            ("spec", "8"),
        ],
    },
    EnginePresetMacro {
        id: "reset_defaults",
        label: "Reset Defaults",
        tooltip: "Clear all Basalt tuning overrides back to engine defaults.",
        reset_others: true,
        values: &[],
    },
];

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
        tooltip: "KV cache precision (`fp16` default, `int8`, `k8v4`, `q4_0`, `fp8`, `nvfp4`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "fp16", "int8", "k8v4", "q4_0", "fp8", "nvfp4"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "kv_resident",
        label: "KV Resident Tokens",
        tooltip: "Fixed resident KV window in VRAM (disables elastic KV above 32K when set; 0 = elastic/default).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-resident",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 262144,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--kv-resident"),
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
        key: "ram_reserve_mib",
        label: "RAM Reserve (MiB)",
        tooltip: "System RAM floor kept free outside pinned expert copy (default 2048; 0 = engine default).",
        hint_tag: "[RAM]",
        cli_flag: "--ram-reserve-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 65536,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--ram-reserve-mib"),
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
    EngineOptionSpec {
        key: "ple_io",
        label: "PLE / Engram Table I/O",
        tooltip: "`direct` reads rows directly from pack on NVMe (0 RAM); `ram` pins the full table into RAM.",
        hint_tag: "[RAM]",
        cli_flag: "--ple-io",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "direct", "ram"],
            default: "default",
        },
        required_probed_flag: Some("--ple-io"),
    },
    EngineOptionSpec {
        key: "prompt_cache",
        label: "Prompt Cache Checkpoints",
        tooltip: "Page-locked prompt checkpoint blocks per slot (0 = engine default).",
        hint_tag: "[RAM]",
        cli_flag: "--prompt-cache",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 64,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--prompt-cache"),
    },
];

static BASALT_PERF_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "prefill",
        label: "Prefill Chunk Size",
        tooltip: "`auto` reads up to 16K tokens/chunk (32K for NVFP4) or choose a fixed token chunk.",
        hint_tag: "[Speed]",
        cli_flag: "--prefill",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "auto", "1024", "2048", "4096", "8192", "16384", "32768"],
            default: "default",
        },
        required_probed_flag: Some("--prefill"),
    },
    EngineOptionSpec {
        key: "prefill_cpu_share",
        label: "Prefill CPU Share",
        tooltip: "Fraction of streamed prompt experts computed by CPU (default 0.60; 0.00 = omit).",
        hint_tag: "[Speed]",
        cli_flag: "--prefill-cpu-share",
        aliases: &[],
        kind: EngineOptionKind::FloatRange {
            min: 0.0,
            max: 1.0,
            step: 0.05,
            default: 0.0,
            omit_default: true,
        },
        required_probed_flag: Some("--prefill-cpu-share"),
    },
    EngineOptionSpec {
        key: "short_read",
        label: "Short-Read Threshold",
        tooltip: "Fresh prompts at or below N tokens run via decode windows instead of prefill chunks (default 64; 0 = omit).",
        hint_tag: "[Speed]",
        cli_flag: "--short-read",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 512,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--short-read"),
    },
    EngineOptionSpec {
        key: "spec",
        label: "MTP Draft Window",
        tooltip: "Speculative MTP window (-1 = engine default, 0 = off, 1-8 = custom window).",
        hint_tag: "[Speed]",
        cli_flag: "--spec",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 16,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--spec"),
    },
    EngineOptionSpec {
        key: "suffix_draft",
        label: "Suffix Draft Tokens",
        tooltip: "Context suffix-match draft fill (-1 = default 3, 0 = off).",
        hint_tag: "[Speed]",
        cli_flag: "--suffix-draft",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 16,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--suffix-draft"),
    },
    EngineOptionSpec {
        key: "draft_experts",
        label: "Drafter Resident Experts",
        tooltip: "Hot experts kept per drafter stage (-1 = default 32, 0 = all, or 32/64/96/128).",
        hint_tag: "[VRAM]",
        cli_flag: "--draft-experts",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 512,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--draft-experts"),
    },
    EngineOptionSpec {
        key: "relaxed_drafting",
        label: "Relaxed Drafting (Lossy)",
        tooltip: "Relaxes speculative draft acceptance threshold for higher tok/s (changes output).",
        hint_tag: "[Speed]",
        cli_flag: "--relaxed-drafting",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--relaxed-drafting"),
    },
    EngineOptionSpec {
        key: "route_prior",
        label: "Route Prior Bias (Lossy)",
        tooltip: "Biases MoE routing toward resident VRAM experts for higher speed (lossy).",
        hint_tag: "[Speed]",
        cli_flag: "--route-prior",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--route-prior"),
    },
    EngineOptionSpec {
        key: "route_tail_skip",
        label: "Route Tail Skip (Lossy)",
        tooltip: "Skips lowest-weight routed experts for speed (0 = lossless default).",
        hint_tag: "[Speed]",
        cli_flag: "--route-tail-skip",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--route-tail-skip"),
    },
];

static BASALT_SERVE_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "gpu",
        label: "GPU Index",
        tooltip: "GPU index or comma list (e.g. `0` or `0,1`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "0 or 0,1",
            default: "",
        },
        required_probed_flag: Some("--gpu"),
    },
    EngineOptionSpec {
        key: "gpu_mode",
        label: "Multi-GPU Mode",
        tooltip: "`peer` (up to 4 cards, main runs all layers + peers hold experts) or `split` (up to 8 cards, layer cut).",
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
        key: "gpu_share",
        label: "GPU Split Share",
        tooltip: "Optional layer-split weights across cards when `--gpu-mode split` (e.g. `0.6,0.4`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpu-share",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 0.6,0.4",
            default: "",
        },
        required_probed_flag: Some("--gpu-share"),
    },
    EngineOptionSpec {
        key: "vision",
        label: "Vision Mode",
        tooltip: "Vision encoder placement (`off`, `dynamic` on-demand, or `cpu`).",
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
        title: "Basalt Pack, KV & Memory Reserves",
        default_open: true,
        options: BASALT_MEM_OPTS,
    },
    EngineSectionSpec {
        title: "Prefill, Drafting & Speed Tuning",
        default_open: true,
        options: BASALT_PERF_OPTS,
    },
    EngineSectionSpec {
        title: "Multi-GPU, Vision & Serving",
        default_open: false,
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
    presets: BASALT_PRESETS,
    sections: BASALT_SECTIONS,
};

// =========================================================================
// 6. PROJECT MAYA (MW00/PROJECT-MAYA — MAYA / MAYA-IK2)
// =========================================================================

static MAYA_PRESETS: &[EnginePresetMacro] = &[
    EnginePresetMacro {
        id: "small_card_8_12gb",
        label: "8-12 GB Card (Int8 + Auto Cache)",
        tooltip: "Applies --kv int8 --expert-cache auto --vram-reserve-mib 1024 --prefill auto for 8-12 GB GPUs.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("expert_cache", "auto"),
            ("vram_reserve_mib", "1024"),
            ("prefill", "auto"),
        ],
    },
    EnginePresetMacro {
        id: "long_ctx_direct_ple",
        label: "Long Context (Int8 + 32k KV + Direct PLE)",
        tooltip: "Applies --kv int8 --kv-resident 32768 --ple-io direct --expert-cache auto --prefill auto.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("kv_resident", "32768"),
            ("ple_io", "direct"),
            ("expert_cache", "auto"),
            ("prefill", "auto"),
        ],
    },
    EnginePresetMacro {
        id: "max_throughput",
        label: "Max Throughput (Spec 4 + Auto Prefill)",
        tooltip: "Applies --kv int8 --expert-cache auto --prefill auto --spec 4 for maximum MoE decode throughput.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("expert_cache", "auto"),
            ("prefill", "auto"),
            ("spec", "4"),
        ],
    },
    EnginePresetMacro {
        id: "reset_defaults",
        label: "Reset Defaults",
        tooltip: "Clear all Project Maya overrides back to config/engine defaults.",
        reset_others: true,
        values: &[],
    },
];

static MAYA_MEM_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "config",
        label: "Maya Config JSON",
        tooltip: "Path to Maya profile JSON (e.g. `maya-glm.json` or `ik2-mini-8gb.json`).",
        hint_tag: "[RAM]",
        cli_flag: "--config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "maya-model.json",
            default: "",
        },
        required_probed_flag: Some("--config"),
    },
    EngineOptionSpec {
        key: "kv",
        label: "KV Cache Format",
        tooltip: "KV cache precision (`int8` recommended for long context, `fp16`, `k8v4`, `q4_0`, `fp4`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "auto", "int8", "fp16", "k8v4", "q4_0", "fp4"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "kv_resident",
        label: "KV Resident Tokens",
        tooltip: "Tokens of KV cache pinned in VRAM when KV streaming is active (e.g. 32768; 0 = default).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-resident",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 262144,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--kv-resident"),
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "VRAM headroom left free on each GPU by the expert pool (`0` = config default).",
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
        key: "vram_reserve_later_mib",
        label: "Post-Init VRAM Reserve (MiB)",
        tooltip: "Additional VRAM headroom reserved for later runtime allocations (`0` = default).",
        hint_tag: "[VRAM]",
        cli_flag: "--vram-reserve-later-mib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16384,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--vram-reserve-later-mib"),
    },
    EngineOptionSpec {
        key: "expert_cache",
        label: "Expert Cache",
        tooltip: "GPU expert pool size (`auto`, MiB number like `4096`, or blank for config default).",
        hint_tag: "[VRAM]",
        cli_flag: "--expert-cache",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "auto or MiB",
            default: "",
        },
        required_probed_flag: Some("--expert-cache"),
    },
    EngineOptionSpec {
        key: "expert_profile",
        label: "Expert Profile File",
        tooltip: "Path to `expert-profile.bin` for hot-expert pre-placement in VRAM.",
        hint_tag: "[Speed]",
        cli_flag: "--expert-profile",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "expert-profile.bin",
            default: "",
        },
        required_probed_flag: Some("--expert-profile"),
    },
    EngineOptionSpec {
        key: "ple_io",
        label: "PLE Table I/O",
        tooltip: "PLE n-gram table read mode (`direct` NVMe, `mmap` page cache, or `ram` pinned).",
        hint_tag: "[RAM]",
        cli_flag: "--ple-io",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "direct", "mmap", "ram"],
            default: "default",
        },
        required_probed_flag: Some("--ple-io"),
    },
];

static MAYA_SERVE_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "prefill",
        label: "Prefill Chunk Mode",
        tooltip: "Prompt prefill chunk sizing (`auto` or explicit token chunk).",
        hint_tag: "[Speed]",
        cli_flag: "--prefill",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "auto", "1024", "2048", "4096", "8192"],
            default: "default",
        },
        required_probed_flag: Some("--prefill"),
    },
    EngineOptionSpec {
        key: "spec",
        label: "Speculative Draft Window",
        tooltip: "MTP/speculative draft token window (e.g. 4; 0 = engine default).",
        hint_tag: "[Speed]",
        cli_flag: "--spec",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--spec"),
    },
    EngineOptionSpec {
        key: "mtp",
        label: "MTP Weights Path",
        tooltip: "Path to MTP drafter directory or file (`--mtp`).",
        hint_tag: "[Speed]",
        cli_flag: "--mtp",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "/path/to/mtp",
            default: "",
        },
        required_probed_flag: Some("--mtp"),
    },
    EngineOptionSpec {
        key: "api_key",
        label: "API Key",
        tooltip: "Optional OpenAI/Anthropic API key required by Maya (`--api-key`).",
        hint_tag: "[RAM]",
        cli_flag: "--api-key",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional API key",
            default: "",
        },
        required_probed_flag: Some("--api-key"),
    },
];

static MAYA_SECTIONS: &[EngineSectionSpec] = &[
    EngineSectionSpec {
        title: "Project Maya Config, KV & Expert Tiering",
        default_open: true,
        options: MAYA_MEM_OPTS,
    },
    EngineSectionSpec {
        title: "Prefill, MTP Drafting & Server",
        default_open: true,
        options: MAYA_SERVE_OPTS,
    },
];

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
    ctx_flag: "--max-context",
    mmproj_flag: None,
    mtp_flag: None,
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/v1/models",
    model_format: EngineModelFormat::JsonOrGguf,
    presets: MAYA_PRESETS,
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
