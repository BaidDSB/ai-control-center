use ai_control_center::gguf::{
    GgufInfo, ModelCapabilities, ReasoningKind, VramInput, detect_capabilities, estimate_vram,
    probe_gguf_bytes,
};
use ai_control_center::schema::{
    BUILTIN_SCHEMA_IDS, CapReq, EngineSchemasFile, format_schemas_toml,
    rustingstrata_kv_is_separate,
};
use std::collections::BTreeMap;

fn push_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn push_kv_str(buf: &mut Vec<u8>, k: &str, v: &str) {
    push_str(buf, k);
    buf.extend_from_slice(&8u32.to_le_bytes());
    push_str(buf, v);
}

fn push_kv_u32(buf: &mut Vec<u8>, k: &str, v: u32) {
    push_str(buf, k);
    buf.extend_from_slice(&4u32.to_le_bytes());
    buf.extend_from_slice(&v.to_le_bytes());
}

fn make_gguf_header(kvs: &[(&str, Result<u32, &str>)]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"GGUF");
    buf.extend_from_slice(&3u32.to_le_bytes());
    buf.extend_from_slice(&0u64.to_le_bytes());
    buf.extend_from_slice(&(kvs.len() as u64).to_le_bytes());
    for &(k, val) in kvs {
        match val {
            Ok(n) => push_kv_u32(&mut buf, k, n),
            Err(s) => push_kv_str(&mut buf, k, s),
        }
    }
    buf
}

#[test]
fn all_eight_embedded_schemas_load_and_roundtrip_toml() {
    let file = EngineSchemasFile::built_in_default();
    assert_eq!(file.engines.len(), 8);
    for id in BUILTIN_SCHEMA_IDS {
        let eng = file
            .engines
            .get(id)
            .unwrap_or_else(|| panic!("missing built-in schema '{id}'"));
        assert_eq!(eng.schema_id, id);
    }

    let llama = &file.engines["llama_cpp"];
    assert!(llama.supports_rpc);
    assert!(llama.serve_subcommand.is_none());
    assert!(llama.find_option("flash_attn").is_some());

    let ik = &file.engines["ik_llama"];
    assert!(ik.supports_rpc);
    assert!(ik.serve_subcommand.is_none());

    for non_rpc in ["polystrata", "rustingstrata", "strata", "basalt", "maya"] {
        assert!(!file.engines[non_rpc].supports_rpc, "{non_rpc} must not support RPC");
    }

    let serialized = format_schemas_toml(&file).expect("serialize engine_schemas.toml");
    let reparsed = EngineSchemasFile::from_toml_str(&serialized).expect("reparse");
    assert_eq!(reparsed.engines.len(), 8);
    assert!(reparsed.engines["ik_llama"].serve_subcommand.is_none());
}

#[test]
fn rustingstrata_kv_mode_helper_distinguishes_unified_and_split() {
    let mut opts = BTreeMap::new();
    assert!(!rustingstrata_kv_is_separate(&opts));
    opts.insert("kv_mode".to_string(), "separate".to_string());
    assert!(rustingstrata_kv_is_separate(&opts));
    opts.insert("kv_mode".to_string(), "unified".to_string());
    assert!(!rustingstrata_kv_is_separate(&opts));
}

