//! MODULE: src/runtime/probe.rs
//! OWNS: Non-blocking engine executable `--help` / `serve --help` / `--version` flag probing.
//! DEPENDS_ON: platform::CommandExtPlatform, std::process
//! INVARIANTS: Always run from `ProbeWorker` (never on the UI thread); strips ANSI before scanning flags.
//! TESTS: tests/workers_lan_tests.rs

use super::console_buf::strip_ansi_codes;
use crate::platform::CommandExtPlatform;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};

/// Result of probing an inference engine binary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EngineProbeResult {
    pub version_line: String,
    pub flags: BTreeSet<String>,
}

/// Runs `<exe> --version` and `<exe> --help` (falling back to `serve --help`) to collect flags.
pub fn probe_engine_binary(exe: &Path) -> Result<EngineProbeResult, String> {
    if !exe.is_file() {
        return Err(format!("Engine executable not found: {}", exe.display()));
    }

    let version_out = run_probe_cmd(exe, &["--version"]).unwrap_or_default();
    let version_line = version_out
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(120)
        .collect();

    let help_text = run_probe_cmd(exe, &["--help"]).unwrap_or_default();
    let mut flags = parse_probed_flags_from_help(&help_text);

    // Subcommand-based engines (e.g., RustingStrata) expose inference flags under `serve --help`
    if (flags.len() < 8 || help_text.to_ascii_lowercase().contains("serve"))
        && let Ok(serve_help) = run_probe_cmd(exe, &["serve", "--help"])
    {
        flags.extend(parse_probed_flags_from_help(&serve_help));
    }

    Ok(EngineProbeResult {
        version_line,
        flags,
    })
}

fn run_probe_cmd(exe: &Path, args: &[&str]) -> Result<String, String> {
    let work_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let out = Command::new(exe)
        .args(args)
        .current_dir(work_dir)
        .no_window()
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Failed running {}: {e}", exe.display()))?;

    let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.stderr.is_empty() {
        combined.push('\n');
        combined.push_str(&String::from_utf8_lossy(&out.stderr));
    }
    Ok(strip_ansi_codes(&combined))
}

/// Extracts `--long-flags` and `-short` CLI tokens from raw `--help` text.
pub fn parse_probed_flags_from_help(help_text: &str) -> BTreeSet<String> {
    let mut flags = BTreeSet::new();
    for raw_tok in help_text.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '[' | ']' | '<' | '>' | '|')
    }) {
        let tok = raw_tok.trim_end_matches(':');
        let flag = tok.split('=').next().unwrap_or(tok);
        if let Some(rest) = flag.strip_prefix("--") {
            if rest.len() >= 2
                && rest
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            {
                flags.insert(flag.to_string());
            }
        } else if let Some(rest) = flag.strip_prefix('-')
            && !rest.is_empty()
            && rest.len() <= 6
            && rest.chars().all(|c| c.is_ascii_alphanumeric())
            && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        {
            flags.insert(flag.to_string());
        }
    }
    flags
}