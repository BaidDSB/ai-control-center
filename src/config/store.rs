//! MODULE: src/config/store.rs
//! OWNS: Loading/saving `config.toml` and one-time non-destructive v1.9 (`control_center_config_v3.toml`) migration.
//! DEPENDS_ON: config::{app_config::AppConfig, legacy_v19}, toml
//! INVARIANTS: Backs up corrupt configs; leaves original `control_center_config_v3.toml` untouched on migration.
//! TESTS: tests/config_tests.rs

use super::app_config::{AppConfig, CONFIG_SCHEMA_VERSION};
use super::legacy_v19::{LEGACY_V19_FILENAME, convert_v19_toml_str};
use std::fs;
use std::path::Path;

pub const CONFIG_FILENAME: &str = "config.toml";

/// Creates a clean starter `AppConfig` for fresh Core / Plus installs.
pub fn default_starter_config() -> AppConfig {
    AppConfig::default()
}

/// Loads `<config_dir>/config.toml`, auto-migrating v1.9 `control_center_config_v3.toml` on first launch.
pub fn load_config(
    config_dir: &Path,
    default_fn: Option<fn() -> AppConfig>,
    post_load_fn: Option<fn(&mut AppConfig)>,
) -> (AppConfig, Option<String>) {
    let path = config_dir.join(CONFIG_FILENAME);
    let mut note: Option<String> = None;

    let mut cfg = if path.exists() {
        match fs::read_to_string(&path).and_then(|raw| {
            toml::from_str::<AppConfig>(&raw)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
        }) {
            Ok(parsed) if !parsed.groups.is_empty() => parsed,
            Ok(_) => {
                note = Some("Config had no model groups; restored starter defaults.".to_string());
                default_fn.map(|f| f()).unwrap_or_else(default_starter_config)
            }
            Err(err) => {
                let bak = config_dir.join("config.corrupt.bak.toml");
                let _ = fs::copy(&path, &bak);
                note = Some(format!(
                    "Could not parse {CONFIG_FILENAME} ({err}); backed up to config.corrupt.bak.toml."
                ));
                default_fn.map(|f| f()).unwrap_or_else(default_starter_config)
            }
        }
    } else {
        let v19_path = config_dir.join(LEGACY_V19_FILENAME);
        let fresh = if v19_path.is_file()
            && let Ok(raw) = fs::read_to_string(&v19_path)
            && let Ok(migrated) = convert_v19_toml_str(&raw)
        {
            note = Some(format!(
                "Migrated v1.9 {LEGACY_V19_FILENAME} -> {CONFIG_FILENAME} (original preserved)."
            ));
            migrated
        } else {
            default_fn.map(|f| f()).unwrap_or_else(default_starter_config)
        };
        let _ = save_config(config_dir, &fresh);
        fresh
    };

    if cfg.config_version == 0 { cfg.config_version = CONFIG_SCHEMA_VERSION; }
    if cfg.engines.is_empty() { cfg.engines.push(Default::default()); }
    if cfg.groups.is_empty() { cfg.groups.push(Default::default()); }
    if cfg.routing_sets.is_empty() { cfg.routing_sets.push(Default::default()); }
    cfg.clamp_selections();

    if let Some(hook) = post_load_fn {
        hook(&mut cfg);
        cfg.clamp_selections();
    }

    (cfg, note)
}

/// Persists `cfg` as pretty-printed TOML to `<config_dir>/config.toml`.
pub fn save_config(config_dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    let _ = fs::create_dir_all(config_dir);
    let path = config_dir.join(CONFIG_FILENAME);
    let text = toml::to_string_pretty(cfg)
        .map_err(|e| format!("Failed serializing {CONFIG_FILENAME}: {e}"))?;
    fs::write(&path, text).map_err(|e| format!("Failed writing {}: {e}", path.display()))
}