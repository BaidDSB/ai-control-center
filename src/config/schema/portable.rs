use serde::{Deserialize, Serialize};
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PortableProfileBundle {
    #[serde(default = "default_bundle_version")]
    pub format_version: u32,
    #[serde(default)]
    pub model_filename_hint: String,
    pub profile: ModelProfile,
}

fn default_bundle_version() -> u32 {
    1
}

fn file_basename_only(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

impl ModelProfile {
    /// Returns a shareable copy with machine-local folders and LAN endpoints stripped.
    pub fn to_portable_bundle(&self) -> PortableProfileBundle {
        let mut clean = self.clone();
        clean.engine_dir_override.clear();
        let model_hint = file_basename_only(&clean.single.model_rel_path);
        clean.single.model_rel_path = model_hint.clone();
        clean.single.mmproj_rel_path = file_basename_only(&clean.single.mmproj_rel_path);
        clean.single.mtp_draft_model_rel = file_basename_only(&clean.single.mtp_draft_model_rel);
        clean.single.rpc_endpoint.clear();
        PortableProfileBundle {
            format_version: 1,
            model_filename_hint: model_hint,
            profile: clean,
        }
    }

    pub fn to_portable_toml(&self) -> Result<String, String> {
        toml::to_string_pretty(&self.to_portable_bundle()).map_err(|e| e.to_string())
    }

    pub fn from_portable_toml(raw: &str, scanned_models: &[String]) -> Result<ModelProfile, String> {
        let bundle: PortableProfileBundle =
            toml::from_str(raw).map_err(|e| format!("Invalid profile TOML: {e}"))?;
        let mut prof = bundle.profile;
        prof.engine_dir_override.clear();
        prof.single.rpc_endpoint.clear();

        let hint = if !bundle.model_filename_hint.trim().is_empty() {
            file_basename_only(&bundle.model_filename_hint)
        } else {
            file_basename_only(&prof.single.model_rel_path)
        };
        if !hint.is_empty() {
            let matched = scanned_models.iter().find(|m| {
                file_basename_only(m).eq_ignore_ascii_case(&hint)
            });
            prof.single.model_rel_path = matched.cloned().unwrap_or(hint);
        }
        Ok(prof)
    }
}

