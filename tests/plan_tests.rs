use ai_control_center::config::{
    AppConfig, EngineFamily, EngineVersion, ModelGroup, ModelProfile, ProfileRpcPolicy,
    RoutingMode, RoutingSet, SwapGroup, SwapPeer,
};
use ai_control_center::plan::{
    DiffKind, PlanRequest, build_engine_plan, build_routing_set_ini, build_routing_set_yaml,
    compute_cli_diff, generate_manual_template, split_quoted_args,
    strip_offline_rpc_and_multi_gpu_flags, sync_simple_from_manual_flags,
};
use std::path::Path;

fn sample_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.paths.models_dir = Path::new("models").to_string_lossy().into_owned();
    cfg.paths.mmproj_dir = Path::new("mmproj").to_string_lossy().into_owned();
    cfg.paths.mtp_dir = Path::new("mtp").to_string_lossy().into_owned();
    cfg.engines = vec![
        EngineFamily {
            id: "llama_cpp".to_string(),
            name: "llama.cpp".to_string(),
            schema_id: "llama_cpp".to_string(),
            versions: vec![EngineVersion {
                id: "v1".to_string(),
                dir_path: Path::new("engines").join("llama").to_string_lossy().into_owned(),
                exe_name: "llama-server".to_string(),
                ..EngineVersion::default()
            }],
            ..EngineFamily::default()
        },
        EngineFamily {
            id: "ik_llama".to_string(),
            name: "ik_llama.cpp".to_string(),
            schema_id: "ik_llama".to_string(),
            versions: vec![EngineVersion {
                id: "v1".to_string(),
                dir_path: Path::new("engines").join("ik").to_string_lossy().into_owned(),
                exe_name: "llama-server".to_string(),
                ..EngineVersion::default()
            }],
            ..EngineFamily::default()
        },
        EngineFamily {
            id: "rusting".to_string(),
            name: "RustingStrata".to_string(),
            schema_id: "rustingstrata".to_string(),
            versions: vec![EngineVersion {
                id: "v1".to_string(),
                dir_path: Path::new("engines").join("rs").to_string_lossy().into_owned(),
                exe_name: "rustingstrata".to_string(),
                ..EngineVersion::default()
            }],
            ..EngineFamily::default()
        },
    ];
    cfg
}

#[test]
fn tokenizer_preserves_windows_paths_and_json_kwargs() {
    let raw = r#"-m "C:\AI\My Models\qwen.gguf" --chat-template-kwargs '{"enable_thinking":true}' -c 32768"#;
    let toks = split_quoted_args(raw);
    assert_eq!(
        toks,
        vec![
            "-m",
            r"C:\AI\My Models\qwen.gguf",
            "--chat-template-kwargs",
            r#"{"enable_thinking":true}"#,
            "-c",
            "32768",
        ]
    );
}

