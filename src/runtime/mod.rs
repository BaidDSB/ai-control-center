pub mod console;
pub mod launcher;
#[cfg(feature = "plus")]
pub mod node_sync;
pub mod speed;
pub mod state;
pub mod telemetry;

pub use console::*;
pub use launcher::*;
#[cfg(feature = "plus")]
pub use node_sync::*;
pub use speed::*;
pub use state::*;
pub use telemetry::*;

#[cfg(test)]
mod tests {
    use super::*;
    use super::console::is_critical_error_line;
    use super::console::MAX_CONSOLE_LINES;
    use super::state::normalize_probe_host;

    #[test]
    fn running_state_toml_roundtrip_and_invalid_fallback() {
        let state = RunningState {
            backend: Some(TrackedProc {
                pid: 4512,
                exe_name: "llama-swap.exe".to_string(),
                start_id: "638990012345".to_string(),
                label: "Routing Set: Daily [llama_swap]".to_string(),
                routing_set_id: "daily-1".to_string(),
                routing_mode: "llama_swap".to_string(),
            profile_id: String::new(),
            rpc_endpoint: String::new(),
        }),
            frontend: Some(TrackedProc {
                pid: 8810,
                exe_name: "open-webui.exe".to_string(),
                start_id: "638990099999".to_string(),
                label: "Open WebUI".to_string(),
                routing_set_id: String::new(),
                routing_mode: String::new(),
            profile_id: String::new(),
            rpc_endpoint: String::new(),
        }),
            mcpo: None,
            rpc_server: None,
        };

        let serialized = state.to_toml().expect("RunningState should serialize");
        let parsed = RunningState::parse_toml(&serialized);
        assert_eq!(parsed, state);

        let corrupted = RunningState::parse_toml("not valid = [ toml");
        assert_eq!(corrupted, RunningState::default());
    }

    #[test]
    fn strip_ansi_removes_escape_codes_and_cr() {
        let raw = "\x1b[1;32m[INFO]\x1b[0m Loaded model\r";
        assert_eq!(strip_ansi_codes(raw), "[INFO] Loaded model");
    }

    #[test]
    fn critical_error_detector_matches_real_failures() {
        assert!(is_critical_error_line("cuda error: out of memory"));
        assert!(is_critical_error_line("error: unknown argument --bad-flag"));
        assert!(is_critical_error_line("bind failed: address already in use"));
        assert!(!is_critical_error_line("http server listening on 127.0.0.1:8080"));
    }

    #[test]
    fn probe_host_normalizes_wildcards() {
        assert_eq!(normalize_probe_host("0.0.0.0"), "127.0.0.1");
        assert_eq!(normalize_probe_host("::"), "127.0.0.1");
        assert_eq!(normalize_probe_host(""), "127.0.0.1");
        assert_eq!(normalize_probe_host(" 10.0.0.50 "), "10.0.0.50");
    }

    #[test]
    fn console_buffer_enforces_max_line_cap() {
        let mut buf = ConsoleBuffer::default();
        for i in 0..(MAX_CONSOLE_LINES + 5) {
            buf.push(format!("line-{i}"));
        }
        assert_eq!(buf.lines.len(), MAX_CONSOLE_LINES);
        assert_eq!(buf.total_lines, (MAX_CONSOLE_LINES + 5) as u64);
        assert_eq!(buf.lines.front().map(String::as_str), Some("line-5"));
    }

