use super::schema::{slugify, RoutingSet, StackConfig};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
enum JsonVal {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

impl JsonVal {
    fn as_object_mut(&mut self) -> Option<&mut Vec<(String, JsonVal)>> {
        match self {
            JsonVal::Object(entries) => Some(entries),
            _ => None,
        }
    }

    fn obj_get(&self, key: &str) -> Option<&JsonVal> {
        match self {
            JsonVal::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn obj_get_mut(&mut self, key: &str) -> Option<&mut JsonVal> {
        match self {
            JsonVal::Object(entries) => entries.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn obj_set(&mut self, key: &str, val: JsonVal) {
        if let Some(entries) = self.as_object_mut() {
            if let Some((_, existing)) = entries.iter_mut().find(|(k, _)| k == key) {
                *existing = val;
            } else {
                entries.push((key.to_string(), val));
            }
        }
    }

    fn obj_remove(&mut self, key: &str) -> bool {
        if let Some(entries) = self.as_object_mut() {
            let before = entries.len();
            entries.retain(|(k, _)| k != key);
            entries.len() != before
        } else {
            false
        }
    }

    fn to_pretty_json(&self) -> String {
        let mut out = String::new();
        self.write_pretty(&mut out, 0);
        out.push('\n');
        out
    }

    fn write_pretty(&self, out: &mut String, indent: usize) {
        match self {
            JsonVal::Null => out.push_str("null"),
            JsonVal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            JsonVal::Number(n) => out.push_str(n),
            JsonVal::Str(s) => write_json_escaped(out, s),
            JsonVal::Array(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push_str("[\n");
                let child_indent = indent + 2;
                for (i, item) in items.iter().enumerate() {
                    push_spaces(out, child_indent);
                    item.write_pretty(out, child_indent);
                    if i + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                push_spaces(out, indent);
                out.push(']');
            }
            JsonVal::Object(entries) => {
                if entries.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str("{\n");
                let child_indent = indent + 2;
                for (i, (k, v)) in entries.iter().enumerate() {
                    push_spaces(out, child_indent);
                    write_json_escaped(out, k);
                    out.push_str(": ");
                    v.write_pretty(out, child_indent);
                    if i + 1 < entries.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                push_spaces(out, indent);
                out.push('}');
            }
        }
    }
}

fn push_spaces(out: &mut String, n: usize) {
    for _ in 0..n {
        out.push(' ');
    }
}

fn write_json_escaped(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        let trimmed = src.strip_prefix('\u{feff}').unwrap_or(src);
        Self {
            src: trimmed,
            bytes: trimmed.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while let Some(b) = self.peek() {
                if b.is_ascii_whitespace() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos + 1 < self.bytes.len() && self.bytes[self.pos] == b'/' {
                if self.bytes[self.pos + 1] == b'/' {
                    self.pos += 2;
                    while let Some(b) = self.peek() {
                        self.pos += 1;
                        if b == b'\n' {
                            break;
                        }
                    }
                    continue;
                }
                if self.bytes[self.pos + 1] == b'*' {
                    self.pos += 2;
                    while self.pos + 1 < self.bytes.len() {
                        if self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/' {
                            self.pos += 2;
                            break;
                        }
                        self.pos += 1;
                    }
                    continue;
                }
            }
            break;
        }
    }

    fn parse_root(mut self) -> Result<JsonVal, String> {
        self.skip_ws_and_comments();
        let val = self.parse_value()?;
        self.skip_ws_and_comments();
        if self.pos < self.bytes.len() {
            return Err(format!("Unexpected trailing content at byte {}", self.pos));
        }
        Ok(val)
    }

    fn parse_value(&mut self) -> Result<JsonVal, String> {
        self.skip_ws_and_comments();
        let Some(b) = self.peek() else {
            return Err("Unexpected end of JSON input".to_string());
        };
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonVal::Str),
            b't' => self.expect_literal("true").map(|()| JsonVal::Bool(true)),
            b'f' => self.expect_literal("false").map(|()| JsonVal::Bool(false)),
            b'n' => self.expect_literal("null").map(|()| JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!(
                "Unexpected character '{}' at byte {}",
                other as char, self.pos
            )),
        }
    }

    fn expect_literal(&mut self, lit: &str) -> Result<(), String> {
        if self.src[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("Expected '{lit}' at byte {}", self.pos))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("Expected '\"' at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(esc) = self.peek() else {
                    return Err("Unterminated string escape".to_string());
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.pos + 4 > self.bytes.len() {
                            return Err("Incomplete \\u escape".to_string());
                        }
                        let hex = &self.src[self.pos..self.pos + 4];
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| format!("Invalid \\u escape: {hex}"))?;
                        self.pos += 4;
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    other => out.push(other as char),
                }
            } else {
                let ch = self.src[self.pos..]
                    .chars()
                    .next()
                    .ok_or_else(|| "Invalid UTF-8 in JSON string".to_string())?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("Unterminated JSON string".to_string())
    }

    fn parse_number(&mut self) -> Result<JsonVal, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut has_digits = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                has_digits = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digits {
            return Err(format!("Invalid JSON number at byte {start}"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        Ok(JsonVal::Number(self.src[start..self.pos].to_string()))
    }

    fn parse_array(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(JsonVal::Array(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        return Ok(JsonVal::Array(items));
                    }
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonVal::Array(items));
                }
                _ => return Err(format!("Expected ',' or ']' in array at byte {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(JsonVal::Object(entries));
            }
            let key = self.parse_string()?;
            self.skip_ws_and_comments();
            if self.peek() != Some(b':') {
                return Err(format!("Expected ':' after key '{key}' at byte {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            if let Some((_, existing)) = entries.iter_mut().find(|(k, _)| k == &key) {
                *existing = val;
            } else {
                entries.push((key, val));
            }
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        return Ok(JsonVal::Object(entries));
                    }
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonVal::Object(entries));
                }
                _ => return Err(format!("Expected ',' or '}}' in object at byte {}", self.pos)),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenCodeSyncResult {
    pub config_path: PathBuf,
    pub provider_key: String,
    pub model_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenCodeRemoveResult {
    pub config_path: PathBuf,
    pub provider_key: String,
    pub was_removed: bool,
}

pub fn opencode_provider_key(set: &RoutingSet) -> String {
    let key = slugify(&set.name);
    if !key.is_empty() {
        return key;
    }
    let id_key = slugify(&set.id);
    if !id_key.is_empty() {
        return id_key;
    }
    "routing-set".to_string()
}

pub fn resolve_opencode_config_path(cfg: &StackConfig) -> Result<PathBuf, String> {
    let configured = cfg.opencode_config_path.trim();
    if !configured.is_empty() {
        return Ok(PathBuf::from(configured));
    }
    if let Ok(env_path) = std::env::var("OPENCODE_CONFIG") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed).join("opencode").join("opencode.json"));
        }
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed)
                .join(".config")
                .join("opencode")
                .join("opencode.json"));
        }
    }
    Err("Could not resolve OpenCode config path — set $OPENCODE_CONFIG or configure it in Setup -> Paths & Folders.".to_string())
}