#[test]
fn llama_two_way_sync_handles_native_reasoning_effort_and_diff() {
    let cfg = sample_cfg();
    let mut prof = ModelProfile {
        engine_family_id: "llama_cpp".to_string(),
        engine_version_id: "v1".to_string(),
        model_rel_path: "qwen.gguf".to_string(),
        ctx_size: 65_536,
        reasoning_family: "effort3".to_string(),
        reasoning_mode: "high".to_string(),
        disable_cuda_pinned: true,
        ..ModelProfile::default()
    };
    prof.engine_opts.insert("ngl".to_string(), "999".to_string());
    prof.engine_opts
        .insert("cache_type_k".to_string(), "q8_0".to_string());

    let tpl = generate_manual_template(&cfg, &prof);
    assert!(tpl.contains("--reasoning-effort high"));
    assert!(tpl.contains("-ngl 999"));
    assert!(tpl.contains("-ctk q8_0"));

    // Reverse-sync edited native `--reasoning-effort=low` + unknown flag
    let mut parsed = ModelProfile {
        engine_family_id: "llama_cpp".to_string(),
        engine_version_id: "v1".to_string(),
        manual_flags: format!("{tpl} --reasoning-effort=low --custom-flag 42"),
        ..ModelProfile::default()
    };
    sync_simple_from_manual_flags(&cfg, &mut parsed);
    assert_eq!(parsed.reasoning_family, "effort3");
    assert_eq!(parsed.reasoning_mode, "low");
    assert_eq!(parsed.ctx_size, 65_536);
    assert_eq!(parsed.engine_opts.get("ngl").map(String::as_str), Some("999"));
    assert!(parsed.extra_args.contains("--custom-flag 42"));
    assert!(!parsed.extra_args.contains("--reasoning-effort"));

    // Diff detects changed option + removed env
    let plan_a = build_engine_plan(&cfg, &prof, PlanRequest::direct_preview("8080")).expect("plan_a");
    let mut prof_b = prof.clone();
    prof_b.ctx_size = 131_072;
    prof_b.disable_cuda_pinned = false;
    let plan_b = build_engine_plan(&cfg, &prof_b, PlanRequest::direct_preview("8080")).expect("plan_b");
    let diff = compute_cli_diff(&plan_b, &plan_a);
    assert!(diff.change_count >= 2);
    assert!(diff.tokens.iter().any(|(t, k)| t == "131072" && *k == DiffKind::Modified));
    assert!(diff.removed.iter().any(|r| r.contains("GGML_CUDA_NO_PINNED")));
}

#[test]
fn rustingstrata_split_kv_and_aux_paths_roundtrip_cross_platform() {
    let cfg = sample_cfg();
    let mut prof = ModelProfile {
        engine_family_id: "rusting".to_string(),
        engine_version_id: "v1".to_string(),
        model_rel_path: "qwen4.gguf".to_string(),
        ctx_size: 65_536,
        use_mmproj: true,
        mmproj_rel_path: "qwen4-mmproj.gguf".to_string(),
        use_mtp_draft: true,
        mtp_draft_rel_path: "qwen4-mtp.gguf".to_string(),
        ..ModelProfile::default()
    };
    prof.engine_opts.insert("kv_mode".to_string(), "separate".to_string());
    prof.engine_opts.insert("kv".to_string(), "q8".to_string());
    prof.engine_opts.insert("kv_k".to_string(), "q8".to_string());
    prof.engine_opts.insert("kv_v".to_string(), "q4".to_string());

    let plan = build_engine_plan(&cfg, &prof, PlanRequest::direct_preview("8080")).expect("plan");
    let joined = plan.args.join(" ");
    assert!(joined.contains("--k q8"));
    assert!(joined.contains("--v q4"));
    assert!(!joined.contains("--kv q8"));

    let expected_mm = Path::new("mmproj")
        .join("qwen4-mmproj.gguf")
        .to_string_lossy()
        .into_owned();
    let expected_mtp = Path::new("mtp")
        .join("qwen4-mtp.gguf")
        .to_string_lossy()
        .into_owned();
    assert!(plan.args.contains(&expected_mm));
    assert!(plan.args.contains(&expected_mtp));
}

#[test]
fn offline_rpc_guard_strips_multi_gpu_on_launch_but_preserves_manual_template() {
    let mut cfg = sample_cfg();
    cfg.secondary.enabled = true;
    cfg.secondary.host = "10.0.0.5".to_string();
    cfg.secondary.rpc_port = 50052;

    let prof = ModelProfile {
        engine_family_id: "ik_llama".to_string(),
        engine_version_id: "v1".to_string(),
        model_rel_path: "big.gguf".to_string(),
        use_rpc: true,
        extra_args: "-dev RPC0,CUDA0 -ts 36,64 -mg 1 --keep-me 7".to_string(),
        ..ModelProfile::default()
    };

    // Template keeps -dev / -ts / -mg intact
    let tpl = generate_manual_template(&cfg, &prof);
    assert!(tpl.contains("-dev RPC0,CUDA0"));
    assert!(tpl.contains("-ts 36,64"));

    // Launch with RPC offline strips --rpc + multi-GPU split flags, keeps --keep-me 7
    let offline = build_engine_plan(&cfg, &prof, PlanRequest::direct_launch("8080", Some(false)))
        .expect("offline plan");
    assert!(offline.rpc_endpoint.is_none());
    assert!(!offline.args.iter().any(|a| a == "--rpc" || a == "-dev" || a == "-ts" || a == "-mg"));
    assert!(offline.args.iter().any(|a| a == "--keep-me"));

    // Single local -dev CUDA0 stays intact
    let kept = strip_offline_rpc_and_multi_gpu_flags(&[
        "-dev".into(),
        "CUDA0".into(),
        "--rpc".into(),
        "10.0.0.5:50052".into(),
    ]);
    assert_eq!(kept, vec!["-dev", "CUDA0"]);
}

