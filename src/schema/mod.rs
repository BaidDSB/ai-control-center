//! MODULE: src/schema/mod.rs
//! OWNS: Declarative engine schema registry and live `engine_schemas.toml` store exports.
//! DEPENDS_ON: schema::{types, store}
//! INVARIANTS: All 8 built-in engines load from embedded `assets/schemas/*.toml`; zero legacy migrations.
//! TESTS: tests/schema_gguf_tests.rs

mod store;
mod types;

pub use store::{
    ENGINE_SCHEMAS_FILENAME, current_schemas, format_schemas_toml, get_engine_schema,
    init_schema_store, reload_schemas, reset_schemas_to_default, save_schemas,
};
pub use types::{
    BUILTIN_SCHEMA_IDS, CapReq, EngineOption, EngineSchema, EngineSchemasFile, EngineSection,
    OptionKind, PortStyle, llama_kv_is_separate, rustingstrata_kv_is_separate,
};