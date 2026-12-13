use ai_control_center::config::SecondaryNodeConfig;
use ai_control_center::runtime::{build_rpc_server_args, parse_probed_flags_from_help};
use ai_control_center::workers::{
    PipeStreamKind, ProbeCmd, ProbeEvent, ProbeWorker, ProcessEvent, ProcessSupervisor,
    TelemetryTarget, TelemetryWorker,
};
use std::time::Duration;

#[test]
fn engine_help_parser_extracts_long_and_short_flags_cleanly() {
    let help = "Usage: llama-server [options]\n  -ngl, --n-gpu-layers N\n  --kv-stream-arena-mib=N  --flash-attn\n  -fa [on|off]\n";
    let flags = parse_probed_flags_from_help(help);
    assert!(flags.contains("-ngl"));
    assert!(flags.contains("--n-gpu-layers"));
    assert!(flags.contains("--kv-stream-arena-mib"));
    assert!(flags.contains("--flash-attn"));
    assert!(flags.contains("-fa"));
}

#[test]
fn rpc_server_args_honor_bind_port_and_cache_flag() {
    let mut sec = SecondaryNodeConfig {
        bind_ip: "0.0.0.0".to_string(),
        rpc_port: 50052,
        rpc_enable_cache: true,
        ..SecondaryNodeConfig::default()
    };
    assert_eq!(
        build_rpc_server_args(&sec),
        vec!["-H", "0.0.0.0", "-p", "50052", "--device", "CUDA0", "-c"]
    );
    sec.rpc_enable_cache = false;
    assert!(!build_rpc_server_args(&sec).contains(&"-c".to_string()));
}

#[test]
fn process_supervisor_tracks_speed_errors_and_rpc_disconnects() {
    let mut sup = ProcessSupervisor::new(None);
    let sink = sup.sink_for(PipeStreamKind::Engine);
    sink("stats pp: 410.5 tok/s | tg: 64.2 tok/s".to_string());
    sink("ggml_backend_rpc: connection reset".to_string());
    sink("CUDA error: out of memory".to_string());

    let events = sup.drain_lines();
    assert!(events.iter().any(|e| matches!(e, ProcessEvent::SpeedUpdated(_))));
    assert!(events.iter().any(|e| matches!(e, ProcessEvent::RpcDisconnectDetected(_))));
    assert!(events.iter().any(|e| matches!(e, ProcessEvent::CriticalError(_))));
    assert_eq!(sup.current_speed().pp_tps, Some(410.5));
    assert_eq!(sup.current_speed().tg_tps, Some(64.2));
    assert_eq!(sup.error_logs.len(), 1);
}

#[test]
fn telemetry_and_probe_workers_roundtrip_and_shutdown_cleanly() {
    let telemetry = TelemetryWorker::spawn(TelemetryTarget::default(), None);
    let snap = telemetry
        .recv_timeout(Duration::from_secs(5))
        .expect("initial telemetry snapshot");
    assert!(!snap.procs.backend);

    let probe = ProbeWorker::spawn(None);
    probe.send(ProbeCmd::ProbeGguf {
        key: "missing".to_string(),
        models_dir: String::new(),
        rel_path: "nonexistent.gguf".to_string(),
    });
    let evt = probe
        .recv_timeout(Duration::from_secs(3))
        .expect("probe event");
    match evt {
        ProbeEvent::GgufProbed { key, info, caps } => {
            assert_eq!(key, "missing");
            assert!(info.is_none());
            assert!(!caps.known);
        }
        other => panic!("unexpected probe event: {other:?}"),
    }
}

