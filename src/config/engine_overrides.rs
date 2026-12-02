use crate::platform::CommandExtPlatform;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{OnceLock, RwLock};

pub const ENGINE_OVERRIDES_FILENAME: &str = "engine_overrides.toml";

pub const STARTER_ENGINE_OVERRIDES_TOML: &str = r#"# External Engine Schema Overrides (Core / Plus / Personal)
# Append new dropdown choices to existing Simple Mode flags or declare brand-new
# controls without recompiling AI Control Center. Click "Reload Overrides" after saving.

[engines.polystrata.extra_select_values]
kv = ["q4_0", "k8v4", "int8k"]
attn_requant = ["q8_0"]

# Example: add a brand-new flag to any engine family (`polystrata`, `rustingstrata`, etc.)
# [[engines.polystrata.extra_options]]
# key = "skip_weight"
# label = "Skip Weight"
# tooltip = "Skip cold experts below routing weight threshold (0.00 = off)."
# hint_tag = "[Speed]"
# cli_flag = "--skip-weight"
# kind = "float"          # select | bool | int | float | text
# default = "0"
# min = 0.0
# max = 1.0
# step = 0.01
# omit_default = true
"#;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EngineOverridesFile {
    pub engines: BTreeMap<String, EngineSchemaOverride>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EngineSchemaOverride {
    /// Extra choices appended to existing Select dropdowns, keyed by option `key` (e.g. "kv").
    pub extra_select_values: BTreeMap<String, Vec<String>>,
    /// Brand-new flags rendered in an "External Overrides" section in Simple Mode.
    pub extra_options: Vec<CustomEngineOption>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CustomEngineOption {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub tooltip: String,
    #[serde(default)]
    pub hint_tag: String,
    pub cli_flag: String,
    /// One of: "select", "bool", "int", "float", "text"
    pub kind: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default = "default_max")]
    pub max: f64,
    #[serde(default = "default_step")]
    pub step: f64,
    #[serde(default = "default_true")]
    pub omit_default: bool,
}

fn default_max() -> f64 {
    100.0
}

fn default_step() -> f64 {
    0.05
}

fn default_true() -> bool {
    true
}

static OVERRIDES_STORE: OnceLock<RwLock<EngineOverridesFile>> = OnceLock::new();
static OVERRIDES_STATUS: OnceLock<RwLock<String>> = OnceLock::new();

fn store() -> &'static RwLock<EngineOverridesFile> {
    OVERRIDES_STORE.get_or_init(|| RwLock::new(EngineOverridesFile::default()))
}

fn set_status(msg: String) {
    let lock = OVERRIDES_STATUS.get_or_init(|| RwLock::new(String::new()));
    if let Ok(mut guard) = lock.write() {
        *guard = msg;
    }
}

pub fn last_overrides_status() -> String {
    OVERRIDES_STATUS
        .get_or_init(|| RwLock::new(String::new()))
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn default_overrides_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        if dir.join(super::schema::CONFIG_FILE_V3).is_file() {
            return dir.join(ENGINE_OVERRIDES_FILENAME);
        }
        if let Ok(cwd) = std::env::current_dir()
            && cwd.join(super::schema::CONFIG_FILE_V3).is_file()
        {
            return cwd.join(ENGINE_OVERRIDES_FILENAME);
        }
        return dir.join(ENGINE_OVERRIDES_FILENAME);
    }
    PathBuf::from(ENGINE_OVERRIDES_FILENAME)
}

pub fn ensure_starter_overrides_file(path: &Path) -> Result<bool, String> {
    if path.exists() {
        return Ok(false);
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating overrides dir {}: {e}", parent.display()))?;
    }
    fs::write(path, STARTER_ENGINE_OVERRIDES_TOML)
        .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    Ok(true)
}

pub fn reload_engine_overrides(path: &Path) -> Result<usize, String> {
    let parsed = if path.is_file() {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
        toml::from_str::<EngineOverridesFile>(&raw)
            .map_err(|e| format!("Invalid TOML in {}: {e}", path.display()))?
    } else {
        EngineOverridesFile::default()
    };

    let total_entries: usize = parsed
        .engines
        .values()
        .map(|e| {
            e.extra_select_values.values().map(Vec::len).sum::<usize>() + e.extra_options.len()
        })
        .sum();

    if let Ok(mut guard) = store().write() {
        *guard = parsed;
    }
    set_status(format!("Overrides loaded ({total_entries})"));
    Ok(total_entries)
}

