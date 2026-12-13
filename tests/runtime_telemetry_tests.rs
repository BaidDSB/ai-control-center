use ai_control_center::runtime::{
    ConsoleBuffer, MAX_CONSOLE_LINES, RunningState, SpeedTracker, TrackedProc,
    collect_descendant_pids, decode_chunked_body, is_critical_error_line, is_rpc_disconnect_line,
    parse_nvidia_smi_apps_csv, parse_nvidia_smi_csv, parse_pdh_instance_pid,
    poll_llama_swap_running, soft_unload_llama_swap, strip_ansi_codes,
};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

#[test]
fn console_buffer_strips_ansi_caps_lines_and_tracks_cursor() {
    let mut buf = ConsoleBuffer::default();
    assert_eq!(strip_ansi_codes("\x1b[32mhello\x1b[0m\r"), "hello");
    for i in 0..(MAX_CONSOLE_LINES + 50) {
        buf.push_line(&format!("line {i}"));
    }
    assert_eq!(buf.lines.len(), MAX_CONSOLE_LINES);
    let cursor = buf.total_lines;
    buf.push_line("ggml_backend_rpc: recv failed");
    let (added, next) = buf.lines_since(cursor);
    assert_eq!(added.len(), 1);
    assert_eq!(next, cursor + 1);
    assert!(is_rpc_disconnect_line(&added[0]));
    assert!(!is_rpc_disconnect_line("[rpc-guard] failed to connect"));
    assert!(is_critical_error_line("CUDA error: out of memory"));
}

#[test]
fn speed_tracker_parses_llama_and_rustingstrata_lines_and_locks_turn() {
    let mut tracker = SpeedTracker::default();
    assert!(tracker.ingest_line(
        "prompt eval time = 250.00 ms / 512 tokens ( 0.49 ms per token, 2048.00 tokens per second)"
    ));
    assert!(tracker.ingest_line(
        "eval time = 1000.00 ms / 52 tokens ( 19.23 ms per token, 52.40 tokens per second)"
    ));
    assert_eq!(tracker.metrics.pp_tps, Some(2048.0));
    assert_eq!(tracker.metrics.tg_tps, Some(52.4));

    assert!(tracker.ingest_line("stats pp: 335.3 tok/s | tg: 63.9 tok/s"));
    assert_eq!(tracker.metrics.pp_tps, Some(335.3));
    assert_eq!(tracker.metrics.tg_tps, Some(63.9));

    tracker.reset();
    assert!(!tracker.metrics.has_any());
}

#[test]
fn running_state_roundtrips_deletes_when_idle_and_walks_pid_trees() {
    let dir = std::env::temp_dir().join(format!("acc_v2_state_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");

    let mut st = RunningState {
        backend: Some(TrackedProc {
            pid: 100,
            exe_name: "llama-swap".to_string(),
            label: "Daily".to_string(),
            ..TrackedProc::default()
        }),
        ..RunningState::default()
    };
    st.save(&dir).expect("save running_state");
    let loaded = RunningState::load(&dir);
    assert_eq!(loaded, st);

    st.backend = None;
    st.save(&dir).expect("delete when empty");
    assert!(!dir.join("running_state.toml").exists());

    // Descendant PID walk across nested children
    let pairs = vec![(100, 1), (200, 100), (300, 200), (400, 100), (999, 1)];
    let tree = collect_descendant_pids(&[100], &pairs);
    assert_eq!(tree, HashSet::from([100, 200, 300, 400]));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn gpu_csv_and_pdh_pid_parsers_handle_multi_gpu_and_llm_attribution() {
    let csv = "5120, 8192, NVIDIA GeForce GPU0\n512, 4096, NVIDIA GeForce GPU1\n128, 2048, Idle iGPU\n";
    let devs = parse_nvidia_smi_csv(csv);
    assert_eq!(devs.len(), 3);
    assert!(devs[1].is_actively_used());
    assert!(!devs[2].is_actively_used());

    let apps = "100, 1024\n200, 2048\n999, 512\n";
    let llm_mib = parse_nvidia_smi_apps_csv(apps, &HashSet::from([100, 200]));
    assert_eq!(llm_mib, 3072);

    assert_eq!(
        parse_pdh_instance_pid("pid_4242_luid_0x00000000_0x00010A4F_phys_0"),
        Some(4242)
    );
    assert_eq!(parse_pdh_instance_pid("invalid_instance"), None);
}

#[test]
fn swap_http_client_parses_chunked_running_and_falls_back_on_unload() {
    assert_eq!(decode_chunked_body("5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"), "hello world");

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().expect("addr").port();

    let server = thread::spawn(move || {
        for _ in 0..3 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let first = req.lines().next().unwrap_or("");
            let resp = if first.starts_with("GET /running") {
                let body = r#"{"running":[{"model":"Qwen4","state":"ready"}]}"#;
                format!(
                    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                    body.len()
                )
            } else if first.starts_with("POST /api/models/unload") {
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string()
            } else {
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_string()
            };
            let _ = stream.write_all(resp.as_bytes());
        }
    });

    let running = poll_llama_swap_running("127.0.0.1", port).expect("poll /running");
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].model, "Qwen4");

    let msg = soft_unload_llama_swap("127.0.0.1", port).expect("soft unload fallback");
    assert!(msg.contains("GET /unload"));

    let _ = server.join();
}