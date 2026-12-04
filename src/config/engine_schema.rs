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
// 4. STRATA (NIKO1221/STRATA — FULL QFN / MOE FLAG COVERAGE)
// =========================================================================

static STRATA_PRESETS: &[EnginePresetMacro] = &[
    EnginePresetMacro {
        id: "small_card_8_12gb",
        label: "8-12 GB Card (Int8 + KV Stream)",
        tooltip: "Applies --kv int8 --kv-streaming auto --kv-resident 32768 --vram-reserve-mib 1024 --expert-cache auto --prefill auto --vision cpu.",
        reset_others: false,
        values: &[
            ("kv", "int8"),
            ("kv_streaming", "auto"),
            ("kv_resident", "32768"),
            ("vram_reserve_mib", "1024"),
            ("expert_cache", "auto"),
            ("prefill", "auto"),
            ("vision", "cpu"),
        ],
    },
    EnginePresetMacro {
        id: "low_ram_nvme",
        label: "Low RAM / QFN 32 GB (Mmap + Direct PLE)",
        tooltip: "Applies --low-ram on --mmap-experts --ple-io direct --kv int8 --kv-streaming auto --kv-resident 32768 --vram-reserve-mib 1024 --vision off for 32 GB RAM / 8 GB VRAM rigs.",
        reset_others: false,
        values: &[
            ("low_ram", "on"),
            ("mmap_experts", "true"),
            ("ple_io", "direct"),
            ("kv", "int8"),
            ("kv_streaming", "auto"),
            ("kv_resident", "32768"),
            ("vram_reserve_mib", "1024"),
            ("vision", "off"),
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
        tooltip: "Path to `strata-<model>.json` when launching via `terminal/serve/server.py --engine strata --config ...`.",
        hint_tag: "[RAM]",
        cli_flag: "--config",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "strata-qfn.json",
            default: "",
        },
        required_probed_flag: Some("--config"),
    },
    EngineOptionSpec {
        key: "pack",
        label: "Native Pack Folder",
        tooltip: "Path to a Strata native pack directory (e.g. `packs/q2_0`) when invoking `strata.exe --serve` directly.",
        hint_tag: "[RAM]",
        cli_flag: "--pack",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "packs/q2_0",
            default: "",
        },
        required_probed_flag: Some("--pack"),
    },
    EngineOptionSpec {
        key: "native",
        label: "Native Shard-1 GGUF",
        tooltip: "Explicit Shard-1 `.gguf` path (`...-00001-of-00003.gguf`) paired with `--pack`; Strata auto-loads shards 2..N in the same folder.",
        hint_tag: "[RAM]",
        cli_flag: "--native",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "...-00001-of-00003.gguf",
            default: "",
        },
        required_probed_flag: Some("--native"),
    },
    EngineOptionSpec {
        key: "ple_gguf",
        label: "PLE Table GGUF",
        tooltip: "Path to standalone PLE n-gram table GGUF or shard containing the PLE table (e.g. `ple-fp8.gguf` or shard 2).",
        hint_tag: "[RAM]",
        cli_flag: "--ple-gguf",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "ple-fp8.gguf or shard path",
            default: "",
        },
        required_probed_flag: Some("--ple-gguf"),
    },
    EngineOptionSpec {
        key: "ple_io",
        label: "PLE / N-gram Table I/O",
        tooltip: "How the PLE table is read: `direct` (NVMe O_DIRECT, 0 RAM), `mmap` (OS page cache), or `ram` (locked in RAM).",
        hint_tag: "[RAM]",
        cli_flag: "--ple-io",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "direct", "mmap", "ram"],
            default: "default",
        },
        required_probed_flag: Some("--ple-io"),
    },
    EngineOptionSpec {
        key: "vision",
        label: "Vision Reader",
        tooltip: "Built-in Strata image reader (~0.9 GB): `off`, `cpu` (recommended for <24 GB GPUs), or `gpu` (24 GB+ GPUs).",
        hint_tag: "[VRAM]",
        cli_flag: "--vision",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "off", "cpu", "gpu"],
            default: "default",
        },
        required_probed_flag: Some("--vision"),
    },
];