#[test]
fn swap_yaml_and_router_ini_honor_preload_ttl_dedup_groups_and_peers() {
    let mut cfg = sample_cfg();
    cfg.ui.auto_unload_enabled = true;
    cfg.ui.auto_unload_seconds = 720;
    cfg.secondary.enabled = true;
    cfg.secondary.host = "10.0.0.5".to_string();

    let local_p = ModelProfile {
        id: "p-local".to_string(),
        name: "Local Twin".to_string(),
        alias: "Qwen-Local".to_string(),
        model_rel_path: "qwen.gguf".to_string(),
        engine_family_id: "llama_cpp".to_string(),
        engine_version_id: "v1".to_string(),
        reasoning_family: "binary".to_string(),
        reasoning_mode: "on".to_string(),
        ..ModelProfile::default()
    };
    let rpc_p = ModelProfile {
        id: "p-rpc".to_string(),
        name: "RPC Primary".to_string(),
        alias: "Qwen-RPC".to_string(),
        model_rel_path: "qwen.gguf".to_string(),
        engine_family_id: "llama_cpp".to_string(),
        engine_version_id: "v1".to_string(),
        use_rpc: true,
        rpc_policy: Some(ProfileRpcPolicy::PairedFallback),
        paired_local_profile_id: "p-local".to_string(),
        ..ModelProfile::default()
    };

    cfg.groups = vec![ModelGroup {
        title: "Qwen".to_string(),
        subtitle: String::new(),
        profiles: vec![rpc_p, local_p],
    }];

    let set = RoutingSet {
        id: "daily".to_string(),
        name: "Daily".to_string(),
        mode: RoutingMode::LlamaSwap,
        profile_ids: vec!["p-rpc".to_string(), "p-local".to_string()],
        concurrent_groups: vec![SwapGroup {
            name: "main".to_string(),
            members: vec!["p-rpc".to_string()],
            ..SwapGroup::default()
        }],
        peers: vec![SwapPeer {
            enabled: true,
            name: "Remote".to_string(),
            proxy: "http://10.0.0.9:8080".to_string(),
            models: vec!["tiny-4b".to_string()],
            ..SwapPeer::default()
        }],
        ..RoutingSet::default()
    };

    // Offline -> both slots collapse to Qwen-Local cleanly without duplicate keys
    let yaml = build_routing_set_yaml(&cfg, &set, Some(false), None, false).expect("yaml");
    assert!(yaml.contains("ttl: 720"));
    assert!(yaml.contains("${PORT}"));
    assert!(yaml.contains("LLAMA_ARG_CHAT_TEMPLATE_KWARGS="));
    assert!(yaml.contains("      - 'LLAMA_ARG_CHAT_TEMPLATE_KWARGS="));
    assert!(yaml.contains("      - \"Qwen-Local\""));
    assert_eq!(yaml.matches("  \"Qwen-Local\":").count(), 1);
    assert!(!yaml.contains("  \"Qwen-RPC\":"));
    assert!(yaml.contains("groups:"));
    assert!(yaml.contains("peers:"));

    // INI places session 1st override at top
    let ini = build_routing_set_ini(&cfg, &set, Some(true), Some("p-local")).expect("ini");
    let pos_local = ini.find("[Qwen-Local]").expect("local ini");
    let pos_rpc = ini.find("[Qwen-RPC]").expect("rpc ini");
    assert!(pos_local < pos_rpc);
}