fn normalized_base_url(cfg: &StackConfig) -> String {
    let raw_h = cfg.server_host.trim();
    let host = if raw_h.is_empty() || raw_h == "0.0.0.0" || raw_h == "::" || raw_h == "[::]" {
        "127.0.0.1"
    } else {
        raw_h
    };
    let port = if cfg.server_port == 0 { 8080 } else { cfg.server_port };
    if host.contains(':') && !host.starts_with('[') {
        format!("http://[{host}]:{port}/v1")
    } else {
        format!("http://{host}:{port}/v1")
    }
}

pub fn sync_routing_set_to_opencode_json(
    existing_raw: Option<&str>,
    cfg: &StackConfig,
    set: &RoutingSet,
) -> Result<(String, String, usize), String> {
    if set.profile_ids.is_empty() {
        return Err(format!(
            "Routing Set '{}' has no linked profiles to sync to OpenCode.",
            set.name
        ));
    }

    let mut root = match existing_raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let parsed = JsonParser::new(raw)
                .parse_root()
                .map_err(|e| format!("Failed to parse existing opencode.json: {e}"))?;
            if !matches!(parsed, JsonVal::Object(_)) {
                return Err("Existing opencode.json root must be a JSON object.".to_string());
            }
            parsed
        }
        None => JsonVal::Object(vec![(
            "$schema".to_string(),
            JsonVal::Str("https://opencode.ai/config.json".to_string()),
        )]),
    };

    if root.obj_get("$schema").is_none()
        && let Some(entries) = root.as_object_mut()
    {
        entries.insert(
            0,
            (
                "$schema".to_string(),
                JsonVal::Str("https://opencode.ai/config.json".to_string()),
            ),
        );
    }

    if !matches!(root.obj_get("provider"), Some(JsonVal::Object(_))) {
        root.obj_set("provider", JsonVal::Object(Vec::new()));
    }

    let provider_key = opencode_provider_key(set);
    let provider_label = if set.name.trim().is_empty() {
        provider_key.clone()
    } else {
        set.name.trim().to_string()
    };

    let existing_provider = root
        .obj_get("provider")
        .and_then(|p| p.obj_get(&provider_key))
        .cloned();

    // Preserve existing apiKey & extra options if this provider already existed
    let mut options_obj = existing_provider
        .as_ref()
        .and_then(|p| p.obj_get("options"))
        .filter(|v| matches!(v, JsonVal::Object(_)))
        .cloned()
        .unwrap_or_else(|| JsonVal::Object(Vec::new()));
    options_obj.obj_set("baseURL", JsonVal::Str(normalized_base_url(cfg)));
    if options_obj.obj_get("apiKey").is_none() {
        options_obj.obj_set("apiKey", JsonVal::Str("local".to_string()));
    }

    let existing_models = existing_provider
        .as_ref()
        .and_then(|p| p.obj_get("models"))
        .filter(|v| matches!(v, JsonVal::Object(_)))
        .cloned();

    let mut model_entries: Vec<(String, JsonVal)> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    for pid in &set.profile_ids {
        let Some(prof) = cfg.find_profile(pid) else {
            continue;
        };
        let model_id = prof.swap_model_id();
        if model_id.is_empty() || !seen_ids.insert(model_id.clone()) {
            continue;
        }
        let alias_t = prof.single.alias.trim();
        let display_name = if !alias_t.is_empty() {
            alias_t.to_string()
        } else if !prof.name.trim().is_empty() {
            prof.name.trim().to_string()
        } else {
            model_id.clone()
        };

        let mut model_obj = existing_models
            .as_ref()
            .and_then(|m| m.obj_get(&model_id))
            .filter(|v| matches!(v, JsonVal::Object(_)))
            .cloned()
            .unwrap_or_else(|| JsonVal::Object(Vec::new()));
        model_obj.obj_set("name", JsonVal::Str(display_name));
        model_entries.push((model_id, model_obj));
    }

    if model_entries.is_empty() {
        return Err(format!(
            "No valid linked profiles found in Routing Set '{}'.",
            set.name
        ));
    }
    let model_count = model_entries.len();

    let mut provider_obj = existing_provider
        .filter(|v| matches!(v, JsonVal::Object(_)))
        .unwrap_or_else(|| JsonVal::Object(Vec::new()));
    provider_obj.obj_set(
        "npm",
        JsonVal::Str("@ai-sdk/openai-compatible".to_string()),
    );
    provider_obj.obj_set("name", JsonVal::Str(provider_label));
    provider_obj.obj_set("options", options_obj);
    provider_obj.obj_set("models", JsonVal::Object(model_entries));

    if let Some(providers) = root.obj_get_mut("provider") {
        providers.obj_set(&provider_key, provider_obj);
    }

    Ok((root.to_pretty_json(), provider_key, model_count))
}

