//! MODULE: src/config/help.rs
//! OWNS: Parsing `help.md` comment tags (`<!-- @model | @engine | @variant -->`) and profile lookups.
//! DEPENDS_ON: std
//! INVARIANTS: Missing or empty `help.md` files return an empty map without errors.
//! TESTS: tests/config_tests.rs

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Map keyed by `(model_key, engine_tag, variant)` in lowercase.
pub type HelpMap = HashMap<(String, String, String), String>;

/// Reads and parses `help.md` from disk (returns empty map if unreadable).
pub fn parse_help_markdown(path: &Path) -> HelpMap {
    fs::read_to_string(path)
        .map(|s| parse_help_markdown_str(&s))
        .unwrap_or_default()
}

/// Parses tagged Markdown blocks into a `HelpMap`.
pub fn parse_help_markdown_str(content: &str) -> HelpMap {
    let mut map = HelpMap::new();
    let mut current_key: Option<(String, String, String)> = None;
    let mut buf = Vec::<&str>::new();

    let flush = |map: &mut HelpMap, key: &mut Option<(String, String, String)>, buf: &mut Vec<&str>| {
        if let Some(k) = key.take() {
            let text = buf.join("\n").trim().to_string();
            if !text.is_empty() {
                map.entry(k)
                    .and_modify(|e| {
                        e.push_str("\n\n");
                        e.push_str(&text);
                    })
                    .or_insert(text);
            }
        }
        buf.clear();
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(inner) = trimmed
            .strip_prefix("<!--")
            .and_then(|s| s.strip_suffix("-->"))
            && inner.contains("@model:")
        {
            flush(&mut map, &mut current_key, &mut buf);
            current_key = Some(parse_tag_header(inner));
            continue;
        }
        if current_key.is_some() {
            buf.push(line);
        }
    }
    flush(&mut map, &mut current_key, &mut buf);
    map
}

fn parse_tag_header(inner: &str) -> (String, String, String) {
    let mut model = String::new();
    let mut engine = "general".to_string();
    let mut variant = String::new();
    for part in inner.split('|') {
        let p = part.trim();
        if let Some(v) = p.strip_prefix("@model:") {
            model = v.trim().to_ascii_lowercase();
        } else if let Some(v) = p.strip_prefix("@engine:") {
            engine = v.trim().to_ascii_lowercase();
        } else if let Some(v) = p.strip_prefix("@variant:") {
            variant = v.trim().to_ascii_lowercase();
        }
    }
    (model, engine, variant)
}

/// Collects matching help sections in display order: general -> engine -> variant -> global engine.
pub fn lookup_help(
    map: &HelpMap,
    help_key: &str,
    engine_tag: &str,
    variant: &str,
) -> Vec<(String, String)> {
    let mk = help_key.trim().to_ascii_lowercase();
    let ek = engine_tag.trim().to_ascii_lowercase();
    let vk = variant.trim().to_ascii_lowercase();
    let mut eng_keys = Vec::new();
    if !ek.is_empty() {
        eng_keys.push(ek.clone());
        if ek == "llama_cpp" {
            eng_keys.push("llama.cpp".to_string());
        } else if ek == "llama.cpp" {
            eng_keys.push("llama_cpp".to_string());
        }
    }
    let mut out = Vec::new();

    if !mk.is_empty() {
        if let Some(t) = map.get(&(mk.clone(), "general".to_string(), String::new())) {
            out.push(("Model Notes".to_string(), t.clone()));
        }
        for k in &eng_keys {
            if let Some(t) = map.get(&(mk.clone(), k.clone(), String::new())) {
                out.push((format!("Engine Notes ({k})"), t.clone()));
                break;
            }
        }
        if !vk.is_empty() {
            for k in &eng_keys {
                if let Some(t) = map.get(&(mk.clone(), k.clone(), vk.clone())) {
                    out.push((format!("Variant Notes ({vk})"), t.clone()));
                    break;
                }
            }
        }
    }
    for k in &eng_keys {
        if let Some(t) = map.get(&("*".to_string(), k.clone(), String::new())) {
            out.push((format!("Global {k} Notes"), t.clone()));
            break;
        }
    }
    out
}