static STRATA_MEM_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "kv",
        label: "KV Cache Format",
        tooltip: "KV cache precision: `int8` (default above 4K), `fp16`, `fp8`, `k8v4` (8-bit K / rotated 4-bit V), or `q4_0`.",
        hint_tag: "[VRAM]",
        cli_flag: "--kv",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "int8", "fp16", "fp8", "k8v4", "q4_0"],
            default: "default",
        },
        required_probed_flag: Some("--kv"),
    },
    EngineOptionSpec {
        key: "kv_streaming",
        label: "KV Streaming",
        tooltip: "Keep full KV cache in system RAM and stream active window into VRAM (`auto`/`on`/`off`). Avoid under WSL.",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-streaming",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "auto", "on", "off"],
            default: "default",
        },
        required_probed_flag: Some("--kv-streaming"),
    },
    EngineOptionSpec {
        key: "kv_resident",
        label: "KV Resident Tokens",
        tooltip: "Tokens of KV cache kept resident in VRAM when KV streaming is active (e.g. `32768`; `0` = engine default).",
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
        key: "kv_grow",
        label: "Elastic KV Grow",
        tooltip: "Allocate KV VRAM on demand so unused KV space boosts the GPU expert cache (`--kv-grow`).",
        hint_tag: "[VRAM]",
        cli_flag: "--kv-grow",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--kv-grow"),
    },
    EngineOptionSpec {
        key: "conv_cache",
        label: "Conversation Cache Slots",
        tooltip: "Cached prompt/conversation prefix slots (`-1` = engine default, `0` = disable to save memory).",
        hint_tag: "[RAM]",
        cli_flag: "--conv-cache",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 64,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--conv-cache"),
    },
    EngineOptionSpec {
        key: "vram_reserve_mib",
        label: "VRAM Reserve (MiB)",
        tooltip: "Free VRAM headroom kept for OS/display; remaining VRAM goes to the expert cache (`0` = engine default).",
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
        key: "rope_scaling",
        label: "RoPE Scaling",
        tooltip: "Context extension scaling method (`none`, `yarn` for >256K context, or `linear`).",
        hint_tag: "[Quality]",
        cli_flag: "--rope-scaling",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "none", "yarn", "linear"],
            default: "default",
        },
        required_probed_flag: Some("--rope-scaling"),
    },
    EngineOptionSpec {
        key: "rope_scale",
        label: "RoPE Scale Factor",
        tooltip: "Multiplier for RoPE scaling (e.g. `2.0` to double 262K to 524K; `0.00` = omit).",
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
        required_probed_flag: Some("--rope-scale"),
    },
    EngineOptionSpec {
        key: "yarn_orig_ctx",
        label: "YaRN Original Context",
        tooltip: "Native base context length anchor for YaRN scaling (e.g. `262144` for QFN; `0` = omit).",
        hint_tag: "[Quality]",
        cli_flag: "--yarn-orig-ctx",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 262144,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--yarn-orig-ctx"),
    },
    EngineOptionSpec {
        key: "rope_freq_base",
        label: "RoPE Freq Base",
        tooltip: "Optional explicit RoPE base frequency override (`--rope-freq-base`). Leave blank for model default.",
        hint_tag: "[Quality]",
        cli_flag: "--rope-freq-base",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 10000000",
            default: "",
        },
        required_probed_flag: Some("--rope-freq-base"),
    },
    EngineOptionSpec {
        key: "rope_freq_scale",
        label: "RoPE Freq Scale",
        tooltip: "Optional explicit RoPE frequency scale override (`--rope-freq-scale`). Leave blank for model default.",
        hint_tag: "[Quality]",
        cli_flag: "--rope-freq-scale",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "e.g. 0.5",
            default: "",
        },
        required_probed_flag: Some("--rope-freq-scale"),
    },
];

