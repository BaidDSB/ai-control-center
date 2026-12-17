//! MODULE: src/platform/mod.rs
//! OWNS: Cross-platform OS abstraction boundary (paths, processes, clipboard, shell, theme).
//! DEPENDS_ON: platform::{paths, clipboard, shell, process_win|process_unix}
//! INVARIANTS: All OS-specific syscalls, FFI, and shell commands stay isolated inside src/platform/.
//! TESTS: tests/platform_tests.rs

mod clipboard;
mod paths;
mod shell;

#[cfg(windows)]
mod process_win;
#[cfg(not(windows))]
mod process_unix;

pub use clipboard::{copy_to_clipboard, read_from_clipboard};
pub use paths::{
    default_exe_name, detect_os_prefers_light_theme, exe_dir, is_port_open, is_port_open_timeout,
    normalize_probe_host, resolve_config_dir,
};
pub use shell::{
    open_file_in_editor, open_text_in_editor, open_url, run_script_background,
    run_script_in_terminal, spawn_in_external_terminal,
};

#[cfg(windows)]
pub use process_win::{
    CommandExtPlatform, exe_name_matches, get_process_start_id, is_pid_running_as,
    snapshot_process_parent_pairs, snapshot_running_process_names, stop_process_by_name,
    stop_process_tree, verify_process_identity,
};

#[cfg(not(windows))]
pub use process_unix::{
    CommandExtPlatform, exe_name_matches, get_process_start_id, is_pid_running_as,
    snapshot_process_parent_pairs, snapshot_running_process_names, stop_process_by_name,
    stop_process_tree, verify_process_identity,
};