pub fn init_engine_overrides() {
    let path = default_overrides_path();
    let _ = ensure_starter_overrides_file(&path);
    if let Err(err) = reload_engine_overrides(&path) {
        set_status(err);
    }
}

pub fn reload_default_engine_overrides() {
    let path = default_overrides_path();
    if let Err(err) = ensure_starter_overrides_file(&path) {
        set_status(err);
        return;
    }
    if let Err(err) = reload_engine_overrides(&path) {
        set_status(err);
    }
}

pub fn open_overrides_file_in_editor() {
    let path = default_overrides_path();
    if let Err(err) = ensure_starter_overrides_file(&path) {
        set_status(err);
        return;
    }
    #[cfg(target_os = "windows")]
    let spawn_res = Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .no_window()
        .spawn();
    #[cfg(target_os = "macos")]
    let spawn_res = Command::new("open").arg(&path).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let spawn_res = Command::new("xdg-open").arg(&path).spawn();

    if let Err(e) = spawn_res {
        set_status(format!("Could not open {}: {e}", path.display()));
    }
}

pub fn merged_select_options(schema_id: &str, opt_key: &str, base: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = base.iter().map(|s| (*s).to_string()).collect();
    if let Ok(guard) = store().read()
        && let Some(eng) = guard.engines.get(schema_id)
        && let Some(extras) = eng.extra_select_values.get(opt_key)
    {
        for val in extras {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(trimmed)) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

pub fn extra_options_for_schema(schema_id: &str) -> Vec<CustomEngineOption> {
    store()
        .read()
        .ok()
        .and_then(|g| g.engines.get(schema_id).map(|e| e.extra_options.clone()))
        .unwrap_or_default()
}

pub fn append_override_cli_args<'a, F>(schema_id: &str, mut get_opt: F, out: &mut Vec<String>)
where
    F: FnMut(&str) -> Option<&'a str>,
{
    let extras = extra_options_for_schema(schema_id);
    for opt in extras {
        let raw = get_opt(&opt.key)
            .map(str::trim)
            .unwrap_or(opt.default.trim());
        match opt.kind.trim().to_ascii_lowercase().as_str() {
            "bool" => {
                let on = matches!(raw.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on");
                if on && !opt.cli_flag.trim().is_empty() {
                    out.push(opt.cli_flag.trim().to_string());
                }
            }
            "select" => {
                if raw.is_empty()
                    || (opt.omit_default
                        && (raw.eq_ignore_ascii_case(opt.default.trim())
                            || raw.eq_ignore_ascii_case("default")
                            || raw.eq_ignore_ascii_case("off")))
                {
                    continue;
                }
                out.push(opt.cli_flag.trim().to_string());
                out.push(raw.to_string());
            }
            "int" => {
                let Ok(v) = raw.parse::<i64>() else { continue; };
                let def = opt.default.trim().parse::<i64>().unwrap_or(0);
                if opt.omit_default && v == def {
                    continue;
                }
                out.push(opt.cli_flag.trim().to_string());
                out.push(v.to_string());
            }
            "float" => {
                let Ok(v) = raw.parse::<f64>() else { continue; };
                let def = opt.default.trim().parse::<f64>().unwrap_or(0.0);
                if opt.omit_default && (v - def).abs() < 1e-6 {
                    continue;
                }
                out.push(opt.cli_flag.trim().to_string());
                let formatted = format!("{v:.3}");
                let clean = formatted.trim_end_matches('0').trim_end_matches('.');
                out.push(if clean.is_empty() {
                    "0".to_string()
                } else {
                    clean.to_string()
                });
            }
            _ => {
                if raw.is_empty() || (opt.omit_default && raw == opt.default.trim()) {
                    continue;
                }
                out.push(opt.cli_flag.trim().to_string());
                out.push(raw.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_toml_parses_cleanly() {
        let parsed: EngineOverridesFile =
            toml::from_str(STARTER_ENGINE_OVERRIDES_TOML).expect("starter TOML must parse");
        let poly = parsed
            .engines
            .get("polystrata")
            .expect("polystrata section");
        assert!(poly.extra_select_values["kv"].contains(&"q4_0".to_string()));
        assert!(poly.extra_select_values["kv"].contains(&"k8v4".to_string()));
    }
}