    #[test]
    fn probe_tcp_endpoint_detects_live_and_closed_ports() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        let addr = listener.local_addr().expect("local addr").to_string();
        assert!(probe_tcp_endpoint(&addr, 120));
        drop(listener);
        assert!(!probe_tcp_endpoint(&addr, 120));
    }

    #[test]
    fn parse_llama_swap_running_json_extracts_models_and_handles_empty() {
        let json = r#"{"running":[{"model":"qwen3.6-35b-a3b","state":"ready"},{"id":"bge-m3","state":"loading"}]}"#;
        let parsed = parse_llama_swap_running_json(json).expect("valid running json");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].model, "qwen3.6-35b-a3b");
        assert_eq!(parsed[0].state, "ready");
        assert_eq!(parsed[1].model, "bge-m3");
        assert_eq!(parsed[1].state, "loading");

        let empty = parse_llama_swap_running_json(r#"{"running":[]}"#).expect("empty running json");
        assert!(empty.is_empty());
        assert!(parse_llama_swap_running_json("not json").is_none());
    }

    #[test]
    fn parse_nvidia_smi_csv_reads_used_total_and_name() {
        let sample = "2145, 8192, NVIDIA GeForce Example GPU\n";
        let info = parse_nvidia_smi_csv(sample).expect("parse nvidia-smi csv");
        assert_eq!(info.used_mib, 2145);
        assert_eq!(info.total_mib, 8192);
        assert_eq!(info.name, "NVIDIA GeForce Example GPU");
        assert!((info.total_gb() - 8.0).abs() < 0.01);
        assert!(parse_nvidia_smi_csv("bad line").is_none());
    }

    #[test]
    fn select_gpu_adapter_sample_matches_discrete_gpu_on_multi_gpu() {
        // Simulate iGPU (128 MiB ded, 650 MiB shared) + dGPU (5400 MiB ded, 320 MiB shared)
        let samples = vec![(128, 650), (5400, 320)];
        assert_eq!(select_gpu_adapter_sample(&samples, Some(5480)), Some((5400, 320)));
        assert_eq!(select_gpu_adapter_sample(&samples, None), Some((5400, 320)));
        assert_eq!(select_gpu_adapter_sample(&[], Some(1000)), None);
    }

    #[test]
    fn local_http_client_polls_running_and_soft_unloads() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock swap");
        let port = listener.local_addr().expect("addr").port();

        let srv = thread::spawn(move || {
            let mut unload_calls = 0usize;
            for _ in 0..4 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut req_buf = [0u8; 512];
                    let n = stream.read(&mut req_buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&req_buf[..n]);
                    if req.starts_with("GET /running") {
                        let body = r#"{"running":[{"model":"qwen3.6-35b","state":"ready"}]}"#;
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    } else if req.starts_with("POST /api/models/unload") {
                        unload_calls += 1;
                        if unload_calls == 1 {
                            let _ = stream.write_all(
                                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                            );
                        } else {
                            let _ = stream.write_all(
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found",
                            );
                        }
                    } else if req.starts_with("GET /unload") {
                        let _ = stream.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                        );
                    }
                }
            }
        });

        let running = poll_llama_swap_running("127.0.0.1", port).expect("poll /running");
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].model, "qwen3.6-35b");
        assert!(soft_unload_llama_swap("127.0.0.1", port).is_ok());
        assert!(soft_unload_llama_swap("127.0.0.1", port).is_ok());
        let _ = srv.join();
    }


    #[cfg(feature = "plus")]
    #[test]
    fn node_status_payload_json_roundtrip_and_escaping() {
        let payload = NodeStatusPayload {
            mode: crate::config::SecondaryMode::Peer,
            vram_used_mib: 2150,
            vram_total_mib: 4096,
            llm_vram_mib: 1780,
            shared_used_mib: Some(128),
            shared_total_mib: None,
            gpu_name: "GPU \"Mobile\" \\ Test".to_string(),
            loaded_model_alias: "qwen-4b".to_string(),
            available_aliases: vec!["qwen-4b".to_string(), "model \"v2\"".to_string()],
            rpc_locked: true,
            peer_port: 8080,
            rpc_port: 50052,
            rpc_backend: crate::config::RpcBackendKind::LlamaCpp,
            available_rpc_backends: Vec::new(),
            gen_state: "generating".to_string(),
            pp_tok_x10: Some(3353),
            tg_tok_x10: Some(639),
        };
        let encoded = payload.to_json();
        let decoded = NodeStatusPayload::from_json(&encoded).expect("valid status json");
        assert_eq!(decoded, payload);

        // Backward compatibility: older Secondary JSON without speed fields still parses cleanly
        let legacy_json = r#"{"mode":"standby","vram_used_mib":100,"vram_total_mib":4096,"shared_used_mib":null,"shared_total_mib":null,"gpu_name":"GPU","loaded_model_alias":"","available_aliases":[],"rpc_locked":false,"peer_port":8080,"rpc_port":50052}"#;
        let legacy = NodeStatusPayload::from_json(legacy_json).expect("legacy status json");
        assert_eq!(legacy.llm_vram_mib, 0);
        assert_eq!(legacy.gen_state, "");
        assert_eq!(legacy.pp_tok_x10, None);
        assert_eq!(legacy.tg_tok_x10, None);
    }

    #[cfg(feature = "plus")]
    #[test]
    fn node_sync_auth_ip_allowlist_and_423_lock_enforcement() {
        let st = std::sync::Mutex::new(SecondaryControlState {
            status: NodeStatusPayload::default(),
            lock: NodeLockState::default(),
            auth_token: "secret-token-123".to_string(),
            allowed_primary_ip: "10.0.0.5".to_string(),
            pending_actions: std::collections::VecDeque::new(),
        });

        let (code, _, _) = handle_control_request("10.0.0.99", "GET", "/status", Some("Bearer secret-token-123"), "", &st);
        assert_eq!(code, 403);

        let (code, _, _) = handle_control_request("10.0.0.5", "GET", "/status", Some("Bearer wrong"), "", &st);
        assert_eq!(code, 401);

        let (code, _, _) = handle_control_request(
            "::ffff:10.0.0.5",
            "POST",
            "/rpc/lock",
            Some("Bearer secret-token-123"),
            r#"{"locked":true,"lease_secs":10}"#,
            &st,
        );
        assert_eq!(code, 200);

        let (code, _, _) = handle_control_request("10.0.0.5", "POST", "/mode/standby", Some("Bearer secret-token-123"), "", &st);
        assert_eq!(code, 423);

        let (code, _, _) = handle_control_request("10.0.0.5", "POST", "/mode/peer", Some("Bearer secret-token-123"), r#"{"model":"qwen-4b"}"#, &st);
        assert_eq!(code, 423);

        let (code, _, _) = handle_control_request(
            "10.0.0.5",
            "POST",
            "/rpc/lock",
            Some("Bearer secret-token-123"),
            r#"{"locked":false}"#,
            &st,
        );
        assert_eq!(code, 200);

        let (code, _, _) = handle_control_request("10.0.0.5", "POST", "/mode/peer", Some("Bearer secret-token-123"), r#"{"model":"qwen-4b"}"#, &st);
        assert_eq!(code, 200);
        assert_eq!(
            st.lock().unwrap().pending_actions.pop_front(),
            Some(NodeControlAction::SetPeer { model: Some("qwen-4b".to_string()) })
        );
    }

    #[cfg(feature = "plus")]
    #[test]
    fn node_sync_lock_lease_expiration_and_force_unlock() {
        let mut lock = NodeLockState::default();
        let t0 = std::time::Instant::now();
        lock.set_lock(true, 5, t0);
        assert!(lock.is_locked_now(t0 + std::time::Duration::from_secs(2)));
        assert!(!lock.is_locked_now(t0 + std::time::Duration::from_secs(6)));

        lock.set_lock(true, 30, t0);
        assert!(lock.is_locked_now(t0 + std::time::Duration::from_secs(1)));
        lock.force_unlock();
        assert!(!lock.is_locked_now(t0 + std::time::Duration::from_secs(1)));
    }

    #[cfg(feature = "plus")]
    #[test]
    fn node_sync_loopback_server_and_primary_client_roundtrip() {
        let token = generate_node_auth_token();
        assert_eq!(token.len(), 32);

        let state = std::sync::Arc::new(std::sync::Mutex::new(SecondaryControlState {
            status: NodeStatusPayload {
                mode: crate::config::SecondaryMode::Standby,
                vram_used_mib: 512,
                vram_total_mib: 4096,
                gpu_name: "Loopback GPU".to_string(),
                available_aliases: vec!["fast-4b".to_string()],
                ..Default::default()
            },
            lock: NodeLockState::default(),
            auth_token: token.clone(),
            allowed_primary_ip: String::new(),
            pending_actions: std::collections::VecDeque::new(),
        }));

        let mut server = SecondaryControlServer::start("127.0.0.1", 0, state.clone())
            .expect("bind loopback secondary control server");
        let port = server.bound_port();

        let status = fetch_secondary_status("127.0.0.1", port, &token, 1000).expect("GET /status");
        assert_eq!(status.mode, crate::config::SecondaryMode::Standby);
        assert_eq!(status.vram_total_mib, 4096);
        assert!(!status.rpc_locked);

        let locked = post_secondary_rpc_lock("127.0.0.1", port, &token, true, 10, 1000).expect("lock");
        assert!(locked);

        let (code, _) = post_secondary_mode("127.0.0.1", port, &token, "/mode/standby", None, 1000).expect("standby blocked");
        assert_eq!(code, 423);

        let unlocked = post_secondary_rpc_lock("127.0.0.1", port, &token, false, 10, 1000).expect("unlock");
        assert!(!unlocked);

        let (code, _) = post_secondary_mode("127.0.0.1", port, &token, "/mode/rpc", None, 1000).expect("rpc mode");
        assert_eq!(code, 200);
        assert_eq!(
            state.lock().unwrap().pending_actions.pop_front(),
            Some(NodeControlAction::SetRpc { backend: None })
        );

        let (code, _) = post_secondary_mode(
            "127.0.0.1",
            port,
            &token,
            "/mode/rpc",
            Some(r#"{"backend":"ik_llama"}"#),
            1000,
        )
        .expect("rpc ik_llama mode");
        assert_eq!(code, 200);
        assert_eq!(
            state.lock().unwrap().pending_actions.pop_front(),
            Some(NodeControlAction::SetRpc {
                backend: Some(crate::config::RpcBackendKind::IkLlama)
            })
        );

        server.stop();
    }


    #[cfg(feature = "plus")]
    #[test]
    fn secondary_rpc_server_args_respect_bind_port_and_cache() {
        let mut cfg = crate::config::StackConfig::default();
        cfg.secondary_node.bind_ip = "0.0.0.0".to_string();
        cfg.secondary_node.rpc_port = 50055;
        cfg.secondary_node.rpc_enable_cache = true;
        let args = build_rpc_server_args(&cfg);
        assert_eq!(args, vec!["-H", "0.0.0.0", "-p", "50055", "--device", "CUDA0", "-c"]);

        cfg.secondary_node.rpc_enable_cache = false;
        let args_no_cache = build_rpc_server_args(&cfg);
        assert_eq!(args_no_cache, vec!["-H", "0.0.0.0", "-p", "50055", "--device", "CUDA0"]);
    }


    #[test]
    fn parse_nvidia_smi_csv_supports_multi_gpu_and_active_filter() {
        let idle_second = "6000, 16384, GPU Primary\n64, 8192, GPU Secondary\n";
        let info_idle = parse_nvidia_smi_csv(idle_second).expect("parse 2 gpus");
        assert_eq!(info_idle.devices.len(), 2);
        assert_eq!(info_idle.pooled_total_mib(), 24576);
        assert_eq!(info_idle.pooled_used_mib(), 6064);
        assert!(info_idle.extra_active_gpus().is_empty());

        let active_second = "6000, 16384, GPU Primary\n4200, 8192, GPU Secondary\n";
        let info_active = parse_nvidia_smi_csv(active_second).expect("parse 2 active gpus");
        let extras = info_active.extra_active_gpus();
        assert_eq!(extras.len(), 1);
        assert_eq!(extras[0].index, 1);
        assert_eq!(extras[0].used_mib, 4200);
        assert_eq!(info_active.pooled_used_mib(), 10200);
    }


    #[cfg(feature = "plus")]
    #[test]
    fn node_sync_peer_load_and_upstream_trigger_roundtrip() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let mock_swap = TcpListener::bind("127.0.0.1:0").expect("bind mock peer swap");
        let swap_port = mock_swap.local_addr().expect("addr").port();
        let t = std::thread::spawn(move || {
            if let Ok((mut s, _)) = mock_swap.accept() {
                let mut buf = [0u8; 512];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.starts_with("GET /upstream/qwen-4b/ HTTP/1.1"));
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK");
            }
        });
        let code = trigger_peer_upstream_load(swap_port, "qwen-4b").expect("trigger upstream");
        assert_eq!(code, 200);
        let _ = t.join();

        let token = generate_node_auth_token();
        let state = std::sync::Arc::new(std::sync::Mutex::new(SecondaryControlState {
            status: NodeStatusPayload {
                mode: crate::config::SecondaryMode::Peer,
                ..Default::default()
            },
            lock: NodeLockState::default(),
            auth_token: token.clone(),
            allowed_primary_ip: String::new(),
            pending_actions: std::collections::VecDeque::new(),
        }));
        let mut srv = SecondaryControlServer::start("127.0.0.1", 0, state.clone()).expect("bind srv");
        let (resp_code, _) = post_secondary_peer_load("127.0.0.1", srv.bound_port(), &token, "qwen-4b", 1000)
            .expect("POST /peer/load");
        assert_eq!(resp_code, 200);
        assert_eq!(
            state.lock().unwrap().pending_actions.pop_front(),
            Some(NodeControlAction::PeerLoad { model: "qwen-4b".to_string() })
        );
        srv.stop();
    }


    #[test]
    fn parse_probed_cli_flags_and_version_line_handles_llama_and_polystrata_help() {
        let sample = "\
  -m, --model FNAME                 model path
  -ngl, --n-gpu-layers N            layers on GPU
      --attn-requant=MODE           q5_0 or q5_k
      --tail-skip N                 skip tail experts
      --expert-swaps N              max swaps per token (0 = disable)
      --loop-bf16                   keep looped layers in bf16
      --vram-reserve-mib N          headroom in MiB
  -1                                ignore negative numbers
";
        let flags = parse_probed_cli_flags(sample);
        assert!(flags.contains(&"-m".to_string()));
        assert!(flags.contains(&"--model".to_string()));
        assert!(flags.contains(&"-ngl".to_string()));
        assert!(flags.contains(&"--attn-requant".to_string()));
        assert!(flags.contains(&"--tail-skip".to_string()));
        assert!(flags.contains(&"--expert-swaps".to_string()));
        assert!(flags.contains(&"--loop-bf16".to_string()));
        assert!(flags.contains(&"--vram-reserve-mib".to_string()));
        assert!(!flags.contains(&"-1".to_string()));

        assert_eq!(
            parse_probed_version_line("\n\x1b[32mstrata-poly 0.2.20-poly.6\x1b[0m\nbuild info"),
            "strata-poly 0.2.20-poly.6"
        );
    }
}
