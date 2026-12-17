//! MODULE: src/platform/shell.rs
//! OWNS: Opening URLs/editors and launching user scripts or external terminals safely.
//! DEPENDS_ON: platform::CommandExtPlatform
//! INVARIANTS: Background Windows scripts MUST set CI=1 so `if not defined CI pause` never hangs.
//! TESTS: tests/platform_tests.rs

#[cfg(windows)] use super::CommandExtPlatform;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// Opens a URL in the user's default web browser.
pub fn open_url(url: &str) {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .no_window()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open")
            .arg(trimmed)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Opens an existing file on disk in the default editor (`notepad.exe` on Windows, `xdg-open` on Unix).
pub fn open_file_in_editor(path: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("notepad.exe").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Writes `text` to a temp file and opens it in the user's editor.
pub fn open_text_in_editor(filename: &str, text: &str) {
    let path = std::env::temp_dir().join(filename);
    if fs::write(&path, text).is_ok() {
        open_file_in_editor(&path);
    }
}

/// Launches a script in a visible terminal window (for updaters / interactive quick scripts).
pub fn run_script_in_terminal(script_path: &str) -> Result<(), String> {
    let p = Path::new(script_path.trim());
    if !p.exists() {
        return Err(format!("Script not found: {}", p.display()));
    }
    let work_dir = p.parent().unwrap_or_else(|| Path::new("."));
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", "", script_path.trim()])
            .current_dir(work_dir)
            .no_window()
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed launching script: {e}"))
    }
    #[cfg(not(windows))]
    {
        for (term, flag) in [
            ("x-terminal-emulator", "-e"),
            ("gnome-terminal", "--"),
            ("konsole", "-e"),
            ("xfce4-terminal", "-e"),
        ] {
            if Command::new(term)
                .args([flag, "sh", script_path.trim()])
                .current_dir(work_dir)
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        Command::new("sh")
            .arg(script_path.trim())
            .current_dir(work_dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed launching script: {e}"))
    }
}

/// Launches a background companion-service script cleanly with `CI=1` and null stdio.
pub fn run_script_background(script_path: &str) -> Result<(), String> {
    let p = Path::new(script_path.trim());
    if !p.exists() {
        return Err(format!("Service script not found: {}", p.display()));
    }
    let work_dir = p.parent().unwrap_or_else(|| Path::new("."));
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", script_path.trim()])
            .current_dir(work_dir)
            .env("CI", "1")
            .no_window()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed running background script: {e}"))
    }
    #[cfg(not(windows))]
    {
        Command::new("sh")
            .arg(script_path.trim())
            .current_dir(work_dir)
            .env("CI", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed running background script: {e}"))
    }
}

/// Spawns an executable in an external visible terminal window when external-console mode is enabled.
pub fn spawn_in_external_terminal(
    title: &str,
    exe: &Path,
    work_dir: &Path,
    args: &[String],
    envs: &[(String, String)],
) -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", title])
            .arg(exe)
            .args(args)
            .current_dir(work_dir)
            .no_window();
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed spawning external console: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = title;
        let mut cmd = Command::new(exe);
        cmd.args(args).current_dir(work_dir);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed spawning process: {e}"))
    }
}