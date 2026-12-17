//! MODULE: src/plan/simple_args.rs
//! OWNS: Declarative Simple Mode CLI argument emission for all 8 engine schemas.
//! DEPENDS_ON: config, plan::{rpc_guard, tokenize}, schema
//! INVARIANTS: Skips schema-level `--rpc` when `supports_rpc` is true; honors RustingStrata KV split mode.
//! TESTS: tests/plan_tests.rs

use super::rpc_guard::strip_offline_rpc_and_multi_gpu_flags;
use super::tokenize::split_quoted_args;
use crate::config::{AppConfig, ModelProfile, resolve_aux_gguf_path};
use crate::schema::{EngineSchema, OptionKind, PortStyle, llama_kv_is_separate, rustingstrata_kv_is_separate};
use std::collections::HashSet;
use std::path::Path;

pub(super) fn effective_host<'a>(cfg: &'a AppConfig, prof: &'a ModelProfile) -> &'a str {
    let h = prof.host.trim();
    if !h.is_empty() {
        h
    } else if !cfg.network.server_host.trim().is_empty() {
        cfg.network.server_host.trim()
    } else {
        "127.0.0.1"
    }
}

pub(super) fn resolve_model_path_str(cfg: &AppConfig, prof: &ModelProfile) -> String {
    let rel = prof.model_rel_path.trim();
    if rel.is_empty() {
        return String::new();
    }
    let p = Path::new(rel);
    if p.is_absolute() || cfg.paths.models_dir.trim().is_empty() {
        rel.to_string()
    } else {
        Path::new(cfg.paths.models_dir.trim())
            .join(rel)
            .to_string_lossy()
            .into_owned()
    }
}

pub(super) fn build_simple_args(
    cfg: &AppConfig,
    prof: &ModelProfile,
    schema: &EngineSchema,
    probed: &HashSet<String>,
    port_token: &str,
    resolved_rpc: Option<&str>,
    offline_rpc_fallback: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    let dirs = cfg.model_dirs();
    let host = effective_host(cfg, prof);

    if let Some(sub) = schema.serve_subcommand.as_deref()
        && !sub.trim().is_empty()
    {
        args.push(sub.trim().to_string());
    }
    for fixed in &schema.fixed_leading_args {
        if !fixed.trim().is_empty() {
            args.push(fixed.clone());
        }
    }

    let model_s = resolve_model_path_str(cfg, prof);
    if !model_s.is_empty() {
        if schema.positional_model || schema.model_flag.trim().is_empty() {
            args.push(model_s);
        } else {
            args.push(schema.model_flag.clone());
            args.push(model_s);
        }
    }

    if !schema.ctx_flag.trim().is_empty() && prof.ctx_size > 0 {
        args.push(schema.ctx_flag.clone());
        args.push(prof.ctx_size.to_string());
    }

    if prof.use_mmproj
        && !prof.mmproj_rel_path.trim().is_empty()
        && let Some(flag) = schema.mmproj_flag.as_deref()
    {
        let p = resolve_aux_gguf_path(dirs.mmproj, dirs.models, &prof.mmproj_rel_path);
        args.push(flag.to_string());
        args.push(p.to_string_lossy().into_owned());
    }

    if prof.use_mtp_draft
        && !prof.mtp_draft_rel_path.trim().is_empty()
        && let Some(flag) = schema.mtp_flag.as_deref()
    {
        let p = resolve_aux_gguf_path(dirs.mtp, dirs.models, &prof.mtp_draft_rel_path);
        args.push(flag.to_string());
        args.push(p.to_string_lossy().into_owned());
    }

    if let Some(flag) = schema.parallel_flag.as_deref()
        && (prof.parallel_slots > 1
            || (schema.schema_id == "llama_cpp" && prof.parallel_slots == 1))
    {
        args.push(flag.to_string());
        args.push(prof.parallel_slots.to_string());
    }

    if !prof.alias.trim().is_empty()
        && matches!(schema.schema_id.as_str(), "llama_cpp" | "ik_llama")
    {
        args.push("--alias".to_string());
        args.push(prof.alias.trim().to_string());
    }

    emit_schema_options(&mut args, prof, schema, probed);
    emit_llama_reasoning(&mut args, prof, schema);

    if let Some(ep) = resolved_rpc {
        args.push("--rpc".to_string());
        args.push(ep.to_string());
        if schema.schema_id == "llama_cpp" && !prof.engine_opts.contains_key("cache_ram_mib") {
            args.push("--cache-ram".to_string());
            args.push("0".to_string());
        }
    }

    emit_port_args(&mut args, schema.port_style_kind(), host, port_token);

    if !prof.extra_args.trim().is_empty() {
        let mut extra = split_quoted_args(&prof.extra_args);
        if offline_rpc_fallback {
            extra = strip_offline_rpc_and_multi_gpu_flags(&extra);
        }
        args.extend(extra);
    }

    args
}

