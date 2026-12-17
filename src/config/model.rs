//! MODULE: src/config/model.rs
//! OWNS: Flat `ModelProfile`, `ModelGroup`, `ModelDirs`, RPC policy, ID slugging, and aux GGUF matching.
//! DEPENDS_ON: serde, std::path
//! INVARIANTS: All engine-specific flags live in `engine_opts`; zero nested `ModelSpec` indirection.
//! TESTS: tests/config_tests.rs

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Per-profile behavior when a Secondary LAN RPC node is unreachable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileRpcPolicy {
    #[default]
    Auto,
    Strict,
    PairedFallback,
}

impl ProfileRpcPolicy {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Strict => "Strict",
            Self::PairedFallback => "Paired",
        }
    }
}

/// Borrowed directory trio for resolving main models, multimodal projectors, and external MTP/drafts.
#[derive(Debug, Clone, Copy)]
pub struct ModelDirs<'a> {
    pub models: &'a str,
    pub mmproj: &'a str,
    pub mtp: &'a str,
}

impl<'a> ModelDirs<'a> {
    pub fn from_models_only(models: &'a str) -> Self {
        Self {
            models,
            mmproj: "",
            mtp: "",
        }
    }

    pub fn effective_mmproj(&self) -> &'a str {
        if self.mmproj.trim().is_empty() {
            self.models
        } else {
            self.mmproj
        }
    }

    pub fn effective_mtp(&self) -> &'a str {
        if self.mtp.trim().is_empty() {
            self.models
        } else {
            self.mtp
        }
    }
}

/// Clean flat v2.0.0 model launch profile (works uniformly across all 8 engine schemas).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelProfile {
    pub id: String,
    pub name: String,
    pub role_tag: String,
    pub description: String,
    pub alias: String,
    pub model_rel_path: String,
    pub ctx_size: u32,
    pub parallel_slots: u32,
    pub use_mmproj: bool,
    pub mmproj_rel_path: String,
    pub use_mtp_draft: bool,
    pub mtp_draft_rel_path: String,
    pub engine_family_id: String,
    pub engine_version_id: String,
    pub host: String,
    pub port: u16,
    pub check_endpoint: String,
    pub disable_cuda_pinned: bool,
    pub use_rpc: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpc_policy: Option<ProfileRpcPolicy>,
    pub paired_local_profile_id: String,
    pub reasoning_family: String,
    pub reasoning_mode: String,
    pub engine_opts: BTreeMap<String, String>,
    pub extra_args: String,
    pub use_manual_flags: bool,
    pub manual_flags: String,
    pub help_key: String,
    pub help_variant: String,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self {
            id: "default-profile".to_string(),
            name: "Default Profile".to_string(),
            role_tag: String::new(),
            description: String::new(),
            alias: String::new(),
            model_rel_path: String::new(),
            ctx_size: 32_768,
            parallel_slots: 1,
            use_mmproj: false,
            mmproj_rel_path: String::new(),
            use_mtp_draft: false,
            mtp_draft_rel_path: String::new(),
            engine_family_id: "llama_cpp".to_string(),
            engine_version_id: "default".to_string(),
            host: "127.0.0.1".to_string(),
            port: 8080,
            check_endpoint: String::new(),
            disable_cuda_pinned: false,
            use_rpc: false,
            rpc_policy: None,
            paired_local_profile_id: String::new(),
            reasoning_family: "none".to_string(),
            reasoning_mode: "off".to_string(),
            engine_opts: BTreeMap::new(),
            extra_args: String::new(),
            use_manual_flags: false,
            manual_flags: String::new(),
            help_key: String::new(),
            help_variant: String::new(),
        }
    }
}

impl ModelProfile {
    /// Model key emitted into `llama-swap.yaml`, `models.ini`, and OpenCode providers.
    pub fn swap_model_id(&self) -> String {
        let a = self.alias.trim();
        if !a.is_empty() {
            return a.to_string();
        }
        let n = self.name.trim();
        if !n.is_empty() {
            return n.to_string();
        }
        self.id.clone()
    }

