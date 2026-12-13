//! MODULE: src/gguf/vram_estimator.rs
//! OWNS: Pure pre-launch VRAM and system RAM offload estimation from `GgufInfo` + profile settings.
//! DEPENDS_ON: gguf::reader::GgufInfo
//! INVARIANTS: Pure math with zero I/O; shifts KV cache to RAM when `no_kv_offload` is true or `ngl == 0`.
//! TESTS: tests/schema_gguf_tests.rs

use super::reader::GgufInfo;

/// Engine-agnostic inputs needed to estimate VRAM and system RAM usage before launch.
#[derive(Debug, Clone)]
pub struct VramInput<'a> {
    pub ctx_size: u32,
    pub parallel_slots: u32,
    pub ngl: i32, // -1 or >= block_count means full GPU offload
    pub all_moe_cpu: bool,
    pub n_cpu_moe: u32,
    pub moe_cache_mib: u32,
    pub n_cpu_ffn: u32,
    pub no_kv_offload: bool,
    pub kv_k: &'a str,
    pub kv_v: &'a str,
}

/// Estimated GPU VRAM and host RAM split in GiB.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VramEstimate {
    pub weights_vram_gb: f64,
    pub kv_vram_gb: f64,
    pub overhead_gb: f64,
    pub total_vram_gb: f64,
    pub ram_offload_gb: f64,
    pub kv_is_approx: bool,
}

fn kv_bytes_per_elem(kind: &str) -> f64 {
    match kind.trim().to_ascii_lowercase().as_str() {
        "f32" => 4.0,
        "f16" | "bf16" | "default" | "" => 2.0,
        "f8_e4m3" | "fp8" | "int8" | "q8" | "q8_0" => 1.0625,
        "q5_0" | "q5_1" | "q5_k" => 0.6875,
        "q4" | "q4_0" | "q4_1" | "iq4_nl" | "turbo4" | "turbo4-3" | "turbo4-2" => 0.5625,
        "turbo3" | "turbo3-2" => 0.4375,
        "turbo2" => 0.3125,
        _ => 1.0625,
    }
}

/// Computes an estimated GPU VRAM + host RAM breakdown from GGUF metadata and launch parameters.
pub fn estimate_vram(info: &GgufInfo, input: &VramInput<'_>) -> Option<VramEstimate> {
    if info.file_size_gb <= 0.0 || info.block_count == 0 {
        return None;
    }

    let layers = info.block_count as f64;
    let gpu_layers = if input.ngl < 0 {
        layers
    } else {
        f64::from(input.ngl).min(layers)
    };
    let ngl_frac = (gpu_layers / layers).clamp(0.0, 1.0);

    // 1. Weights split (MoE & dense FFN offloading)
    let mut weights_vram = info.file_size_gb * ngl_frac;
    if info.expert_count > 0 && gpu_layers > 0.0 {
        let expert_frac = 0.84;
        let offloaded_moe_frac = if input.all_moe_cpu {
            1.0
        } else if input.n_cpu_moe > 0 {
            (f64::from(input.n_cpu_moe) / layers).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let saved = weights_vram * expert_frac * offloaded_moe_frac;
        let cache_add = f64::from(input.moe_cache_mib) / 1024.0;
        weights_vram = (weights_vram - saved + cache_add).clamp(0.0, info.file_size_gb);
    } else if input.n_cpu_ffn > 0 && gpu_layers > 0.0 {
        let ffn_offload = (f64::from(input.n_cpu_ffn) / layers).clamp(0.0, 1.0) * 0.65;
        weights_vram = (weights_vram * (1.0 - ffn_offload)).max(0.0);
    }

    let weights_ram = (info.file_size_gb - weights_vram).max(0.0);

    // 2. KV cache size (exact head dimensions when present, heuristic fallback otherwise)
    let ctx = f64::from(input.ctx_size.max(512));
    let slots = f64::from(input.parallel_slots.max(1));
    let bk = kv_bytes_per_elem(input.kv_k);
    let bv = kv_bytes_per_elem(input.kv_v);

    let (kv_total_gb, kv_is_approx) = if info.head_count_kv > 0 {
        let fallback_dim = if info.head_count > 0 && info.embedding_length > 0 {
            info.embedding_length / info.head_count
        } else {
            128
        };
        let dk = f64::from(if info.key_length > 0 { info.key_length } else { fallback_dim });
        let dv = f64::from(if info.value_length > 0 { info.value_length } else { fallback_dim });
        let bytes = layers * ctx * slots * f64::from(info.head_count_kv) * (dk * bk + dv * bv);
        (bytes / (1024.0 * 1024.0 * 1024.0), false)
    } else {
        let approx_bytes = layers * ctx * slots * 8.0 * 128.0 * (bk + bv);
        (approx_bytes / (1024.0 * 1024.0 * 1024.0), true)
    };

    let (kv_vram_gb, kv_ram_gb) = if input.no_kv_offload || gpu_layers <= 0.0 {
        (0.0, kv_total_gb)
    } else {
        (kv_total_gb, 0.0)
    };

    let overhead_gb = if gpu_layers > 0.0 { 0.45 } else { 0.0 };
    let total_vram_gb = weights_vram + kv_vram_gb + overhead_gb;

    Some(VramEstimate {
        weights_vram_gb: weights_vram,
        kv_vram_gb,
        overhead_gb,
        total_vram_gb,
        ram_offload_gb: weights_ram + kv_ram_gb,
        kv_is_approx,
    })
}