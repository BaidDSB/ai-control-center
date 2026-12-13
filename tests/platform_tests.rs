use ai_control_center::platform::{
    default_exe_name, exe_name_matches, is_pid_running_as, normalize_probe_host,
    snapshot_running_process_names, verify_process_identity,
};

#[test]
fn default_exe_name_matches_host_os() {
    let name = default_exe_name("llama-server");
    if cfg!(windows) {
        assert_eq!(name, "llama-server.exe");
        assert_eq!(default_exe_name("llama-server.exe"), "llama-server.exe");
    } else {
        assert_eq!(name, "llama-server");
        assert_eq!(default_exe_name("llama-server.exe"), "llama-server");
    }
}

#[test]
fn exe_name_matching_ignores_case_paths_and_exe_suffix() {
    assert!(exe_name_matches("LLAMA-SERVER.EXE", "llama-server"));
    assert!(exe_name_matches("C:\\bin\\llama-swap.exe", "llama-swap.exe"));
    assert!(exe_name_matches("/usr/local/bin/llama-server", "llama-server.exe"));
    assert!(!exe_name_matches("other.exe", "llama-server.exe"));
    assert!(!exe_name_matches("", "llama-server"));
}

#[test]
fn zero_pid_never_verifies() {
    assert!(!is_pid_running_as(0, "llama-server"));
    assert!(!verify_process_identity(0, "llama-server", ""));
}

#[test]
fn probe_host_normalizes_wildcards() {
    assert_eq!(normalize_probe_host(""), "127.0.0.1");
    assert_eq!(normalize_probe_host("0.0.0.0"), "127.0.0.1");
    assert_eq!(normalize_probe_host("::"), "127.0.0.1");
    assert_eq!(normalize_probe_host("[::]"), "127.0.0.1");
    assert_eq!(normalize_probe_host("127.0.0.1"), "127.0.0.1");
}

#[test]
fn process_snapshot_is_non_empty() {
    let names = snapshot_running_process_names();
    assert!(!names.is_empty(), "process snapshot should see active host processes");
}