pub fn remove_routing_set_from_opencode_json(
    existing_raw: &str,
    set: &RoutingSet,
) -> Result<(String, String, bool), String> {
    let provider_key = opencode_provider_key(set);
    let mut root = JsonParser::new(existing_raw)
        .parse_root()
        .map_err(|e| format!("Failed to parse existing opencode.json: {e}"))?;
    let removed = root
        .obj_get_mut("provider")
        .map(|p| p.obj_remove(&provider_key))
        .unwrap_or(false);
    Ok((root.to_pretty_json(), provider_key, removed))
}

pub fn sync_routing_set_to_opencode(
    cfg: &StackConfig,
    set: &RoutingSet,
) -> Result<OpenCodeSyncResult, String> {
    let path = resolve_opencode_config_path(cfg)?;
    let existing = if path.exists() {
        Some(
            fs::read_to_string(&path)
                .map_err(|e| format!("Failed reading {}: {e}", path.display()))?,
        )
    } else {
        None
    };

    let (json_out, provider_key, model_count) =
        sync_routing_set_to_opencode_json(existing.as_deref(), cfg, set)?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    fs::write(&path, json_out)
        .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;

    Ok(OpenCodeSyncResult {
        config_path: path,
        provider_key,
        model_count,
    })
}

pub fn remove_routing_set_from_opencode(
    cfg: &StackConfig,
    set: &RoutingSet,
) -> Result<OpenCodeRemoveResult, String> {
    let path = resolve_opencode_config_path(cfg)?;
    let provider_key = opencode_provider_key(set);
    if !path.exists() {
        return Ok(OpenCodeRemoveResult {
            config_path: path,
            provider_key,
            was_removed: false,
        });
    }
    let existing = fs::read_to_string(&path)
        .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let (json_out, provider_key, was_removed) =
        remove_routing_set_from_opencode_json(&existing, set)?;
    if was_removed {
        fs::write(&path, json_out)
            .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    }
    Ok(OpenCodeRemoveResult {
        config_path: path,
        provider_key,
        was_removed,
    })
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::config::ModelProfile;

    fn sample_cfg_with_three_profiles() -> (StackConfig, RoutingSet) {
        let mut cfg = StackConfig::default();
        cfg.server_host = "0.0.0.0".to_string();
        cfg.server_port = 8080;

        let mut p1 = ModelProfile::default();
        p1.id = "zeta-first".to_string();
        p1.name = "Zeta Profile".to_string();
        p1.single.use_alias = true;
        p1.single.alias = "Zeta 35B".to_string();

        let mut p2 = ModelProfile::default();
        p2.id = "alpha-second".to_string();
        p2.name = "Alpha Profile".to_string();
        p2.single.use_alias = true;
        p2.single.alias = "Alpha 27B".to_string();

        let mut p3 = ModelProfile::default();
        p3.id = "mid-no-alias".to_string();
        p3.name = "Mid Fallback Name".to_string();
        p3.single.use_alias = false;
        p3.single.alias = String::new();

        cfg.groups[0].profiles = vec![p1, p2, p3];
        let set = RoutingSet {
            id: "daily-set".to_string(),
            name: "Daily Coding Set".to_string(),
            description: String::new(),
            mode: "llama_swap".to_string(),
            no_models_autoload: false,
            profile_ids: vec![
                "zeta-first".to_string(),
                "alpha-second".to_string(),
                "mid-no-alias".to_string(),
            ],
            peers: Vec::new(),
            concurrent_groups: Vec::new(),
        };
        (cfg, set)
    }

    #[test]
    fn opencode_sync_preserves_ui_order_other_providers_and_existing_apikey() {
        let (cfg, set) = sample_cfg_with_three_profiles();
        let existing = r#"{
  "$schema": "https://opencode.ai/config.json",
  "provider": {
    "local": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Local (AI Control Center)",
      "options": { "baseURL": "http://127.0.0.1:8080/v1", "apiKey": "keep-me" },
      "models": { "existing-model": { "name": "Existing" } }
    },
    "daily-coding-set": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Old Name",
      "options": { "baseURL": "http://127.0.0.1:9999/v1", "apiKey": "custom-secret" },
      "models": {
        "stale-model": { "name": "Stale" },
        "Zeta 35B": { "name": "Old Zeta", "limit": { "context": 65536 } }
      }
    }
  }
}"#;

        let (out, key, count) =
            sync_routing_set_to_opencode_json(Some(existing), &cfg, &set).expect("sync ok");
        assert_eq!(key, "daily-coding-set");
        assert_eq!(count, 3);

        // Exact UI order preserved (Zeta -> Alpha -> mid-no-alias, NOT alphabetical)
        let pos_zeta = out.find("\"Zeta 35B\":").expect("Zeta present");
        let pos_alpha = out.find("\"Alpha 27B\":").expect("Alpha present");
        let pos_mid = out.find("\"mid-no-alias\":").expect("Mid present");
        assert!(pos_zeta < pos_alpha && pos_alpha < pos_mid);

        // Fallback name used when alias is empty, stale model removed, extra model fields & apiKey preserved
        assert!(out.contains("\"name\": \"Mid Fallback Name\""));
        assert!(!out.contains("stale-model"));
        assert!(out.contains("\"context\": 65536"));
        assert!(out.contains("\"apiKey\": \"custom-secret\""));
        assert!(out.contains("\"baseURL\": \"http://127.0.0.1:8080/v1\""));
        assert!(out.contains("\"local\":"));
        assert!(out.contains("\"existing-model\":"));

        // Re-parses cleanly as valid JSON
        assert!(JsonParser::new(&out).parse_root().is_ok());
    }

    #[test]
    fn opencode_remove_deletes_only_target_provider_and_preserves_others() {
        let (cfg, set) = sample_cfg_with_three_profiles();
        let (synced, _, _) =
            sync_routing_set_to_opencode_json(None, &cfg, &set).expect("fresh sync ok");
        assert!(synced.contains("\"$schema\": \"https://opencode.ai/config.json\""));
        assert!(synced.contains("\"daily-coding-set\":"));

        let (after_rm, key, removed) =
            remove_routing_set_from_opencode_json(&synced, &set).expect("remove ok");
        assert_eq!(key, "daily-coding-set");
        assert!(removed);
        assert!(!after_rm.contains("\"daily-coding-set\":"));
        assert!(after_rm.contains("\"$schema\": \"https://opencode.ai/config.json\""));

        let (_, _, removed_again) =
            remove_routing_set_from_opencode_json(&after_rm, &set).expect("second remove ok");
        assert!(!removed_again);
    }
}