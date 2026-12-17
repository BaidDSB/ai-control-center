//! MODULE: src/runtime/console_buf.rs
//! OWNS: Ring-buffered process log buffer, ANSI CSI stripping, critical error & RPC disconnect detectors.
//! DEPENDS_ON: std
//! INVARIANTS: Bounded to `MAX_CONSOLE_LINES` (3500); monotonic `total_lines` cursor never wraps.
//! TESTS: tests/runtime_telemetry_tests.rs

use std::collections::VecDeque;

pub const MAX_CONSOLE_LINES: usize = 3500;

/// Fixed-cap ring buffer storing stdout/stderr lines from a managed process.
#[derive(Debug, Clone, Default)]
pub struct ConsoleBuffer {
    pub lines: VecDeque<String>,
    pub total_lines: u64,
}

impl ConsoleBuffer {
    pub fn push_line(&mut self, raw: &str) {
        let cleaned = strip_ansi_codes(raw);
        for part in cleaned.split('\n') {
            let line = part.trim_end_matches('\r');
            if self.lines.len() >= MAX_CONSOLE_LINES {
                self.lines.pop_front();
            }
            self.lines.push_back(line.to_string());
            self.total_lines = self.total_lines.saturating_add(1);
        }
    }

    /// Returns newly appended lines strictly after `cursor`, along with the updated cursor.
    pub fn lines_since(&self, cursor: u64) -> (Vec<String>, u64) {
        if self.total_lines <= cursor || self.lines.is_empty() {
            return (Vec::new(), self.total_lines);
        }
        let new_count = (self.total_lines - cursor) as usize;
        let avail = self.lines.len();
        let take = new_count.min(avail);
        let skip = avail - take;
        let slice = self.lines.iter().skip(skip).cloned().collect();
        (slice, self.total_lines)
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

/// Strips ANSI CSI escape sequences (`ESC [ ... <final>`) and carriage returns cleanly.
pub fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

/// Matches real backend crashes, OOMs, missing files, or port-bind failures for Error Log alerts.
pub fn is_critical_error_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("[acc]") || lower.starts_with("[info]") {
        return false;
    }
    [
        "cuda error",
        "out of memory",
        "failed to load model",
        "unknown argument",
        "unknown option",
        "address already in use",
        "cannot bind",
        "failed to bind",
        "segmentation fault",
        "exit code: 1",
        "exit code: 2",
        "panic",
        "fatal:",
        "error: ",
    ]
    .iter()
    .any(|pat| lower.contains(pat))
}

/// Detects genuine RPC transport disconnects in backend logs (ignoring Control Center's own notices).
pub fn is_rpc_disconnect_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let trimmed = lower.trim_start();
    if trimmed.starts_with("[rpc") || trimmed.starts_with("[acc]") {
        return false;
    }
    let mentions_rpc = lower.contains("ggml_backend_rpc")
        || lower.contains("rpc_server")
        || lower.contains("rpc[")
        || lower.contains("rpc:");
    if !mentions_rpc {
        return false;
    }
    [
        "failed to connect",
        "connection refused",
        "connection reset",
        "broken pipe",
        "recv failed",
        "send failed",
        "peer closed",
        "disconnected",
        "timed out",
    ]
    .iter()
    .any(|pat| lower.contains(pat))
}