#[test]
fn gguf_reader_and_capability_detection_classify_dense_and_moe_models() {
    // 1. Dense pure-instruct GGUF
    let dense_bytes = make_gguf_header(&[
        ("general.architecture", Err("llama")),
        ("llama.block_count", Ok(32)),
        ("llama.context_length", Ok(32768)),
        ("llama.attention.head_count", Ok(32)),
        ("llama.attention.head_count_kv", Ok(8)),
        ("llama.embedding_length", Ok(4096)),
        ("tokenizer.chat_template", Err("{{ messages }}")),
    ]);
    let dense_info = probe_gguf_bytes(&dense_bytes, 4.5).expect("parse dense gguf");
    let dense_caps = detect_capabilities(&dense_info);
    assert!(dense_caps.known);
    assert!(!dense_caps.is_moe);
    assert!(!dense_caps.has_baked_mtp);
    assert!(!dense_caps.has_swa);
    assert!(!dense_caps.is_recurrent);
    assert_eq!(dense_caps.reasoning, ReasoningKind::None);
    assert!(!dense_caps.supports(CapReq::Moe));
    assert!(!dense_caps.supports(CapReq::Reasoning));

    // 2. Hybrid MoE + discrete reasoning effort + recurrent + baked MTP
    let moe_bytes = make_gguf_header(&[
        ("general.architecture", Err("qwen35moe")),
        ("qwen35moe.block_count", Ok(40)),
        ("qwen35moe.expert_count", Ok(256)),
        ("qwen35moe.nextn_predict_layers", Ok(1)),
        ("qwen35moe.attention.sliding_window", Ok(4096)),
        (
            "tokenizer.chat_template",
            Err("{% if reasoning_effort == 'low' or reasoning_effort == 'high' %}{% endif %}"),
        ),
    ]);
    let moe_info = probe_gguf_bytes(&moe_bytes, 18.0).expect("parse moe gguf");
    let moe_caps = detect_capabilities(&moe_info);
    assert!(moe_caps.supports(CapReq::Moe));
    assert!(moe_caps.supports(CapReq::BakedMtp));
    assert!(moe_caps.supports(CapReq::Swa));
    assert!(moe_caps.supports(CapReq::Recurrent));
    assert!(moe_caps.supports(CapReq::Reasoning));
    assert_eq!(
        moe_caps.narrowed_effort_choices(),
        Some(vec![
            "default".to_string(),
            "off".to_string(),
            "low".to_string(),
            "high".to_string(),
        ])
    );

    // 3. Unknown capabilities (non-GGUF) pass every predicate
    let unk = ModelCapabilities::unknown();
    assert!(unk.supports(CapReq::Moe));
    assert!(unk.supports(CapReq::Reasoning));
    assert!(unk.narrowed_effort_choices().is_none());

    // 4. Rejects non-GGUF magic
    assert!(probe_gguf_bytes(b"NOPE1234567890", 1.0).is_none());
}

#[test]
fn vram_estimator_computes_gpu_weights_kv_and_nkvo_ram_offload() {
    let info = GgufInfo {
        file_size_gb: 6.0,
        block_count: 32,
        embedding_length: 4096,
        head_count: 32,
        head_count_kv: 8,
        ..GgufInfo::default()
    };
    let on_gpu = estimate_vram(
        &info,
        &VramInput {
            ctx_size: 16384,
            parallel_slots: 1,
            ngl: 999,
            all_moe_cpu: false,
            n_cpu_moe: 0,
            moe_cache_mib: 0,
            n_cpu_ffn: 0,
            no_kv_offload: false,
            kv_k: "q8_0",
            kv_v: "q4_0",
        },
    )
    .expect("estimate on gpu");
    assert!(!on_gpu.kv_is_approx);
    assert!(on_gpu.kv_vram_gb > 0.1);
    assert!(on_gpu.total_vram_gb > 6.4);

    let cpu_kv = estimate_vram(
        &info,
        &VramInput {
            ctx_size: 16384,
            parallel_slots: 1,
            ngl: 999,
            all_moe_cpu: false,
            n_cpu_moe: 0,
            moe_cache_mib: 0,
            n_cpu_ffn: 0,
            no_kv_offload: true,
            kv_k: "q8_0",
            kv_v: "q4_0",
        },
    )
    .expect("estimate cpu kv");
    assert_eq!(cpu_kv.kv_vram_gb, 0.0);
    assert!(cpu_kv.ram_offload_gb >= on_gpu.kv_vram_gb - 0.001);
}