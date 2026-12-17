//! MODULE: src/platform/clipboard.rs
//! OWNS: Cross-platform clipboard read/write helpers backing Copy buttons and pasteable fields.
//! DEPENDS_ON: platform::CommandExtPlatform
//! INVARIANTS: Never panic on missing Wayland/X11 clipboard tools; hide helper windows on Windows.
//! TESTS: tests/platform_tests.rs

#[cfg(windows)] use super::CommandExtPlatform;
use std::io::Write;
use std::process::{Command, Stdio};

/// Copies UTF-8 text to the OS clipboard.
pub fn copy_to_clipboard(text: &str) -> bool {
    #[cfg(windows)]
    {
        if let Ok(mut child) = Command::new("cmd")
            .args(["/C", "clip"])
            .no_window()
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().map(|s| s.success()).unwrap_or(false);
        }
        false
    }
    #[cfg(not(windows))]
    {
        for (bin, args) in [
            ("wl-copy", &[][..]),
            ("xclip", &["-selection", "clipboard"][..]),
            ("xsel", &["--clipboard", "--input"][..]),
        ] {
            if let Ok(mut child) = Command::new(bin)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return true;
                }
            }
        }
        false
    }
}

/// Reads UTF-8 text from the OS clipboard.
pub fn read_from_clipboard() -> Option<String> {
    #[cfg(windows)]
    {
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
            .no_window()
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if out.status.success() {
            Some(String::from_utf8_lossy(&out.stdout).to_string())
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        for (bin, args) in [
            ("wl-paste", &["-n"][..]),
            ("xclip", &["-selection", "clipboard", "-o"][..]),
            ("xsel", &["--clipboard", "--output"][..]),
        ] {
            if let Ok(out) = Command::new(bin)
                .args(args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                && out.status.success()
            {
                return Some(String::from_utf8_lossy(&out.stdout).to_string());
            }
        }
        None
    }
}