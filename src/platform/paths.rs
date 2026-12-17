//! MODULE: src/platform/paths.rs
//! OWNS: Portable-first config directory resolution, OS exe naming, TCP port probing, OS theme check.
//! DEPENDS_ON: std
//! INVARIANTS: Never mutate existing config files during write probing; zero child spawns on Windows.
//! TESTS: tests/platform_tests.rs

use std::fs;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

const DEFAULT_PORT_PROBE_MS: u64 = 120;

/// Returns an OS-appropriate executable name (`llama-server.exe` on Windows, `llama-server` on Unix).
pub fn default_exe_name(base: &str) -> String {
    let trimmed = base.trim();
    if cfg!(windows) {
        if trimmed.to_ascii_lowercase().ends_with(".exe") {
            trimmed.to_string()
        } else {
            format!("{trimmed}.exe")
        }
    } else if trimmed.len() >= 4 && trimmed[trimmed.len() - 4..].eq_ignore_ascii_case(".exe") {
        trimmed[..trimmed.len() - 4].to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parent directory containing the running executable.
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Portable-first config directory: uses the exe folder when writable, otherwise falls back
/// to `%APPDATA%\ai-control-center` (Windows) or `$XDG_CONFIG_HOME/ai-control-center` (Unix).
pub fn resolve_config_dir() -> PathBuf {
    let local = exe_dir();
    if is_dir_writable(&local) {
        return local;
    }
    let fallback = fallback_user_config_dir();
    let _ = fs::create_dir_all(&fallback);
    fallback
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".acc_write_probe_{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn fallback_user_config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.trim().is_empty()
        {
            return PathBuf::from(appdata).join("ai-control-center");
        }
        PathBuf::from(".")
    }
    #[cfg(not(windows))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("ai-control-center");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home)
                .join(".config")
                .join("ai-control-center");
        }
        PathBuf::from(".")
    }
}

/// Normalizes wildcard bind addresses (`0.0.0.0`, `::`, empty) to loopback `127.0.0.1` for local probes.
pub fn normalize_probe_host(host: &str) -> String {
    let h = host.trim();
    if h.is_empty() || h == "0.0.0.0" || h == "::" || h == "[::]" {
        "127.0.0.1".to_string()
    } else {
        h.to_string()
    }
}

/// Checks whether a TCP port accepts connections within 120 ms.
pub fn is_port_open(host: &str, port: u16) -> bool {
    is_port_open_timeout(host, port, DEFAULT_PORT_PROBE_MS)
}

/// Checks whether a TCP port accepts connections within `timeout_ms`.
pub fn is_port_open_timeout(host: &str, port: u16, timeout_ms: u64) -> bool {
    if port == 0 {
        return false;
    }
    let norm = normalize_probe_host(host);
    let Ok(addrs) = (norm.as_str(), port).to_socket_addrs() else {
        return false;
    };
    let timeout = Duration::from_millis(timeout_ms.max(20));
    for addr in addrs.collect::<Vec<SocketAddr>>() {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return true;
        }
    }
    false
}

/// Detects whether the host OS currently prefers Light mode (zero-spawn Win32 registry query on Windows).
pub fn detect_os_prefers_light_theme() -> bool {
    #[cfg(windows)]
    {
        detect_windows_light_theme().unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        if let Ok(theme) = std::env::var("GTK_THEME") {
            return !theme.to_ascii_lowercase().contains("dark");
        }
        false
    }
}

#[cfg(windows)]
fn detect_windows_light_theme() -> Option<bool> {
    const HKEY_CURRENT_USER: isize = -2147483647; // 0x8000_0001
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            lp_sub_key: *const u16,
            lp_value: *const u16,
            dw_flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut u8,
            pcb_data: *mut u32,
        ) -> i32;
    }

    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast::<u8>(),
            &mut size,
        )
    };
    if status == 0 {
        Some(data != 0)
    } else {
        None
    }
}