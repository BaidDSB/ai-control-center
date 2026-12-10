use super::types::*;

// =========================================================================
// 1. LLAMA.CPP (MAINLINE / TURBOQUANT / IK_LLAMA)
// =========================================================================

pub static SCHEMA_LLAMA_CPP: EngineSchema = EngineSchema {
    schema_id: "llama_cpp",
    display_name: "llama.cpp (Mainline / TurboQuant)",
    supports_rpc: true,
    uses_llama_cpp_inspector: true,
    serve_subcommand: None,
    fixed_leading_args: &[],
    port_style: EnginePortStyle::HostAndPort,
    model_flag: "-m",
    positional_model: false,
    ctx_flag: "-c",
    mmproj_flag: Some("--mmproj"),
    mtp_flag: Some("--model-draft"),
    parallel_flag: Some("--parallel"),
    default_check_endpoint: "/health",
    model_format: EngineModelFormat::Gguf,
    presets: &[],
    sections: &[],
};

