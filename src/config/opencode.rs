//! MODULE: src/config/opencode.rs
//! OWNS: Zero-dependency `opencode.json` provider sync and removal in exact Routing Set UI order.
//! DEPENDS_ON: config::{app_config::AppConfig, model::slugify_id, routing::RoutingSet}, platform
//! INVARIANTS: Never clobbers unrelated providers or top-level keys in `opencode.json`.
//! TESTS: tests/config_tests.rs

use super::app_config::AppConfig;
use super::model::slugify_id;
use super::routing::RoutingSet;
use crate::platform::normalize_probe_host;
use std::fs;
use std::path::{Path, PathBuf};

/// Deterministic OpenCode provider key for a Routing Set (`acc-<slug>`).
pub fn opencode_provider_id(set: &RoutingSet) -> String {
    format!("acc-{}", slugify_id(&set.name))
}

/// Resolves target `opencode.json`: explicit config override -> `$OPENCODE_CONFIG` -> user default.
pub fn resolve_opencode_config_path(cfg: &AppConfig) -> Option<PathBuf> {
    if !cfg.paths.opencode_config.trim().is_empty() {
        return Some(PathBuf::from(cfg.paths.opencode_config.trim()));
    }
    if let Ok(env_p) = std::env::var("OPENCODE_CONFIG")
        && !env_p.trim().is_empty()
    {
        return Some(PathBuf::from(env_p.trim()));
    }
    #[cfg(windows)]
    let base = std::env::var("USERPROFILE").ok().map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var("HOME").ok().map(PathBuf::from);
    base.map(|h| h.join(".config").join("opencode").join("opencode.json"))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn build_provider_block_json(cfg: &AppConfig, set: &RoutingSet) -> Result<String, String> {
    let host = normalize_probe_host(&cfg.network.server_host);
    let base_url = format!("http://{host}:{}/v1", cfg.network.server_port);

    let mut model_entries = Vec::new();
    for pid in &set.profile_ids {
        if let Some(p) = cfg.find_profile(pid) {
            let model_id = p.swap_model_id();
            let display = if p.name.trim().is_empty() {
                model_id.clone()
            } else {
                p.name.trim().to_string()
            };
            model_entries.push(format!(
                "        \"{}\": {{ \"name\": \"{}\" }}",
                json_escape(&model_id),
                json_escape(&display)
            ));
        }
    }
    if model_entries.is_empty() {
        return Err(format!("Routing Set '{}' has no valid linked profiles.", set.name));
    }

    Ok(format!(
        "{{\n      \"npm\": \"@ai-sdk/openai-compatible\",\n      \"name\": \"{}\",\n      \"options\": {{ \"baseURL\": \"{}\" }},\n      \"models\": {{\n{}\n      }}\n    }}",
        json_escape(&set.name),
        json_escape(&base_url),
        model_entries.join(",\n")
    ))
}

/// Adds or updates the Routing Set provider block in `opencode.json` preserving other providers.
pub fn sync_routing_set_to_opencode(
    target_path: &Path,
    cfg: &AppConfig,
    set: &RoutingSet,
) -> Result<String, String> {
    let provider_key = opencode_provider_id(set);
    let block = build_provider_block_json(cfg, set)?;
    let raw = if target_path.exists() {
        fs::read_to_string(target_path)
            .map_err(|e| format!("Failed reading {}: {e}", target_path.display()))?
    } else {
        "{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"provider\": {}\n}\n"
            .to_string()
    };

    let updated = upsert_provider_entry(&raw, &provider_key, &block)?;
    if let Some(parent) = target_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(target_path, updated)
        .map_err(|e| format!("Failed writing {}: {e}", target_path.display()))?;
    Ok(provider_key)
}

/// Removes only the target Routing Set's provider block from `opencode.json`.
pub fn remove_routing_set_from_opencode(
    target_path: &Path,
    set: &RoutingSet,
) -> Result<bool, String> {
    if !target_path.exists() {
        return Ok(false);
    }
    let provider_key = opencode_provider_id(set);
    let raw = fs::read_to_string(target_path)
        .map_err(|e| format!("Failed reading {}: {e}", target_path.display()))?;
    let Some(updated) = remove_provider_entry(&raw, &provider_key)? else {
        return Ok(false);
    };
    fs::write(target_path, updated)
        .map_err(|e| format!("Failed writing {}: {e}", target_path.display()))?;
    Ok(true)
}

/// Finds the `(open_brace, close_brace)` byte indices of a JSON object value for `key` within `slice`.
fn find_object_value_span(src: &str, scope_start: usize, scope_end: usize, key: &str) -> Option<(usize, usize, usize)> {
    let bytes = src.as_bytes();
    let mut i = scope_start;
    let mut depth = 0usize;
    while i < scope_end {
        match bytes[i] {
            b'"' => {
                let str_start = i;
                let str_end = scan_json_string(bytes, i)?;
                if depth == 1 && &src[str_start + 1..str_end] == key {
                    let mut j = skip_ws(bytes, str_end + 1, scope_end);
                    if j < scope_end && bytes[j] == b':' {
                        j = skip_ws(bytes, j + 1, scope_end);
                        if j < scope_end && bytes[j] == b'{' {
                            let obj_end = scan_matching_brace(bytes, j, scope_end)?;
                            return Some((str_start, j, obj_end));
                        }
                    }
                }
                i = str_end + 1;
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

fn upsert_provider_entry(raw: &str, key: &str, value_obj: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let root_start = trimmed
        .find('{')
        .ok_or_else(|| "opencode.json is not a JSON object".to_string())?;
    let root_end = scan_matching_brace(trimmed.as_bytes(), root_start, trimmed.len())
        .ok_or_else(|| "Unclosed root JSON object in opencode.json".to_string())?;

    if let Some((_, prov_open, prov_close)) =
        find_object_value_span(trimmed, root_start, root_end + 1, "provider")
    {
        if let Some((_, val_open, val_close)) =
            find_object_value_span(trimmed, prov_open, prov_close + 1, key)
        {
            let mut out = String::with_capacity(trimmed.len() + value_obj.len());
            out.push_str(&trimmed[..val_open]);
            out.push_str(value_obj);
            out.push_str(&trimmed[val_close + 1..]);
            out.push('\n');
            return Ok(out);
        }
        let inner = trimmed[prov_open + 1..prov_close].trim();
        let entry = format!("    \"{}\": {}", json_escape(key), value_obj);
        let replacement = if inner.is_empty() {
            format!("{{\n{entry}\n  }}")
        } else {
            format!("{{\n    {inner},\n{entry}\n  }}")
        };
        let mut out = String::with_capacity(trimmed.len() + replacement.len());
        out.push_str(&trimmed[..prov_open]);
        out.push_str(&replacement);
        out.push_str(&trimmed[prov_close + 1..]);
        out.push('\n');
        return Ok(out);
    }

    let inner = trimmed[root_start + 1..root_end].trim();
    let prov_field = format!(
        "  \"provider\": {{\n    \"{}\": {}\n  }}",
        json_escape(key),
        value_obj
    );
    let out = if inner.is_empty() {
        format!("{{\n{prov_field}\n}}\n")
    } else {
        format!("{{\n  {inner},\n{prov_field}\n}}\n")
    };
    Ok(out)
}

fn remove_provider_entry(raw: &str, key: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    let root_start = trimmed
        .find('{')
        .ok_or_else(|| "opencode.json is not a JSON object".to_string())?;
    let root_end = scan_matching_brace(trimmed.as_bytes(), root_start, trimmed.len())
        .ok_or_else(|| "Unclosed root JSON object in opencode.json".to_string())?;

    let Some((_, prov_open, prov_close)) =
        find_object_value_span(trimmed, root_start, root_end + 1, "provider")
    else {
        return Ok(None);
    };
    let Some((key_start, _, val_close)) =
        find_object_value_span(trimmed, prov_open, prov_close + 1, key)
    else {
        return Ok(None);
    };

    let bytes = trimmed.as_bytes();
    let after = skip_ws(bytes, val_close + 1, prov_close);
    let (cut_start, cut_end) = if after < prov_close && bytes[after] == b',' {
        (key_start, after + 1)
    } else {
        let mut prev = key_start;
        while prev > prov_open + 1 && bytes[prev - 1].is_ascii_whitespace() {
            prev -= 1;
        }
        if prev > prov_open + 1 && bytes[prev - 1] == b',' {
            (prev - 1, val_close + 1)
        } else {
            (key_start, val_close + 1)
        }
    };

    let mut out = String::with_capacity(trimmed.len());
    out.push_str(&trimmed[..cut_start]);
    out.push_str(&trimmed[cut_end..]);
    out.push('\n');
    Ok(Some(out))
}

fn skip_ws(bytes: &[u8], mut i: usize, end: usize) -> usize {
    while i < end && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn scan_json_string(bytes: &[u8], open_quote: usize) -> Option<usize> {
    let mut i = open_quote + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
        } else if bytes[i] == b'"' {
            return Some(i);
        } else {
            i += 1;
        }
    }
    None
}

fn scan_matching_brace(bytes: &[u8], open: usize, end: usize) -> Option<usize> {
    let mut i = open;
    let mut depth = 0usize;
    while i < end {
        match bytes[i] {
            b'"' => {
                i = scan_json_string(bytes, i)? + 1;
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}