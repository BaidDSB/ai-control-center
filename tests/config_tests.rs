use ai_control_center::config::{
    AppConfig, EngineFamily, ModelGroup, ModelProfile, PortableProfileBundle, ProfileRpcPolicy,
    RoutingMode, RoutingSet, RpcBackendKind, SwapPeer, ThemeMode, extract_normalized_host,
    format_mm_ss, load_config, lookup_help, parse_help_markdown_str, parse_mm_ss,
    remove_routing_set_from_opencode, save_config, suggest_matching_aux_gguf,
    sync_routing_set_to_opencode,
};
use std::fs;
use std::path::PathBuf;

fn temp_test_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "acc_v2_{tag}_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn config_toml_roundtrips_and_clamps_selections() {
    let dir = temp_test_dir("roundtrip");
    let mut cfg = AppConfig::default();
    cfg.ui.theme_user_selected = true;
    cfg.ui.theme_mode = ThemeMode::WarmLight;
    cfg.ui.set_accent_for(ThemeMode::WarmLight, [10, 20, 30]);
    cfg.ui.auto_unload_seconds = 900;
    cfg.selected_group_idx = 99;

    save_config(&dir, &cfg).expect("save config.toml");
    let (loaded, note) = load_config(&dir, None, None);
    assert!(note.is_none());
    assert_eq!(loaded.ui.theme_mode, ThemeMode::WarmLight);
    assert_eq!(loaded.ui.accent_for(ThemeMode::WarmLight), [10, 20, 30]);
    assert_eq!(loaded.ui.effective_auto_unload_seconds(), 900);
    assert_eq!(loaded.selected_group_idx, 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mm_ss_timer_formats_and_parses_cleanly() {
    assert_eq!(format_mm_ss(600), "10:00");
    assert_eq!(format_mm_ss(65), "01:05");
    assert_eq!(parse_mm_ss("10:00"), Some(600));
    assert_eq!(parse_mm_ss("01:05"), Some(65));
    assert_eq!(parse_mm_ss("120"), Some(120));
    assert_eq!(parse_mm_ss("05:75"), None);
}

#[test]
#[allow(clippy::field_reassign_with_default)]
fn rpc_gating_allows_only_llama_cpp_and_ik_llama_when_use_rpc_enabled() {
    let mut cfg = AppConfig::default();
    cfg.engines = vec![
        EngineFamily {
            id: "llama_cpp".to_string(),
            schema_id: "llama_cpp".to_string(),
            ..EngineFamily::default()
        },
        EngineFamily {
            id: "ik_llama".to_string(),
            schema_id: "ik_llama".to_string(),
            ..EngineFamily::default()
        },
        EngineFamily {
            id: "rusting".to_string(),
            schema_id: "rustingstrata".to_string(),
            ..EngineFamily::default()
        },
        EngineFamily {
            id: "poly".to_string(),
            schema_id: "polystrata".to_string(),
            ..EngineFamily::default()
        },
    ];
    cfg.secondary.enabled = true;
    cfg.secondary.host = "127.0.0.1".to_string();

    let mut p = ModelProfile::default();
    p.engine_family_id = "llama_cpp".to_string();
    p.use_rpc = true;
    assert!(cfg.profile_needs_rpc(&p));
    assert_eq!(cfg.rpc_backend_for_profile(&p), RpcBackendKind::LlamaCpp);

    p.use_rpc = false;
    assert!(!cfg.profile_needs_rpc(&p));

    p.engine_family_id = "ik_llama".to_string();
    p.use_rpc = true;
    assert!(cfg.profile_needs_rpc(&p));
    assert_eq!(cfg.rpc_backend_for_profile(&p), RpcBackendKind::IkLlama);

    for non_rpc in ["rusting", "poly"] {
        p.engine_family_id = non_rpc.to_string();
        p.use_rpc = true;
        assert!(!cfg.profile_needs_rpc(&p));
    }
}

#[test]
#[allow(clippy::field_reassign_with_default)]
fn paired_fallback_resolves_local_twin_and_detects_rpc_peer_collision() {
    let mut cfg = AppConfig::default();
    cfg.secondary.enabled = true;
    cfg.secondary.host = "10.0.0.5".to_string();
    cfg.secondary.rpc_port = 50052;

    let mut local_twin = ModelProfile::default();
    local_twin.id = "qwen-local".to_string();
    local_twin.alias = "Qwen-Local".to_string();
    local_twin.use_rpc = false;

    let mut rpc_prof = ModelProfile::default();
    rpc_prof.id = "qwen-rpc".to_string();
    rpc_prof.alias = "Qwen-RPC".to_string();
    rpc_prof.use_rpc = true;
    rpc_prof.rpc_policy = Some(ProfileRpcPolicy::PairedFallback);
    rpc_prof.paired_local_profile_id = "qwen-local".to_string();

    cfg.groups = vec![ModelGroup {
        title: "Qwen".to_string(),
        subtitle: String::new(),
        profiles: vec![rpc_prof.clone(), local_twin],
    }];

    let (eff_on, ep_on, used_twin_on) = cfg.resolve_slot_profile(&rpc_prof, Some(true));
    assert_eq!(eff_on.id, "qwen-rpc");
    assert_eq!(ep_on.as_deref(), Some("10.0.0.5:50052"));
    assert!(!used_twin_on);

    let (eff_off, ep_off, used_twin_off) = cfg.resolve_slot_profile(&rpc_prof, Some(false));
    assert_eq!(eff_off.id, "qwen-local");
    assert!(ep_off.is_none());
    assert!(used_twin_off);

    let set = RoutingSet {
        id: "main".to_string(),
        name: "Main".to_string(),
        mode: RoutingMode::LlamaSwap,
        profile_ids: vec!["qwen-rpc".to_string()],
        peers: vec![SwapPeer {
            enabled: true,
            name: "LaptopPeer".to_string(),
            proxy: "http://10.0.0.5:8080".to_string(),
            ..SwapPeer::default()
        }],
        ..RoutingSet::default()
    };
    assert_eq!(cfg.detect_rpc_peer_collisions(&set).len(), 1);
    assert_eq!(extract_normalized_host("http://[::1]:8080/v1").as_deref(), Some("::1"));
}

#[test]
fn portable_profile_strips_paths_and_relinks_by_filename() {
    let mut prof = ModelProfile {
        name: "Qwen Coding".to_string(),
        model_rel_path: std::path::Path::new("sub")
            .join("Qwen4-35B-Q4.gguf")
            .to_string_lossy()
            .into_owned(),
        paired_local_profile_id: "old-local".to_string(),
        ..ModelProfile::default()
    };
    prof.mmproj_rel_path = std::path::Path::new("mm")
        .join("qwen4-mmproj.gguf")
        .to_string_lossy()
        .into_owned();

    let exported = PortableProfileBundle::to_portable_toml(&prof).expect("export");
    assert!(!exported.contains("old-local"));

    let target = std::path::Path::new("nested")
        .join("Qwen4-35B-Q4.gguf")
        .to_string_lossy()
        .into_owned();
    let imported =
        PortableProfileBundle::from_portable_toml(&exported, std::slice::from_ref(&target), ["qwen-coding"])
            .expect("import");
    assert_eq!(imported.model_rel_path, target);
    assert_eq!(imported.id, "qwen-coding-2");
}

#[test]
fn help_markdown_and_aux_gguf_matcher_work_cleanly() {
    let md = "<!-- @model: qwen4 | @engine: general -->\nGeneral note\n<!-- @model: qwen4 | @engine: rustingstrata -->\nUse threads 6\n";
    let map = parse_help_markdown_str(md);
    let sections = lookup_help(&map, "qwen4", "rustingstrata", "");
    assert_eq!(sections.len(), 2);

    let cands = vec![
        "gemma-mmproj-F16.gguf".to_string(),
        "qwen4-35b-mmproj-BF16.gguf".to_string(),
    ];
    let best = suggest_matching_aux_gguf("Qwen4-35B-UD-Q4_K_XL.gguf", &cands, true);
    assert_eq!(best.as_deref(), Some("qwen4-35b-mmproj-BF16.gguf"));
}

#[test]
fn opencode_sync_preserves_ui_order_and_existing_providers_and_unsyncs_cleanly() {
    let dir = temp_test_dir("opencode");
    let json_path = dir.join("opencode.json");
    fs::write(
        &json_path,
        "{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"provider\": {\n    \"local\": { \"name\": \"Keep Me\" }\n  }\n}\n",
    )
    .expect("seed opencode.json");

    let mut cfg = AppConfig::default();
    let p1 = ModelProfile {
        id: "p1".to_string(),
        name: "First Model".to_string(),
        alias: "first-model".to_string(),
        ..ModelProfile::default()
    };
    let p2 = ModelProfile {
        id: "p2".to_string(),
        name: "Second Model".to_string(),
        alias: "second-model".to_string(),
        ..ModelProfile::default()
    };
    cfg.groups = vec![ModelGroup {
        title: "Suite".to_string(),
        subtitle: String::new(),
        profiles: vec![p1, p2],
    }];
    let set = RoutingSet {
        id: "coding".to_string(),
        name: "Coding Stack".to_string(),
        profile_ids: vec!["p2".to_string(), "p1".to_string()],
        ..RoutingSet::default()
    };

    let key = sync_routing_set_to_opencode(&json_path, &cfg, &set).expect("sync");
    assert_eq!(key, "acc-coding-stack");
    let after_sync = fs::read_to_string(&json_path).expect("read synced");
    assert!(after_sync.contains("\"local\""));
    let pos_second = after_sync.find("\"second-model\"").expect("second-model");
    let pos_first = after_sync.find("\"first-model\"").expect("first-model");
    assert!(pos_second < pos_first, "must preserve UI order");

    let removed = remove_routing_set_from_opencode(&json_path, &set).expect("unsync");
    assert!(removed);
    let after_remove = fs::read_to_string(&json_path).expect("read unsynced");
    assert!(after_remove.contains("\"local\""));
    assert!(!after_remove.contains("acc-coding-stack"));

    let _ = fs::remove_dir_all(&dir);
}