//! MODULE: src/config/portable.rs
//! OWNS: Path-stripped portable `.toml` profile export and filename-relinking import.
//! DEPENDS_ON: config::model::{ModelProfile, make_unique_id}, serde, toml
//! INVARIANTS: Exported bundles never contain absolute local drive paths or private LAN IPs.
//! TESTS: tests/config_tests.rs

use super::model::{ModelProfile, make_unique_id};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Self-contained portable profile snapshot safe to share across machines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableProfileBundle {
    #[serde(default = "default_bundle_ver")]
    pub format_version: u32,
    #[serde(default)]
    pub model_filename_hint: String,
    pub profile: ModelProfile,
}

fn default_bundle_ver() -> u32 {
    2
}

fn bare_filename(raw: &str) -> String {
    Path::new(raw.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
}

impl PortableProfileBundle {
    /// Serializes `prof` with all machine-local directories and paired IDs stripped.
    pub fn to_portable_toml(prof: &ModelProfile) -> Result<String, String> {
        let mut clean = prof.clone();
        let hint = bare_filename(&clean.model_rel_path);
        clean.model_rel_path = hint.clone();
        clean.mmproj_rel_path = bare_filename(&clean.mmproj_rel_path);
        clean.mtp_draft_rel_path = bare_filename(&clean.mtp_draft_rel_path);
        clean.paired_local_profile_id.clear();

        let bundle = Self {
            format_version: 2,
            model_filename_hint: hint,
            profile: clean,
        };
        toml::to_string_pretty(&bundle)
            .map_err(|e| format!("Failed exporting portable profile: {e}"))
    }

    /// Parses a portable profile `.toml`, relinking `model_rel_path` against `scanned_models`.
    pub fn from_portable_toml<'a>(
        raw: &str,
        scanned_models: &[String],
        existing_ids: impl IntoIterator<Item = &'a str>,
    ) -> Result<ModelProfile, String> {
        let bundle: Self = toml::from_str(raw)
            .map_err(|e| format!("Invalid portable profile TOML: {e}"))?;
        let mut prof = bundle.profile;
        let want = if !bundle.model_filename_hint.trim().is_empty() {
            bundle.model_filename_hint.trim().to_string()
        } else {
            bare_filename(&prof.model_rel_path)
        };
        if !want.is_empty()
            && let Some(matched) = scanned_models
                .iter()
                .find(|cand| bare_filename(cand).eq_ignore_ascii_case(&want))
        {
            prof.model_rel_path = matched.clone();
        }
        prof.paired_local_profile_id.clear();
        prof.id = make_unique_id(&prof.name, existing_ids);
        Ok(prof)
    }
}