    /// Reads an engine option string, falling back to `default_val` if absent.
    pub fn opt_str<'a>(&'a self, key: &str, default_val: &'a str) -> &'a str {
        self.engine_opts
            .get(key)
            .map(String::as_str)
            .unwrap_or(default_val)
    }
}

/// Logical model family shown in the sidebar accordion (e.g., "Qwen 4 35B").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelGroup {
    pub title: String,
    pub subtitle: String,
    pub profiles: Vec<ModelProfile>,
}

impl Default for ModelGroup {
    fn default() -> Self {
        Self {
            title: "My First Model".to_string(),
            subtitle: "Starter group".to_string(),
            profiles: vec![ModelProfile::default()],
        }
    }
}

/// Converts arbitrary text into a lowercase ASCII slug (`a-z`, `0-9`, `-`).
pub fn slugify_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed
    }
}

/// Generates a unique ID not already present in `existing`.
pub fn make_unique_id<'a>(base: &str, existing: impl IntoIterator<Item = &'a str>) -> String {
    let taken: HashSet<&str> = existing.into_iter().collect();
    let slug = slugify_id(base);
    if !taken.contains(slug.as_str()) {
        return slug;
    }
    for n in 2..=9999 {
        let cand = format!("{slug}-{n}");
        if !taken.contains(cand.as_str()) {
            return cand;
        }
    }
    format!("{slug}-new")
}

/// Case-insensitive sidebar search matcher across group and profile metadata.
pub fn profile_matches_search(
    group_title: &str,
    group_subtitle: &str,
    prof: &ModelProfile,
    engine_name: &str,
    query: &str,
) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    [
        group_title,
        group_subtitle,
        &prof.name,
        &prof.role_tag,
        &prof.alias,
        &prof.model_rel_path,
        engine_name,
    ]
    .iter()
    .any(|field| field.to_ascii_lowercase().contains(&q))
}

/// Resolves an auxiliary GGUF (`mmproj` or `MTP`) path relative to `aux_dir` (fallback `models_dir`).
pub fn resolve_aux_gguf_path(aux_dir: &str, models_dir: &str, rel_path: &str) -> PathBuf {
    let rel = rel_path.trim();
    if rel.is_empty() {
        return PathBuf::new();
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let base = if aux_dir.trim().is_empty() {
        models_dir.trim()
    } else {
        aux_dir.trim()
    };
    if base.is_empty() {
        p.to_path_buf()
    } else {
        Path::new(base).join(rel)
    }
}

/// Strips a configured directory prefix from an auxiliary file path so configs stay portable.
pub fn strip_aux_prefix(raw: &str, aux_dir: &str, models_dir: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    for prefix in [aux_dir.trim(), models_dir.trim()] {
        if prefix.is_empty() {
            continue;
        }
        if let Ok(rel) = Path::new(trimmed).strip_prefix(Path::new(prefix)) {
            return rel.to_string_lossy().into_owned();
        }
    }
    trimmed.to_string()
}

/// Scores candidate `mmproj` or `MTP` files against `model_rel` by overlapping normalized tokens.
pub fn suggest_matching_aux_gguf(
    model_rel: &str,
    candidates: &[String],
    is_mmproj: bool,
) -> Option<String> {
    if model_rel.trim().is_empty() || candidates.is_empty() {
        return None;
    }
    let tokenize = |s: &str| -> HashSet<String> {
        s.to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| t.len() >= 2 && !matches!(*t, "gguf" | "ud" | "bf16" | "f16" | "q4" | "q8"))
            .map(String::from)
            .collect()
    };
    let model_tokens = tokenize(model_rel);
    let mut best: Option<(usize, &String)> = None;

    for cand in candidates {
        let lower = cand.to_ascii_lowercase();
        let has_tag = if is_mmproj {
            lower.contains("mmproj") || lower.contains("vision") || lower.contains("projector")
        } else {
            lower.contains("mtp") || lower.contains("draft")
        };
        let overlap = tokenize(cand).intersection(&model_tokens).count();
        let score = overlap * 10 + usize::from(has_tag) * 3;
        if overlap > 0 && best.is_none_or(|(b, _)| score > b) {
            best = Some((score, cand));
        }
    }
    best.map(|(_, c)| c.clone())
}