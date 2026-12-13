#![allow(clippy::field_reassign_with_default)]

use ai_control_center::config::{
    compute_cli_diff, get_engine_schema, rustingstrata_kv_is_separate, split_cli_tokens,
    EnginePreset, EngineSchemasFile, ModelGroup, ModelProfile, NodeRole, RoutingSet, StackConfig,
    SwapGroup, SwapPeer, ThemeMode, ALL_ENGINE_SCHEMAS,
};
use ai_control_center::AppPatch;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn sample_models_dir() -> String {
    PathBuf::from("models").to_string_lossy().to_string()
}

#[test]
fn app_version_reflects_cargo_pkg_version() {
    let patch = AppPatch::default();
    assert_eq!(
        patch.effective_version(),
        concat!("v", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn theme_mode_follows_system_until_overridden_and_preserves_per_theme_accents() {
    let mut cfg = StackConfig::default();
    assert!(!cfg.theme_user_override);
    assert_eq!(cfg.effective_theme_mode(true), ThemeMode::Light);
    assert_eq!(cfg.effective_theme_mode(false), ThemeMode::OledBlack);

    cfg.set_accent_for_theme(ThemeMode::OledBlack, [16, 185, 129]);
    cfg.set_accent_for_theme(ThemeMode::Light, [217, 119, 6]);
    assert_eq!(cfg.accent_for_theme(ThemeMode::OledBlack), [16, 185, 129]);
    assert_eq!(cfg.accent_for_theme(ThemeMode::Light), [217, 119, 6]);

    cfg.theme_user_override = true;
    cfg.theme_mode = ThemeMode::Grey;
    assert_eq!(cfg.effective_theme_mode(true), ThemeMode::Grey);
    assert_eq!(cfg.effective_theme_mode(false), ThemeMode::Grey);
}

#[test]
fn config_v3_round_trip_preserves_legacy_and_v1_7_fields() {
    let mut cfg = StackConfig::default();
    cfg.theme_user_override = false;
    cfg.secondary_node.host = "10.0.0.25".to_string();
    cfg.secondary_node.rpc_port = 50052;
    cfg.secondary_node.peer_port = 8080;
    cfg.engine_families.clear();
    cfg.saved_engines.push(EnginePreset {
        label: "RustingStrata".to_string(),
        engine_kind: "custom".to_string(),
        dir_path: PathBuf::from("engines")
            .join("rustingstrata")
            .to_string_lossy()
            .to_string(),
        exe_name: "rustingstrata".to_string(),
        default_args: String::new(),
        color_rgb: Some([249, 115, 22]),
    });
    cfg.ensure_engine_families_migrated();

    let raw = toml::to_string_pretty(&cfg).expect("serialize StackConfig");
    let loaded: StackConfig = toml::from_str(&raw).expect("deserialize StackConfig");
    assert_eq!(loaded.secondary_node.host, "10.0.0.25");
    assert_eq!(loaded.secondary_node.rpc_port, 50052);
    assert!(!loaded.theme_user_override);
    assert!(loaded
        .engine_families
        .iter()
        .any(|f| f.schema_id == "rustingstrata"));
}

#[test]
fn all_eight_engine_schemas_exist_and_round_trip_external_toml() {
    let expected = [
        "llama_cpp",
        "ik_llama",
        "polystrata",
        "rustingstrata",
        "strata",
        "basalt",
        "maya",
        "generic_custom",
    ];
    for id in expected {
        let s = get_engine_schema(id);
        assert_eq!(s.schema_id, id, "missing built-in schema '{id}'");
    }
    assert_eq!(ALL_ENGINE_SCHEMAS.len(), expected.len());

    let built_in = EngineSchemasFile::built_in_default();
    let raw = built_in.to_pretty_toml().expect("serialize engine_schemas.toml");
    let parsed: EngineSchemasFile = toml::from_str(&raw).expect("parse engine_schemas.toml");
    assert_eq!(parsed.schema_version, built_in.schema_version);
    assert_eq!(parsed.engines.len(), built_in.engines.len());
}

#[test]
fn llama_cli_builder_two_way_sync_and_diff_contract() {
    let models_dir = sample_models_dir();
    let mut prof = ModelProfile::default();
    prof.single.model_rel_path = "demo-q4.gguf".to_string();
    prof.single.alias = "demo-4b".to_string();
    prof.single.ctx_size = 32768;
    prof.single.fit_mode = "off".to_string();

    let args = prof.build_args_with_port(&models_dir, "${PORT}");
    assert!(args.iter().any(|a| a == "-c"));
    assert!(args.iter().any(|a| a == "32768"));
    assert!(args.iter().any(|a| a == "${PORT}"));

    let seeded = prof.seed_advanced_flags_from_simple(&models_dir);
    assert!(!seeded.trim().is_empty());
    assert!(seeded.contains("-c"));

    let saved = prof.clone();
    prof.use_manual_flags = true;
    prof.manual_flags = "-m {model} -c 65536 --host {host} --port {port}".to_string();
    prof.sync_simple_from_manual_flags(&models_dir);
    assert_eq!(prof.single.ctx_size, 65536);

    let diff = compute_cli_diff(&prof, &saved, &models_dir);
    assert!(diff.change_count > 0);
}

#[test]
fn rustingstrata_kv_mode_contract_separates_unified_and_split_kv() {
    let mut opts = BTreeMap::new();
    assert!(!rustingstrata_kv_is_separate(&opts));
    opts.insert("kv_mode".to_string(), "separate".to_string());
    opts.insert("kv_k".to_string(), "q8".to_string());
    opts.insert("kv_v".to_string(), "q4".to_string());
    assert!(rustingstrata_kv_is_separate(&opts));

    opts.insert("kv_mode".to_string(), "unified".to_string());
    assert!(!rustingstrata_kv_is_separate(&opts));
}

#[test]
fn routing_set_yaml_and_ini_and_rpc_peer_collision_contract() {
    let mut cfg = StackConfig::default();
    cfg.models_dir = sample_models_dir();
    cfg.secondary_node.enabled = true;
    cfg.secondary_node.role = NodeRole::Primary;
    cfg.secondary_node.host = "10.0.0.42".to_string();
    cfg.secondary_node.rpc_port = 50052;
    cfg.secondary_node.peer_port = 8080;

    let mut p1 = ModelProfile::default();
    p1.id = "p-main".to_string();
    p1.name = "Main 4B".to_string();
    p1.single.alias = "main-4b".to_string();
    p1.single.model_rel_path = "main-4b.gguf".to_string();
    p1.single.ctx_size = 16384;
    p1.single.use_rpc = true;

    let mut p2 = ModelProfile::default();
    p2.id = "p-aux".to_string();
    p2.name = "Aux 4B".to_string();
    p2.single.alias = "aux-4b".to_string();
    p2.single.model_rel_path = "aux-4b.gguf".to_string();

    cfg.groups = vec![ModelGroup {
        model_title: "Demo Family".to_string(),
        subtitle: "Contract Test".to_string(),
        profiles: vec![p1.clone(), p2.clone()],
    }];

    let set = RoutingSet {
        id: "set-main".to_string(),
        name: "Main".to_string(),
        description: "Contract routing set".to_string(),
        mode: "llama_swap".to_string(),
        no_models_autoload: false,
        profile_ids: vec![p1.id.clone(), p2.id.clone()],
        peers: vec![SwapPeer {
            enabled: true,
            name: "secondary".to_string(),
            proxy: "http://10.0.0.42:8080".to_string(),
            api_key: String::new(),
            models: vec!["remote-4b".to_string()],
        }],
        concurrent_groups: vec![SwapGroup {
            name: "keep-warm".to_string(),
            swap: false,
            exclusive: false,
            persistent: true,
            members: vec![p1.id.clone()],
        }],
    };

    let collisions = cfg.detect_rpc_peer_collisions(&set);
    assert!(
        !collisions.is_empty(),
        "expected RPC + Peer same-host collision warning"
    );

    let yaml = cfg.build_routing_set_yaml_with_options(&set, Some(true), Some(&p2.id));
    assert!(yaml.contains("models:"));
    assert!(yaml.contains("${PORT}"));
    assert!(yaml.contains("peers:"));
    assert!(yaml.contains("remote-4b"));
    assert!(yaml.contains("groups:"));
    assert!(yaml.contains("keep-warm"));
    assert!(yaml.contains("aux-4b"));

    let ini = cfg.build_routing_set_ini_with_options(&set, Some(false), None);
    assert!(ini.contains("[main-4b]"));
    assert!(ini.contains("[aux-4b]"));
}

#[test]
fn portable_profile_toml_and_cli_tokenizer_contract() {
    let tokens = split_cli_tokens(r#"-m "path with spaces/a.gguf" -c 32768 --jinja"#);
    assert_eq!(
        tokens,
        vec!["-m", "path with spaces/a.gguf", "-c", "32768", "--jinja"]
    );

    let mut prof = ModelProfile::default();
    prof.name = "Portable Test".to_string();
    prof.single.model_rel_path = "subdir/model-q4.gguf".to_string();
    prof.single.ctx_size = 24576;

    let raw = prof.to_portable_toml().expect("export portable profile");
    let imported =
        ModelProfile::from_portable_toml(&raw, &["found/model-q4.gguf".to_string()])
            .expect("import portable profile");
    assert_eq!(imported.single.ctx_size, 24576);
    assert_eq!(imported.single.model_rel_path, "found/model-q4.gguf");
}

#[test]
fn ik_llama_schema_supports_rpc_and_verified_flags_contract() {
    use ai_control_center::config::RpcBackendKind;

    let ik = get_engine_schema("ik_llama");
    assert!(ik.supports_rpc);

    let mut cfg = StackConfig::default();
    cfg.models_dir = sample_models_dir();
    cfg.secondary_node.enabled = true;
    cfg.secondary_node.host = "10.0.0.50".to_string();
    cfg.secondary_node.rpc_port = 50052;
    cfg.secondary_node.rpc_server_exe = "ggml-rpc-server.exe".to_string();
    cfg.secondary_node.ik_rpc_server_exe = "rpc-server.exe".to_string();
    assert_eq!(
        cfg.secondary_node.available_rpc_backends(),
        vec![RpcBackendKind::LlamaCpp, RpcBackendKind::IkLlama]
    );

    let mut prof = ModelProfile::default();
    prof.single.model_rel_path = "moe-model.gguf".to_string();
    prof.single.ctx_size = 16384;
    prof.single.use_rpc = true;
    prof.single.engine_opts.insert("flash_attn".to_string(), "on".to_string());
    prof.single.engine_opts.insert("run_time_repack".to_string(), "true".to_string());

    let args = prof.build_schema_args_with_rpc(
        ik,
        cfg.model_dirs(),
        "8080",
        Some("10.0.0.50:50052"),
        &[],
    );
    assert!(args.windows(2).any(|w| w == ["--rpc", "10.0.0.50:50052"]));
    assert!(args.windows(2).any(|w| w == ["-fa", "on"]));
    assert!(args.iter().any(|a| a == "-rtr"));
    assert!(!args.iter().any(|a| a == "-fmoe"));

    // Offline Auto fallback (resolved_rpc = None) must never emit --rpc even if legacy engine_opts["rpc"] exists
    prof.single.engine_opts.insert("rpc".to_string(), "10.0.0.50:50052".to_string());
    let local_args = prof.build_schema_args_with_rpc(ik, cfg.model_dirs(), "8080", None, &[]);
    assert!(!local_args.iter().any(|a| a == "--rpc"));
}
#[test]
fn v1_8_engine_schemas_v13_capability_predicates_filter_dense_instruct_and_unknown_models() {
    use ai_control_center::config::{
        EngineSchemasFile, LiveEngineOption, LiveEngineSchema, ModelCapabilities, ReasoningKind,
    };

    let built_in = EngineSchemasFile::built_in_default();
    assert_eq!(built_in.schema_version, 13);

    // Round-trip through TOML preserves requires_model_cap
    let toml_text = built_in.to_pretty_toml().expect("serialize v13 schemas");
    assert!(toml_text.contains("requires_model_cap = \"moe\""));
    assert!(toml_text.contains("requires_model_cap = \"reasoning\""));
    let reparsed: EngineSchemasFile = toml::from_str(&toml_text).expect("reparse v13 schemas");
    assert_eq!(reparsed.schema_version, 13);

    let dense_instruct = ModelCapabilities {
        probed: true,
        reasoning: ReasoningKind::None,
        is_moe: false,
        has_baked_mtp: false,
        has_swa: false,
        is_recurrent: false,
    };
    let moe_reasoning = ModelCapabilities {
        probed: true,
        reasoning: ReasoningKind::EffortDiscrete(vec![
            "low".to_string(),
            "medium".to_string(),
            "high".to_string(),
        ]),
        is_moe: true,
        has_baked_mtp: true,
        has_swa: true,
        is_recurrent: true,
    };
    let unknown_non_gguf = ModelCapabilities::unknown();

    let ik = reparsed.engines.get("ik_llama").expect("ik_llama schema");
    fn find_opt<'a>(eng: &'a LiveEngineSchema, key: &str) -> &'a LiveEngineOption {
        eng.sections
            .iter()
            .flat_map(|s| s.options.iter())
            .find(|o| o.key == key)
            .unwrap_or_else(|| panic!("missing option {key}"))
    }

    let cmoe = find_opt(ik, "cpu_moe");
    let r_eff = find_opt(ik, "reasoning_effort");
    assert!(!cmoe.is_visible_for_caps(&dense_instruct, false));
    assert!(cmoe.is_visible_for_caps(&dense_instruct, true)); // Show All escape hatch
    assert!(cmoe.is_visible_for_caps(&moe_reasoning, false));
    assert!(cmoe.is_visible_for_caps(&unknown_non_gguf, false));

    assert!(!r_eff.is_visible_for_caps(&dense_instruct, false));
    assert!(r_eff.is_visible_for_caps(&dense_instruct, true));
    assert!(r_eff.is_visible_for_caps(&moe_reasoning, false));
    assert!(r_eff.is_visible_for_caps(&unknown_non_gguf, false));

    let rs = reparsed
        .engines
        .get("rustingstrata")
        .expect("rustingstrata schema");
    let rs_mtp = find_opt(rs, "mtp");
    let rs_think = find_opt(rs, "think");
    assert!(!rs_mtp.is_visible_for_caps(&dense_instruct, false));
    assert!(rs_mtp.is_visible_for_caps(&moe_reasoning, false));
    assert!(!rs_think.is_visible_for_caps(&dense_instruct, false));
    assert!(rs_think.is_visible_for_caps(&unknown_non_gguf, false));
}

#[test]
fn v1_8_llama_args_and_manual_sync_roundtrip_high_discrete_effort() {
    use ai_control_center::config::{ModelDirs, ModelProfile};

    let mut prof = ModelProfile::default();
    prof.single.model_rel_path = "Qwen4-35B.gguf".to_string();
    prof.single.reasoning_family = "effort3".to_string();
    prof.single.reasoning_mode = "high".to_string();

    let dirs = ModelDirs::from_models_only(r"C:\Models");
    let args = prof
        .single
        .build_cli_args_with_dirs(dirs, "127.0.0.1", "8080", None);
    let joined = args.join(" ");
    assert!(joined.contains(r#"{"reasoning_effort":"high"}"#), "got: {joined}");

    prof.manual_flags = prof.generate_manual_template_with_dirs(dirs, None);
    prof.single.reasoning_family = "none".to_string();
    prof.single.reasoning_mode = "off".to_string();
    prof.sync_simple_from_manual_flags_with_dirs(dirs);
    assert_eq!(prof.single.reasoning_family, "effort3");
    assert_eq!(prof.single.reasoning_mode, "high");
}
#[test]
fn v1_8_manual_sync_parses_native_reasoning_effort_flag() {
    use ai_control_center::config::{ModelDirs, ModelProfile};

    let dirs = ModelDirs::from_models_only(r"C:\Models");
    let mut prof = ModelProfile::default();
    prof.single.model_rel_path = "Qwen4-35B.gguf".to_string();
    prof.manual_flags =
        "-m {model} -c 32768 --reasoning-effort high --host {host} --port {port}".to_string();

    prof.sync_simple_from_manual_flags_with_dirs(dirs);
    assert_eq!(prof.single.reasoning_family, "effort3");
    assert_eq!(prof.single.reasoning_mode, "high");
    assert!(!prof.single.extra_args.contains("--reasoning-effort"));

    prof.manual_flags =
        "-m {model} -c 32768 --reasoning-effort=off --host {host} --port {port}".to_string();
    prof.sync_simple_from_manual_flags_with_dirs(dirs);
    assert_eq!(prof.single.reasoning_family, "effort3");
    assert_eq!(prof.single.reasoning_mode, "off");
}

#[test]
fn v1_8_offline_rpc_fallback_strips_multi_gpu_flags_across_simple_manual_ini_and_schema() {
    use ai_control_center::config::{get_engine_schema, ModelDirs, ModelProfile};

    let dirs = ModelDirs::from_models_only(r"C:\Models");
    let mut prof = ModelProfile::default();
    prof.single.model_rel_path = "BigMoE.gguf".to_string();
    prof.single.use_rpc = true;
    prof.single.extra_args = "-dev RPC0,CUDA0 -ts 26,74 -mg 1 --custom-keep 42".to_string();

    // 1. Online RPC keeps all multi-GPU flags intact
    let online = prof
        .single
        .build_cli_args_with_dirs(dirs, "127.0.0.1", "8080", Some("10.0.0.20:50052"))
        .join(" ");
    assert!(online.contains("--rpc 10.0.0.20:50052"), "got: {online}");
    assert!(online.contains("-dev RPC0,CUDA0"), "got: {online}");
    assert!(online.contains("-ts 26,74"), "got: {online}");
    assert!(online.contains("-mg 1"), "got: {online}");

    // 2. Offline fallback (use_rpc = true, resolved_rpc = None) strips -dev RPC0,CUDA0, -ts, -mg
    let offline = prof
        .single
        .build_cli_args_with_dirs(dirs, "127.0.0.1", "8080", None)
        .join(" ");
    assert!(!offline.contains("--rpc"), "got: {offline}");
    assert!(!offline.contains("-dev"), "got: {offline}");
    assert!(!offline.contains("-ts"), "got: {offline}");
    assert!(!offline.contains("-mg"), "got: {offline}");
    assert!(offline.contains("--custom-keep 42"), "got: {offline}");

    // 3. Manual template generation ({port}) preserves multi-GPU flags for editing
    let tpl = prof.generate_manual_template_with_dirs(dirs, None);
    assert!(tpl.contains("-dev RPC0,CUDA0"), "got: {tpl}");
    assert!(tpl.contains("-ts 26,74"), "got: {tpl}");

    // 4. Advanced manual mode offline launch strips --rpc + multi-GPU flags
    prof.manual_flags =
        "-m {model} --rpc 10.0.0.20:50052 --device=RPC0,CUDA0 --tensor-split=26,74 --main-gpu=1 --custom-keep 99 --port {port}"
            .to_string();
    let man_off = prof
        .build_manual_args_with_dirs(dirs, "127.0.0.1", "8080", None)
        .join(" ");
    assert!(!man_off.contains("--rpc"), "got: {man_off}");
    assert!(!man_off.contains("--device"), "got: {man_off}");
    assert!(!man_off.contains("--tensor-split"), "got: {man_off}");
    assert!(!man_off.contains("--main-gpu"), "got: {man_off}");
    assert!(man_off.contains("--custom-keep 99"), "got: {man_off}");

    // 5. models.ini offline fallback strips multi-GPU lines
    let ini_off = prof.single.build_ini_section_with_dirs(dirs, "bigmoe", None);
    assert!(!ini_off.contains("dev ="), "got: {ini_off}");
    assert!(!ini_off.contains("ts ="), "got: {ini_off}");
    assert!(!ini_off.contains("mg ="), "got: {ini_off}");
    assert!(ini_off.contains("custom-keep = 42"), "got: {ini_off}");

    // 6. ik_llama schema engine strips tensor_split (-ts) and -dev RPC0,CUDA0 on offline fallback
    let ik_schema = get_engine_schema("ik_llama");
    let mut ik_prof = ModelProfile::default();
    ik_prof.single.model_rel_path = "BigMoE.gguf".to_string();
    ik_prof.single.use_rpc = true;
    ik_prof
        .single
        .engine_opts
        .insert("tensor_split".to_string(), "26,74".to_string());
    ik_prof.single.extra_args = "-dev RPC0,CUDA0 --custom-ik 7".to_string();

    let ik_off = ik_prof
        .build_schema_args_with_rpc(ik_schema, dirs, "8080", None, &[])
        .join(" ");
    assert!(!ik_off.contains("-ts"), "got: {ik_off}");
    assert!(!ik_off.contains("-dev"), "got: {ik_off}");
    assert!(ik_off.contains("--custom-ik 7"), "got: {ik_off}");

    // 7. Non-RPC local dual-GPU profile keeps -ts and -mg untouched
    let mut local_dual = ModelProfile::default();
    local_dual.single.model_rel_path = "LocalDual.gguf".to_string();
    local_dual.single.use_rpc = false;
    local_dual.single.extra_args = "-ts 50,50 -mg 0".to_string();
    let local_cmd = local_dual
        .single
        .build_cli_args_with_dirs(dirs, "127.0.0.1", "8080", None)
        .join(" ");
    assert!(local_cmd.contains("-ts 50,50"), "got: {local_cmd}");
    assert!(local_cmd.contains("-mg 0"), "got: {local_cmd}");
}
#[cfg(feature = "plus")]
#[test]
fn v1_8_secondary_control_server_wakes_on_auto_rpc_and_standby_posts() {
    use ai_control_center::config::{RpcBackendKind, SecondaryMode};
    use ai_control_center::runtime::{
        NodeControlAction, SecondaryControlServer, SecondaryControlState,
        post_secondary_mode, post_secondary_rpc_lock,
    };
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    let state = Arc::new(Mutex::new(SecondaryControlState {
        auth_token: "test-secret-token".to_string(),
        ..Default::default()
    }));
    if let Ok(mut st) = state.lock() {
        st.status.mode = SecondaryMode::Standby;
        st.status.available_rpc_backends = vec!["llama_cpp".to_string(), "ik_llama".to_string()];
    }

    let wake_count = Arc::new(AtomicUsize::new(0));
    let wake_bg = Arc::clone(&wake_count);
    let mut srv = SecondaryControlServer::start_with_wake(
        "127.0.0.1",
        0,
        Arc::clone(&state),
        Some(Arc::new(move || {
            wake_bg.fetch_add(1, Ordering::SeqCst);
        })),
    )
    .expect("start secondary server");
    let port = srv.bound_port();

    // 1. Standby -> ik_llama RPC wakes Secondary immediately
    let (c1, _) = post_secondary_mode(
        "127.0.0.1",
        port,
        "test-secret-token",
        "/mode/rpc",
        Some(r#"{"backend":"ik_llama"}"#),
        1000,
    )
    .expect("post /mode/rpc");
    assert_eq!(c1, 200);
    assert_eq!(wake_count.load(Ordering::SeqCst), 1);

    // 2. Lock -> unlock -> Standby wakes Secondary again
    let locked_now = post_secondary_rpc_lock("127.0.0.1", port, "test-secret-token", true, 10, 1000)
        .expect("lock");
    assert!(locked_now);
    let locked_after = post_secondary_rpc_lock("127.0.0.1", port, "test-secret-token", false, 10, 1000)
        .expect("unlock");
    assert!(!locked_after);
    let (c4, _) = post_secondary_mode(
        "127.0.0.1",
        port,
        "test-secret-token",
        "/mode/standby",
        None,
        1000,
    )
    .expect("post /mode/standby");
    assert_eq!(c4, 200);
    assert!(wake_count.load(Ordering::SeqCst) >= 4);

    let actions: Vec<NodeControlAction> = state
        .lock()
        .unwrap()
        .pending_actions
        .drain(..)
        .collect();
    assert_eq!(
        actions,
        vec![
            NodeControlAction::SetRpc {
                backend: Some(RpcBackendKind::IkLlama)
            },
            NodeControlAction::SetStandby,
        ]
    );
    srv.stop();
}

#[test]
fn v19_global_auto_unload_timer_controls_swap_ttl() {
    let mut cfg = ai_control_center::config::StackConfig::default();
    assert!(cfg.auto_unload_enabled);
    assert_eq!(cfg.auto_unload_seconds, 600);

    let set = cfg.routing_sets[0].clone();
    assert!(cfg.build_routing_set_yaml(&set).contains("    ttl: 600\n"));

    cfg.auto_unload_seconds = 7 * 60 + 45;
    assert!(cfg.build_routing_set_yaml(&set).contains("    ttl: 465\n"));

    cfg.auto_unload_enabled = false;
    assert!(!cfg.build_routing_set_yaml(&set).contains("    ttl:"));
}

#[test]
fn v19_live_speed_tracker_parses_console_and_slots_and_locks_last_turn() {
    use ai_control_center::runtime::{
        parse_llama_slots_json, InferencePhase, LiveSpeedTracker,
    };

    let mut tr = LiveSpeedTracker::default();
    assert!(tr.feed_line(
        "llama_perf_context_print: prompt eval time = 400.00 ms / 128 tokens (3.12 ms per token, 320.00 tokens per second)"
    ));
    assert!(tr.feed_line(
        "llama_perf_context_print:        eval time = 2000.00 ms / 120 runs (16.67 ms per token, 60.00 tokens per second)"
    ));
    let snap = tr.snapshot();
    assert_eq!(snap.phase, InferencePhase::Idle);
    assert!((snap.pp_tok_s.unwrap() - 320.0).abs() < 0.2);
    assert!((snap.tg_tok_s.unwrap() - 60.0).abs() < 0.2);

    let slots = parse_llama_slots_json(
        r#"[{"id":0,"is_processing":true,"n_past":512,"next_token":[{"n_decoded":45}],"timings":{"prompt_per_second":350.5,"predicted_per_second":58.4}}]"#,
    )
    .expect("valid slots json");
    tr.update_from_slots(&slots, std::time::Instant::now());
    let live = tr.snapshot();
    assert_eq!(live.phase, InferencePhase::Generating);
    assert!((live.tg_tok_s.unwrap() - 58.4).abs() < 0.1);
}

#[test]
fn v19_opencode_sync_preserves_ui_order_and_unsync_cleans_only_target() {
    use ai_control_center::config::{
        remove_routing_set_from_opencode_json, sync_routing_set_to_opencode_json, ModelProfile,
        RoutingSet, StackConfig,
    };

    let mut cfg = StackConfig {
        server_host: "127.0.0.1".to_string(),
        server_port: 8080,
        ..StackConfig::default()
    };
    let mut p1 = ModelProfile {
        id: "z-first".to_string(),
        name: "Z First".to_string(),
        ..ModelProfile::default()
    };
    p1.single.alias = "Z-Model".to_string();
    let mut p2 = ModelProfile {
        id: "a-second".to_string(),
        name: "A Second".to_string(),
        ..ModelProfile::default()
    };
    p2.single.alias = "A-Model".to_string();
    cfg.groups[0].profiles = vec![p1, p2];

    let set = RoutingSet {
        id: "work-set".to_string(),
        name: "Work Bench".to_string(),
        description: String::new(),
        mode: "llama_swap".to_string(),
        no_models_autoload: false,
        profile_ids: vec!["z-first".to_string(), "a-second".to_string()],
        peers: Vec::new(),
        concurrent_groups: Vec::new(),
    };

    let base = r#"{"$schema":"https://opencode.ai/config.json","provider":{"other":{"name":"Keep"}}}"#;
    let (synced, key, count) =
        sync_routing_set_to_opencode_json(Some(base), &cfg, &set).expect("sync ok");
    assert_eq!(key, "work-bench");
    assert_eq!(count, 2);
    assert!(synced.find("\"Z-Model\":").unwrap() < synced.find("\"A-Model\":").unwrap());
    assert!(synced.contains("\"other\":"));

    let (removed_json, _, removed) =
        remove_routing_set_from_opencode_json(&synced, &set).expect("remove ok");
    assert!(removed);
    assert!(!removed_json.contains("\"work-bench\":"));
    assert!(removed_json.contains("\"other\":"));
}

#[cfg(feature = "plus")]
#[test]
fn v19_secondary_peer_speed_roundtrips_with_legacy_compat() {
    use ai_control_center::config::SecondaryMode;
    use ai_control_center::runtime::{InferencePhase, NodeStatusPayload};

    let payload = NodeStatusPayload {
        mode: SecondaryMode::Peer,
        vram_used_mib: 3100,
        vram_total_mib: 4096,
        llm_vram_mib: 2650,
        gen_state: "generating".to_string(),
        pp_tok_x10: Some(2845),
        tg_tok_x10: Some(512),
        ..NodeStatusPayload::default()
    };
    let json = payload.to_json();
    let decoded = NodeStatusPayload::from_json(&json).expect("roundtrip ok");
    assert_eq!(decoded, payload);
    let sp = decoded.peer_speed_snapshot();
    assert_eq!(sp.phase, InferencePhase::Generating);
    assert!((sp.pp_tok_s.unwrap() - 284.5).abs() < 0.1);
    assert!((sp.tg_tok_s.unwrap() - 51.2).abs() < 0.1);
}

#[test]
fn v19_llm_vram_descendant_pid_tree_walks_nested_children() {
    use ai_control_center::runtime::{collect_descendant_pids, parse_nvidia_smi_apps_csv};

    // llama-swap (100) -> wrapper (200) -> llama-server (300); unrelated app (999)
    let edges = vec![(100, 1), (200, 100), (300, 200), (999, 1)];
    let tree = collect_descendant_pids(&[100], &edges);
    assert!(tree.contains(&100));
    assert!(tree.contains(&200));
    assert!(tree.contains(&300));
    assert!(!tree.contains(&999));

    let csv = "300, 5400\n999, 750\n";
    assert_eq!(parse_nvidia_smi_apps_csv(csv, &tree), 5400);
}

#[test]
#[allow(clippy::field_reassign_with_default)]
fn v19_rpc_gating_allows_only_llama_cpp_and_ik_llama_when_use_rpc_enabled() {
    use ai_control_center::config::{ModelProfile, RpcBackendKind, StackConfig};

    let cfg = StackConfig::default();

    let mut llama_rpc = ModelProfile::default();
    llama_rpc.engine_kind = "llama_cpp".to_string();
    llama_rpc.engine_label = "llama.cpp".to_string();
    llama_rpc.single.use_rpc = true;
    assert!(cfg.profile_needs_rpc(&llama_rpc));
    assert_eq!(cfg.rpc_backend_for_profile(&llama_rpc), RpcBackendKind::LlamaCpp);

    llama_rpc.single.use_rpc = false;
    assert!(!cfg.profile_needs_rpc(&llama_rpc));

    let mut ik_rpc = ModelProfile::default();
    ik_rpc.engine_kind = "custom".to_string();
    ik_rpc.engine_label = "ik_llama".to_string();
    ik_rpc.single.use_rpc = true;
    assert!(cfg.profile_needs_rpc(&ik_rpc));
    assert_eq!(cfg.rpc_backend_for_profile(&ik_rpc), RpcBackendKind::IkLlama);

    ik_rpc.single.use_rpc = false;
    assert!(!cfg.profile_needs_rpc(&ik_rpc));

    for (label, exe) in [
        ("RustingStrata", "rustingstrata.exe"),
        ("PolyStrata", "strata.exe"),
        ("Strata", "strata.exe"),
        ("Basalt", "basalt.exe"),
        ("Project Maya", "START-MAYA.bat"),
    ] {
        let mut p = ModelProfile::default();
        p.engine_kind = "custom".to_string();
        p.engine_label = label.to_string();
        p.engine_exe_override = exe.to_string();
        p.single.use_rpc = true; // even if stale use_rpc=true exists in config
        assert!(
            !cfg.profile_needs_rpc(&p),
            "non-RPC engine '{label}' must never trigger RPC"
        );
    }
}