#[cfg(feature = "plus")]
#[test]
fn plus_secondary_control_server_auth_lock_wake_and_peer_speed_roundtrip() {
    use ai_control_center::config::{NodeRole, RpcBackendKind, SecondaryMode};
    use ai_control_center::runtime::{
        NodeControlAction, NodeStatusPayload, SecondaryControlServer, SecondaryServerConfig,
        fetch_secondary_status, post_secondary_peer, post_secondary_peer_load, post_secondary_rpc,
        post_secondary_rpc_lock, post_secondary_standby,
    };
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // 1. JSON roundtrip with v1.9 llm_vram_mib + Peer PP/TG + legacy fallback
    let payload = NodeStatusPayload {
        mode: SecondaryMode::Peer,
        vram_used_mib: 3100,
        vram_total_mib: 4096,
        llm_vram_mib: 2800,
        gpu_name: "Test GPU".to_string(),
        rpc_backend: RpcBackendKind::IkLlama,
        available_rpc_backends: vec![RpcBackendKind::LlamaCpp, RpcBackendKind::IkLlama],
        pp_tps: Some(180.5),
        tg_tps: Some(42.25),
        ..NodeStatusPayload::default()
    };
    let parsed = NodeStatusPayload::from_json(&payload.to_json()).expect("roundtrip");
    assert_eq!(parsed.llm_vram_mib, 2800);
    assert_eq!(parsed.rpc_backend, RpcBackendKind::IkLlama);
    assert_eq!(parsed.pp_tps, Some(180.5));
    assert_eq!(parsed.tg_tps, Some(42.25));

    let legacy = NodeStatusPayload::from_json(r#"{"mode":"standby","vram_used_mib":100}"#)
        .expect("legacy json");
    assert_eq!(legacy.llm_vram_mib, 0);
    assert!(legacy.pp_tps.is_none());

    // 2. Live loopback server: auth, instant wake, 423 lock, Peer load
    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_c = wakes.clone();
    let srv = SecondaryControlServer::start(SecondaryServerConfig {
        bind_ip: "127.0.0.1".to_string(),
        control_port: 0,
        auth_token: "secret-v2".to_string(),
        allowed_primary_ip: "127.0.0.1".to_string(),
        wake_cb: Some(Arc::new(move || {
            wakes_c.fetch_add(1, Ordering::SeqCst);
        })),
    })
    .expect("start server");

    let mut sec = SecondaryNodeConfig {
        enabled: true,
        role: NodeRole::Primary,
        host: "127.0.0.1".to_string(),
        control_port: srv.local_port,
        auth_token: "wrong-token".to_string(),
        ..SecondaryNodeConfig::default()
    };
    assert!(fetch_secondary_status(&sec).is_err());

    sec.auth_token = "secret-v2".to_string();
    srv.update_status(payload.clone());
    let live = fetch_secondary_status(&sec).expect("authed status");
    assert_eq!(live.llm_vram_mib, 2800);
    assert_eq!(live.tg_tps, Some(42.25));

    // Peer load succeeds while in Peer mode
    post_secondary_peer_load(&sec, "Qwen4").expect("peer load");
    assert_eq!(
        srv.drain_actions(),
        vec![NodeControlAction::PeerLoad {
            model: "Qwen4".to_string()
        }]
    );

    // Lock RPC -> Standby & Peer must reject with 423 Locked
    post_secondary_rpc_lock(&sec, true, 15).expect("lock");
    assert!(srv.is_rpc_locked());
    assert!(post_secondary_standby(&sec).is_err());
    assert!(post_secondary_peer(&sec, None).is_err());

    // RPC wake still allowed while locked and fires wake callback immediately
    post_secondary_rpc(&sec, RpcBackendKind::IkLlama).expect("rpc switch");
    assert_eq!(
        srv.drain_actions(),
        vec![NodeControlAction::SetRpc {
            backend: Some(RpcBackendKind::IkLlama)
        }]
    );
    assert!(wakes.load(Ordering::SeqCst) >= 2);

    // Unlock -> Standby succeeds cleanly
    post_secondary_rpc_lock(&sec, false, 10).expect("unlock");
    post_secondary_standby(&sec).expect("standby after unlock");
    assert_eq!(srv.drain_actions(), vec![NodeControlAction::SetStandby]);
}