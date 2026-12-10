mod basalt;
mod generic;
mod ik_llama;
mod llama_cpp;
mod maya;
mod polystrata;
mod rustingstrata;
mod strata;
mod types;

use std::collections::BTreeMap;

pub use basalt::SCHEMA_BASALT;
pub use generic::SCHEMA_GENERIC_CUSTOM;
pub use ik_llama::SCHEMA_IK_LLAMA;
pub use llama_cpp::SCHEMA_LLAMA_CPP;
pub use maya::SCHEMA_MAYA;
pub use polystrata::SCHEMA_POLYSTRATA;
pub use rustingstrata::SCHEMA_RUSTINGSTRATA;
pub use strata::SCHEMA_STRATA;
pub use types::*;

pub static ALL_ENGINE_SCHEMAS: &[&EngineSchema] = &[
    &SCHEMA_LLAMA_CPP,
    &SCHEMA_IK_LLAMA,
    &SCHEMA_POLYSTRATA,
    &SCHEMA_RUSTINGSTRATA,
    &SCHEMA_STRATA,
    &SCHEMA_BASALT,
    &SCHEMA_MAYA,
    &SCHEMA_GENERIC_CUSTOM,
];

pub fn get_engine_schema(schema_id: &str) -> &'static EngineSchema {
    let key = schema_id.trim();
    ALL_ENGINE_SCHEMAS
        .iter()
        .copied()
        .find(|s| s.schema_id.eq_ignore_ascii_case(key))
        .unwrap_or(&SCHEMA_GENERIC_CUSTOM)
}
/// Returns true when RustingStrata should use independent `--k` / `--v` controls
/// instead of unified `--kv`.
pub fn rustingstrata_kv_is_separate(engine_opts: &BTreeMap<String, String>) -> bool {
    match engine_opts.get("kv_mode").map(|s| s.trim()) {
        Some(m) if m.eq_ignore_ascii_case("separate") => true,
        Some(m) if m.eq_ignore_ascii_case("unified") => false,
        _ => {
            let has_k = engine_opts.get("kv_k").is_some_and(|v| {
                let t = v.trim();
                !t.is_empty() && !t.eq_ignore_ascii_case("default")
            });
            let has_v = engine_opts.get("kv_v").is_some_and(|v| {
                let t = v.trim();
                !t.is_empty() && !t.eq_ignore_ascii_case("default")
            });
            has_k || has_v
        }
    }
}

#[cfg(test)]
mod rustingstrata_kv_mode_tests {
    use super::*;

    #[test]
    fn kv_mode_toggle_prefers_explicit_mode_and_infers_separate_when_unset() {
        let mut opts = BTreeMap::new();
        assert!(!rustingstrata_kv_is_separate(&opts));

        opts.insert("kv_k".to_string(), "q8".to_string());
        assert!(rustingstrata_kv_is_separate(&opts));

        opts.insert("kv_mode".to_string(), "unified".to_string());
        assert!(!rustingstrata_kv_is_separate(&opts));

        opts.insert("kv_mode".to_string(), "separate".to_string());
        assert!(rustingstrata_kv_is_separate(&opts));
    }
}