static STRATA_TIER_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "expert_cache",
        label: "Expert Cache",
        tooltip: "GPU expert cache size (`auto`, slot count/MiB like `4000`, or blank for default).",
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
        key: "low_ram",
        label: "Low-RAM Mode",
        tooltip: "Force low-RAM disk-mapped tiering (`on`/`off`) when system RAM cannot hold all experts.",
        hint_tag: "[RAM]",
        cli_flag: "--low-ram",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "on", "off"],
            default: "default",
        },
        required_probed_flag: Some("--low-ram"),
    },
    EngineOptionSpec {
        key: "resident_experts",
        label: "Resident Experts (RAM Pin)",
        tooltip: "Pin expert weights in system RAM at startup so uncached GPU misses never hit SSD (`--resident-experts`).",
        hint_tag: "[RAM]",
        cli_flag: "--resident-experts",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--resident-experts"),
    },
    EngineOptionSpec {
        key: "mmap_experts",
        label: "Mmap Cold Experts",
        tooltip: "Memory-map cold experts from GGUF/SSD instead of pinning all experts into RAM (`--mmap-experts`).",
        hint_tag: "[RAM]",
        cli_flag: "--mmap-experts",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--mmap-experts"),
    },
    EngineOptionSpec {
        key: "resident_budget_gib",
        label: "RAM Resident Budget (GiB)",
        tooltip: "Maximum system RAM (GiB) pinned for resident experts before falling back to NVMe (`0` = auto).",
        hint_tag: "[RAM]",
        cli_flag: "--resident-budget-gib",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 512,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--resident-budget-gib"),
    },
    EngineOptionSpec {
        key: "expert_profile",
        label: "Expert Profile File",
        tooltip: "Path to expert routing profile (`expert-profile.bin`) used to pre-rank hot VRAM experts at startup.",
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
        key: "expert_profile_save",
        label: "Save Learned Profile",
        tooltip: "Opt-in path to persist the runtime adaptive expert heat map across restarts (`--expert-profile-save`).",
        hint_tag: "[Speed]",
        cli_flag: "--expert-profile-save",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "learned-profile.bin",
            default: "",
        },
        required_probed_flag: Some("--expert-profile-save"),
    },
    EngineOptionSpec {
        key: "expert_profile_save_every",
        label: "Profile Save Interval (min)",
        tooltip: "Minutes between periodic saves of the learned expert profile (`0` = engine default 10 min).",
        hint_tag: "[Speed]",
        cli_flag: "--expert-profile-save-every",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 1440,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--expert-profile-save-every"),
    },
    EngineOptionSpec {
        key: "dump_routing",
        label: "Dump Routing Trace",
        tooltip: "Optional output path (e.g. `trace.bin`) to record expert routing traces for custom `make_profile.py` builds.",
        hint_tag: "[Speed]",
        cli_flag: "--dump-routing",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "trace.bin",
            default: "",
        },
        required_probed_flag: Some("--dump-routing"),
    },
    EngineOptionSpec {
        key: "prefill",
        label: "Prefill Chunk Mode",
        tooltip: "Prompt prefill chunk sizing (`auto` or explicit token chunk size).",
        hint_tag: "[Speed]",
        cli_flag: "--prefill",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "auto", "512", "1024", "2048", "4096", "8192"],
            default: "default",
        },
        required_probed_flag: Some("--prefill"),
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
        required_probed_flag: Some("--pcie-frac"),
    },
    EngineOptionSpec {
        key: "pool_workers",
        label: "CPU Pool Workers",
        tooltip: "CPU threads computing RAM-tier experts (`0` = auto; tune to P-cores on hybrid CPUs).",
        hint_tag: "[Speed]",
        cli_flag: "--pool-workers",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 64,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--pool-workers"),
    },
];

static STRATA_DRAFT_ADAPT_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "spec",
        label: "Speculative Window",
        tooltip: "MTP/speculative draft window size (e.g. `4`; `0` = engine default).",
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
        key: "spec_min_p",
        label: "Speculative Min-P",
        tooltip: "Minimum draft token probability threshold for speculative acceptance (`0.00` = default).",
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
        required_probed_flag: Some("--spec-min-p"),
    },
    EngineOptionSpec {
        key: "draft_conf",
        label: "Draft Confidence",
        tooltip: "MTP/dflash2 draft acceptance confidence threshold (e.g. `0.35`; `0.00` = engine auto).",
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
        required_probed_flag: Some("--draft-conf"),
    },
    EngineOptionSpec {
        key: "mtp",
        label: "MTP Drafter Mode/Path",
        tooltip: "MTP head selection (e.g. `rt` for runtime MTP or path to `mtp/rt` weights).",
        hint_tag: "[Speed]",
        cli_flag: "--mtp",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "rt or /path/to/mtp/rt",
            default: "",
        },
        required_probed_flag: Some("--mtp"),
    },
    EngineOptionSpec {
        key: "adapt_every",
        label: "Adapt Interval",
        tooltip: "Decode steps between adaptive VRAM expert cache rebalances (`0` = default).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-every",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 1024,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--adapt-every"),
    },
    EngineOptionSpec {
        key: "adapt_swaps",
        label: "Adapt Swaps Budget",
        tooltip: "Max expert swaps per rebalance (`-1` = default, `0` = freeze VRAM cache for zero PCIe stalls / deterministic output).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-swaps",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: -1,
            max: 256,
            default: -1,
            omit_default: true,
        },
        required_probed_flag: Some("--adapt-swaps"),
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
        required_probed_flag: Some("--adapt-decay"),
    },
    EngineOptionSpec {
        key: "adapt_async",
        label: "Async Cache Adaptation",
        tooltip: "Rebalance VRAM expert cache asynchronously in the background (`--adapt-async`).",
        hint_tag: "[Speed]",
        cli_flag: "--adapt-async",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--adapt-async"),
    },
];

