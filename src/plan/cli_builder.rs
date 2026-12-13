//! MODULE: src/plan/cli_builder.rs
//! OWNS: Unified `build_engine_plan`, `generate_manual_template`, and Manual Flags argument expansion.
//! DEPENDS_ON: config, plan::{rpc_guard, simple_args, tokenize, types}, platform, schema
//! INVARIANTS: Centralized LAN RPC is the sole emitter of `--rpc`; offline multi-GPU flags strip only at launch.
//! TESTS: tests/plan_tests.rs

use super::rpc_guard::{rewrite_rpc_endpoint_in_args, strip_offline_rpc_and_multi_gpu_flags};
use super::simple_args::{
    build_simple_args, effective_host, lift_chat_template_kwargs_to_env, resolve_model_path_str,
};
use super::tokenize::{ensure_swap_port_in_args, quote_arg, split_quoted_args};
use super::types::{EnginePlan, PlanRequest, run_launch_adapter};
use crate::config::{AppConfig, EngineVersion, ModelProfile, resolve_aux_gguf_path};
use crate::platform::default_exe_name;
use crate::schema::EngineSchema;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Builds a complete `EnginePlan` for any of the 8 engine schemas (Simple or Manual Flags mode).
pub fn build_engine_plan(
    cfg: &AppConfig,
    prof: &ModelProfile,
    req: PlanRequest<'_>,
) -> Result<EnginePlan, String> {
    let (fam_opt, ver_opt, schema) = cfg.resolve_profile_engine(prof);
    let resolved_rpc = cfg.effective_rpc_for_profile(prof, req.rpc_reachable);

    if let Some(adapted) = run_launch_adapter(cfg, prof, &schema, req)? {
        return Ok(EnginePlan {
            exe: adapted.exe,
            work_dir: adapted.work_dir,
            args: adapted.args,
            envs: adapted.envs,
            check_endpoint: adapted
                .check_endpoint
                .or_else(|| resolve_check_ep(prof, &schema)),
            rpc_endpoint: resolved_rpc,
            note: adapted.note,
        });
    }

    let (work_dir, exe) = resolve_exe_and_workdir(cfg, ver_opt);
    let mut envs = fam_opt
        .map(|f| f.merged_env(ver_opt))
        .unwrap_or_default();
    if prof.disable_cuda_pinned && !envs.iter().any(|(k, _)| k == "GGML_CUDA_NO_PINNED") {
        envs.push(("GGML_CUDA_NO_PINNED".to_string(), "1".to_string()));
    }

    let offline_rpc_fallback =
        req.for_launch && cfg.profile_needs_rpc(prof) && resolved_rpc.is_none();

    let mut args = if prof.use_manual_flags && !prof.manual_flags.trim().is_empty() {
        build_manual_args(
            cfg,
            prof,
            req.port_token,
            resolved_rpc.as_deref(),
            offline_rpc_fallback,
        )
    } else {
        let probed: HashSet<String> = ver_opt
            .map(|v| v.probed_flags.iter().cloned().collect())
            .unwrap_or_default();
        build_simple_args(
            cfg,
            prof,
            &schema,
            &probed,
            req.port_token,
            resolved_rpc.as_deref(),
            offline_rpc_fallback,
        )
    };

    if req.for_swap {
        let host = effective_host(cfg, prof);
        ensure_swap_port_in_args(&mut args, host);
        lift_chat_template_kwargs_to_env(&mut args, &mut envs);
    }

    Ok(EnginePlan {
        exe,
        work_dir,
        args,
        envs,
        check_endpoint: resolve_check_ep(prof, &schema),
        rpc_endpoint: resolved_rpc,
        note: None,
    })
}

/// Generates the editable Manual Flags template from Simple Mode (preserves `-dev`/`-ts` offline).
pub fn generate_manual_template(cfg: &AppConfig, prof: &ModelProfile) -> String {
    let (_, ver_opt, schema) = cfg.resolve_profile_engine(prof);
    let probed: HashSet<String> = ver_opt
        .map(|v| v.probed_flags.iter().cloned().collect())
        .unwrap_or_default();
    let rpc_ep = cfg.effective_rpc_for_profile(prof, None);
    let port_s = prof.port.to_string();
    let args = build_simple_args(cfg, prof, &schema, &probed, &port_s, rpc_ep.as_deref(), false);
    args.iter().map(|t| quote_arg(t)).collect::<Vec<_>>().join(" ")
}

fn resolve_exe_and_workdir(cfg: &AppConfig, ver: Option<&EngineVersion>) -> (PathBuf, PathBuf) {
    let dir = ver
        .map(|v| v.dir_path.trim())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| cfg.paths.engines_dir.trim());
    let exe_name = ver
        .map(|v| v.exe_name.trim())
        .filter(|e| !e.is_empty())
        .map(String::from)
        .unwrap_or_else(|| default_exe_name("llama-server"));
    let work_dir = if dir.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(dir)
    };
    let exe = if Path::new(&exe_name).is_absolute() {
        PathBuf::from(&exe_name)
    } else {
        work_dir.join(&exe_name)
    };
    (work_dir, exe)
}

fn resolve_check_ep(prof: &ModelProfile, schema: &EngineSchema) -> Option<String> {
    let p = prof.check_endpoint.trim();
    if !p.is_empty() {
        return Some(p.to_string());
    }
    let s = schema.default_check_endpoint.trim();
    if !s.is_empty() {
        return Some(s.to_string());
    }
    None
}

fn build_manual_args(
    cfg: &AppConfig,
    prof: &ModelProfile,
    port_token: &str,
    resolved_rpc: Option<&str>,
    offline_rpc_fallback: bool,
) -> Vec<String> {
    let dirs = cfg.model_dirs();
    let model_s = resolve_model_path_str(cfg, prof);
    let mmproj_s = resolve_aux_gguf_path(dirs.mmproj, dirs.models, &prof.mmproj_rel_path)
        .to_string_lossy()
        .into_owned();
    let mtp_s = resolve_aux_gguf_path(dirs.mtp, dirs.models, &prof.mtp_draft_rel_path)
        .to_string_lossy()
        .into_owned();
    let host = effective_host(cfg, prof);
    let addr = format!("{host}:{port_token}");
    let ctx_s = prof.ctx_size.to_string();

    let mut args: Vec<String> = split_quoted_args(&prof.manual_flags)
        .into_iter()
        .map(|tok| {
            tok.replace("{model}", &model_s)
                .replace("{mmproj}", &mmproj_s)
                .replace("{mtp}", &mtp_s)
                .replace("{draft}", &mtp_s)
                .replace("{ctx}", &ctx_s)
                .replace("{host}", host)
                .replace("{port}", port_token)
                .replace("{addr}", &addr)
        })
        .collect();

    if offline_rpc_fallback {
        args = strip_offline_rpc_and_multi_gpu_flags(&args);
    } else if let Some(ep) = resolved_rpc {
        args = rewrite_rpc_endpoint_in_args(&args, ep);
    }
    args
}