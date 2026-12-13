//! MODULE: src/gguf/scanner.rs
//! OWNS: Format-aware recursive model directory scanner (`.gguf`, `.basalt`, `.json`).
//! DEPENDS_ON: std
//! INVARIANTS: Returns sorted relative paths without panicking on missing or unreadable folders.
//! TESTS: tests/schema_gguf_tests.rs

use std::fs;
use std::path::Path;

/// Recursively scans `root` for files matching any extension in `exts` (case-insensitive).
pub fn scan_models_for_extensions(root: &str, exts: &[&str]) -> Vec<String> {
    let trimmed = root.trim();
    if trimmed.is_empty() || exts.is_empty() {
        return Vec::new();
    }
    let root_path = Path::new(trimmed);
    if !root_path.is_dir() {
        return Vec::new();
    }
    let mut found = Vec::new();
    walk_dir(root_path, root_path, exts, 0, &mut found);
    found.sort_by_key(|s| s.to_ascii_lowercase());
    found
}

/// Convenience wrapper scanning strictly for `.gguf` files.
pub fn scan_gguf_models(root: &str) -> Vec<String> {
    scan_models_for_extensions(root, &["gguf"])
}

fn walk_dir(root: &Path, cur: &Path, exts: &[&str], depth: u8, out: &mut Vec<String>) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    for ent in entries.flatten() {
        let path = ent.path();
        if path.is_dir() {
            walk_dir(root, &path, exts, depth + 1, out);
        } else if let Some(ext) = path.extension().and_then(|s| s.to_str())
            && exts.iter().any(|want| ext.eq_ignore_ascii_case(want))
            && let Ok(rel) = path.strip_prefix(root)
        {
            out.push(rel.to_string_lossy().into_owned());
        }
    }
}