static STRATA_MGPU_SERVE_OPTS: &[EngineOptionSpec] = &[
    EngineOptionSpec {
        key: "gpus",
        label: "GPU Devices",
        tooltip: "Comma-separated GPU indices on this host (e.g. `0` or `0,1`).",
        hint_tag: "[VRAM]",
        cli_flag: "--gpus",
        aliases: &["--gpu"],
        kind: EngineOptionKind::Text {
            placeholder: "0 or 0,1",
            default: "",
        },
        required_probed_flag: Some("--gpus"),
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
        required_probed_flag: Some("--layer-split"),
    },
    EngineOptionSpec {
        key: "remote_expert_opt",
        label: "Remote Expert Opt",
        tooltip: "Optimize expert transfers across helper GPUs in multi-GPU rigs (`--remote-expert-opt`).",
        hint_tag: "[Speed]",
        cli_flag: "--remote-expert-opt",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--remote-expert-opt"),
    },
    EngineOptionSpec {
        key: "batch",
        label: "Engine Batch Slots",
        tooltip: "Concurrent decode batch slots passed directly to `strata.exe --batch N` (`0` = omit/default).",
        hint_tag: "[Speed]",
        cli_flag: "--batch",
        aliases: &[],
        kind: EngineOptionKind::IntRange {
            min: 0,
            max: 16,
            default: 0,
            omit_default: true,
        },
        required_probed_flag: Some("--batch"),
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
        required_probed_flag: Some("--batch-groups"),
    },
    EngineOptionSpec {
        key: "tune",
        label: "Hardware Calibration",
        tooltip: "Measure optimal CPU workers, PCIe fraction & cache rate on startup (`quick`, `thorough`, or `skip`).",
        hint_tag: "[Speed]",
        cli_flag: "--tune",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "quick", "thorough", "skip"],
            default: "default",
        },
        required_probed_flag: Some("--tune"),
    },
    EngineOptionSpec {
        key: "access",
        label: "Network Access",
        tooltip: "Bind scope when launching via Strata CLI (`local` = 127.0.0.1, `lan` = network accessible).",
        hint_tag: "[RAM]",
        cli_flag: "--access",
        aliases: &[],
        kind: EngineOptionKind::Select {
            options: &["default", "local", "lan"],
            default: "default",
        },
        required_probed_flag: Some("--access"),
    },
    EngineOptionSpec {
        key: "api_key",
        label: "API Key",
        tooltip: "Optional OpenAI/Anthropic API key required by the Strata server (`--api-key`).",
        hint_tag: "[RAM]",
        cli_flag: "--api-key",
        aliases: &[],
        kind: EngineOptionKind::Text {
            placeholder: "optional API key",
            default: "",
        },
        required_probed_flag: Some("--api-key"),
    },
    EngineOptionSpec {
        key: "no_api_key",
        label: "Disable API Key Check",
        tooltip: "Allow LAN requests without an API key (`--no-api-key`).",
        hint_tag: "[RAM]",
        cli_flag: "--no-api-key",
        aliases: &[],
        kind: EngineOptionKind::BoolFlag { default: false },
        required_probed_flag: Some("--no-api-key"),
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
        title: "Expert Tiering, Low-RAM & Profiles",
        default_open: true,
        options: STRATA_TIER_OPTS,
    },
    EngineSectionSpec {
        title: "Speculative MTP & Adaptive Cache",
        default_open: false,
        options: STRATA_DRAFT_ADAPT_OPTS,
    },
    EngineSectionSpec {
        title: "Multi-GPU, Batching, Tuning & Access",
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
    default_check_endpoint: "/v1/models",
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
