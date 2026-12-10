use super::types::*;

// =========================================================================
// 7. GENERIC / CUSTOM CLI
// =========================================================================

pub static SCHEMA_GENERIC_CUSTOM: EngineSchema = EngineSchema {
    schema_id: "generic_custom",
    display_name: "Generic / Custom CLI",
    supports_rpc: false,
    uses_llama_cpp_inspector: false,
    serve_subcommand: Some("serve"),
    fixed_leading_args: &[],
    port_style: EnginePortStyle::CombinedAddr,
    model_flag: "--model",
    positional_model: false,
    ctx_flag: "--ctx",
    mmproj_flag: Some("--mmproj"),
    mtp_flag: Some("--model-draft"),
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "",
    model_format: EngineModelFormat::Any,
    presets: &[],
    sections: &[],
};