fn emit_schema_options(
    args: &mut Vec<String>,
    prof: &ModelProfile,
    schema: &EngineSchema,
    probed: &HashSet<String>,
) {
    let rs_split = schema.schema_id == "rustingstrata"
        && rustingstrata_kv_is_separate(&prof.engine_opts);
    let is_llama_kv = matches!(schema.schema_id.as_str(), "llama_cpp" | "ik_llama");
    let llama_split = is_llama_kv && llama_kv_is_separate(&prof.engine_opts);

    for opt in schema.all_options() {
        if opt.cli_flag.trim().is_empty() || opt.key == "kv_mode" {
            continue;
        }
        if schema.supports_rpc && opt.cli_flag.trim() == "--rpc" {
            continue;
        }
        if schema.schema_id == "rustingstrata" {
            if rs_split && opt.key == "kv" {
                continue;
            }
            if !rs_split && matches!(opt.key.as_str(), "kv_k" | "kv_v") {
                continue;
            }
        }
        if is_llama_kv && !llama_split {
            if opt.key == "cache_type_v" {
                continue;
            }
            if opt.key == "cache_type_k" {
                let chosen = prof.engine_opts.get("cache_type_k")
                    .or_else(|| prof.engine_opts.get("cache_type_v"))
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("default"));
                if let Some(v) = chosen {
                    args.push("-ctk".to_string());
                    args.push(v.to_string());
                    args.push("-ctv".to_string());
                    args.push(v.to_string());
                }
                continue;
            }
        }
        if schema.schema_id == "llama_cpp"
            && opt.key == "reasoning_effort"
            && prof.reasoning_family == "effort3"
        {
            continue;
        }
        if !EngineSchema::is_option_probed_visible(opt, probed) {
            continue;
        }

        let val = prof
            .engine_opts
            .get(&opt.key)
            .map(String::as_str)
            .unwrap_or(&opt.default);
        if opt.option_kind() != OptionKind::Bool && opt.omit_default && opt.is_default_value(val) {
            continue;
        }

        match opt.option_kind() {
            OptionKind::Bool => {
                if val.trim().eq_ignore_ascii_case("true") {
                    args.push(opt.cli_flag.clone());
                }
            }
            _ => {
                let clean = val.trim();
                if !clean.is_empty() && !clean.eq_ignore_ascii_case("default") {
                    args.push(opt.cli_flag.clone());
                    args.push(clean.to_string());
                }
            }
        }
    }
}

fn emit_llama_reasoning(args: &mut Vec<String>, prof: &ModelProfile, schema: &EngineSchema) {
    if schema.schema_id != "llama_cpp" {
        return;
    }
    let fam = prof.reasoning_family.trim();
    let mode = prof.reasoning_mode.trim();
    if fam == "binary" {
        let on = mode.eq_ignore_ascii_case("on") || mode.eq_ignore_ascii_case("true");
        args.push("--chat-template-kwargs".to_string());
        args.push(if on {
            r#"{"enable_thinking":true}"#.to_string()
        } else {
            r#"{"enable_thinking":false}"#.to_string()
        });
        if !on {
            args.push("--reasoning-budget".to_string());
            args.push("0".to_string());
        }
    } else if fam == "effort3" && !mode.is_empty() {
        let off = mode.eq_ignore_ascii_case("off") || mode.eq_ignore_ascii_case("none");
        args.push("--reasoning-effort".to_string());
        args.push(if off {
            "none".to_string()
        } else {
            mode.to_string()
        });
        if off {
            args.push("--reasoning-budget".to_string());
            args.push("0".to_string());
        }
    }
}

fn emit_port_args(args: &mut Vec<String>, style: PortStyle, host: &str, port_token: &str) {
    match style {
        PortStyle::HostAndPort => {
            args.push("--host".to_string());
            args.push(host.to_string());
            args.push("--port".to_string());
            args.push(port_token.to_string());
        }
        PortStyle::Addr => {
            args.push("--addr".to_string());
            args.push(format!("{host}:{port_token}"));
        }
        PortStyle::PortOnly => {
            args.push("--port".to_string());
            args.push(port_token.to_string());
        }
        PortStyle::None => {}
    }
}

pub(super) fn lift_chat_template_kwargs_to_env(
    args: &mut Vec<String>,
    envs: &mut Vec<(String, String)>,
) {
    let mut kept = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--chat-template-kwargs" && i + 1 < args.len() {
            let val = args[i + 1].clone();
            envs.retain(|(k, _)| k != "LLAMA_ARG_CHAT_TEMPLATE_KWARGS");
            envs.push(("LLAMA_ARG_CHAT_TEMPLATE_KWARGS".to_string(), val));
            i += 2;
            continue;
        }
        kept.push(args[i].clone());
        i += 1;
    }
    *args = kept;
}