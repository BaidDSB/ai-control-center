//! MODULE: src/schema/store.rs
//! OWNS: Embedded 8-engine TOML loader and live `engine_schemas.toml` read/write/reload store.
//! DEPENDS_ON: schema::types, toml
//! INVARIANTS: Parse errors on user reload keep the last valid schema set in memory; never panics.
//! TESTS: tests/schema_gguf_tests.rs

use super::types::{EngineSchema, EngineSchemasFile, SCHEMA_FORMAT_VERSION};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

pub const ENGINE_SCHEMAS_FILENAME: &str = "engine_schemas.toml";

const FILE_BANNER: &str = "# AI Control Center v2.0 — Engine Schemas\n\
# Single source of truth for all Simple Mode sections, flags, tooltips, and CLI builders.\n\
# Edit any engine section, save, and click Reload Schemas in Setup -> Engines & Schemas.\n\n";

const EMBEDDED_SCHEMAS: [(&str, &str); 8] = [
    ("llama_cpp", include_str!("../../assets/schemas/llama_cpp.toml")),
    ("ik_llama", include_str!("../../assets/schemas/ik_llama.toml")),
    ("polystrata", include_str!("../../assets/schemas/polystrata.toml")),
    ("rustingstrata", include_str!("../../assets/schemas/rustingstrata.toml")),
    ("strata", include_str!("../../assets/schemas/strata.toml")),
    ("basalt", include_str!("../../assets/schemas/basalt.toml")),
    ("maya", include_str!("../../assets/schemas/maya.toml")),
    ("generic_custom", include_str!("../../assets/schemas/generic_custom.toml")),
];

static STORE: OnceLock<RwLock<EngineSchemasFile>> = OnceLock::new();

fn store_lock() -> &'static RwLock<EngineSchemasFile> {
    STORE.get_or_init(|| RwLock::new(EngineSchemasFile::built_in_default()))
}

impl EngineSchemasFile {
    /// Builds the clean default registry from the 8 embedded `assets/schemas/*.toml` files.
    pub fn built_in_default() -> Self {
        let mut engines = BTreeMap::new();
        for (id, raw) in EMBEDDED_SCHEMAS {
            let mut schema: EngineSchema = toml::from_str(raw)
                .unwrap_or_else(|e| panic!("Built-in schema '{id}.toml' failed to parse: {e}"));
            if schema.schema_id.trim().is_empty() {
                schema.schema_id = id.to_string();
            }
            engines.insert(id.to_string(), schema);
        }
        Self {
            schema_version: SCHEMA_FORMAT_VERSION,
            engines,
        }
    }

    /// Parses an `engine_schemas.toml` string and fills in any missing built-in engine IDs.
    pub fn from_toml_str(raw: &str) -> Result<Self, String> {
        let mut file: Self =
            toml::from_str(raw).map_err(|e| format!("Failed parsing {ENGINE_SCHEMAS_FILENAME}: {e}"))?;
        let defaults = Self::built_in_default();
        for (id, def_schema) in defaults.engines {
            file.engines.entry(id).or_insert(def_schema);
        }
        if file.schema_version == 0 {
            file.schema_version = SCHEMA_FORMAT_VERSION;
        }
        Ok(file)
    }
}

/// Formats `EngineSchemasFile` as readable, banner-annotated TOML.
pub fn format_schemas_toml(file: &EngineSchemasFile) -> Result<String, String> {
    let body = toml::to_string_pretty(file)
        .map_err(|e| format!("Failed serializing {ENGINE_SCHEMAS_FILENAME}: {e}"))?;
    Ok(format!("{FILE_BANNER}{body}"))
}

/// Saves `file` atomically-friendly to `path`.
pub fn save_schemas(path: &Path, file: &EngineSchemasFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let text = format_schemas_toml(file)?;
    fs::write(path, text).map_err(|e| format!("Failed writing {}: {e}", path.display()))
}

/// Initializes the global schema store from `<config_dir>/engine_schemas.toml`, creating it if absent.
pub fn init_schema_store(config_dir: &Path) -> Result<PathBuf, String> {
    let path = config_dir.join(ENGINE_SCHEMAS_FILENAME);
    if !path.exists() {
        let defaults = EngineSchemasFile::built_in_default();
        save_schemas(&path, &defaults)?;
        if let Ok(mut guard) = store_lock().write() {
            *guard = defaults;
        }
        return Ok(path);
    }
    reload_schemas(config_dir)?;
    Ok(path)
}

/// Reloads `<config_dir>/engine_schemas.toml` into memory (keeps prior valid schemas on error).
pub fn reload_schemas(config_dir: &Path) -> Result<usize, String> {
    let path = config_dir.join(ENGINE_SCHEMAS_FILENAME);
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let parsed = EngineSchemasFile::from_toml_str(&raw)?;
    let count = parsed.engines.len();
    if let Ok(mut guard) = store_lock().write() {
        *guard = parsed;
    }
    Ok(count)
}

/// Backs up the existing `engine_schemas.toml` to `.bak` and rewrites clean built-in defaults.
pub fn reset_schemas_to_default(config_dir: &Path) -> Result<PathBuf, String> {
    let path = config_dir.join(ENGINE_SCHEMAS_FILENAME);
    if path.exists() {
        let bak = config_dir.join(format!("{ENGINE_SCHEMAS_FILENAME}.bak"));
        let _ = fs::copy(&path, &bak);
    }
    let defaults = EngineSchemasFile::built_in_default();
    save_schemas(&path, &defaults)?;
    if let Ok(mut guard) = store_lock().write() {
        *guard = defaults;
    }
    Ok(path)
}

/// Returns a cloned snapshot of all currently loaded engine schemas.
pub fn current_schemas() -> EngineSchemasFile {
    store_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| EngineSchemasFile::built_in_default())
}

/// Looks up one engine schema by ID (falling back to `generic_custom`).
pub fn get_engine_schema(schema_id: &str) -> EngineSchema {
    if let Ok(guard) = store_lock().read() {
        if let Some(found) = guard.engines.get(schema_id) {
            return found.clone();
        }
        if let Some(generic) = guard.engines.get("generic_custom") {
            return generic.clone();
        }
    }
    EngineSchema::default()
}