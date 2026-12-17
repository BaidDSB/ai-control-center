//! MODULE: src/config/mod.rs
//! OWNS: Clean v2.0.0 configuration schema, persistence, portable profiles, help.md, and OpenCode sync.
//! DEPENDS_ON: config::{app_config, engine, help, model, node, opencode, portable, routing, store, ui_prefs}
//! INVARIANTS: Zero legacy v0.x-v1.9 migration code; all persisted structs derive Debug + Serialize + Deserialize.
//! TESTS: tests/config_tests.rs

mod app_config;
mod engine;
mod help;
mod legacy_v19;
mod legacy_v19_models;
mod model;
mod node;
mod opencode;
mod portable;
mod routing;
mod store;
mod ui_prefs;

pub use app_config::{AppConfig, FrontendConfig, NetworkConfig, PathsConfig};
pub use engine::{
    ENGINE_COLOR_PALETTE, EngineFamily, EngineVersion, RpcBackendKind, default_engine_rgb,
    detect_schema_id_for_exe,
};
pub use help::{HelpMap, lookup_help, parse_help_markdown, parse_help_markdown_str};
pub use legacy_v19::{LEGACY_V19_FILENAME, convert_v19_toml_str};
pub use model::{
    ModelDirs, ModelGroup, ModelProfile, ProfileRpcPolicy, make_unique_id, profile_matches_search,
    resolve_aux_gguf_path, slugify_id, strip_aux_prefix, suggest_matching_aux_gguf,
};
pub use node::{
    CompanionService, NodeRole, PlusConfig, QuickScript, RpcFallbackPolicy, SecondaryMode,
    SecondaryNodeConfig,
};
pub use opencode::{
    opencode_provider_id, remove_routing_set_from_opencode, resolve_opencode_config_path,
    sync_routing_set_to_opencode,
};
pub use portable::PortableProfileBundle;
pub use routing::{RoutingMode, RoutingSet, SwapGroup, SwapPeer, extract_normalized_host};
pub use store::{CONFIG_FILENAME, default_starter_config, load_config, save_config};
pub use ui_prefs::{ThemeMode, UiStyle, UiPrefs, format_mm_ss, parse_mm_ss};