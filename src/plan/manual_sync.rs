//! MODULE: src/plan/manual_sync.rs
//! OWNS: Two-way reverse parser syncing raw `manual_flags` back into clean `ModelProfile` fields.
//! DEPENDS_ON: config::{AppConfig, ModelProfile, strip_aux_prefix}, plan::tokenize, schema
//! INVARIANTS: Deleted flags reset cleanly; unrecognized tokens preserve verbatim in `extra_args`.
//! TESTS: tests/plan_tests.rs

use super::tokenize::{quote_arg, split_quoted_args};
use crate::config::{AppConfig, ModelProfile, strip_aux_prefix};
use crate::schema::{EngineSchema, OptionKind};

/// Reverse-parses `prof.manual_flags` back into `ModelProfile` fields and `engine_opts`.
pub fn sync_simple_from_manual_flags(cfg: &AppConfig, prof: &mut ModelProfile) {
    let (_, _, schema) = cfg.resolve_profile_engine(prof);
    let tokens = split_quoted_args(&prof.manual_flags);
    let dirs = cfg.model_dirs();

    // Reset toggleable/optional fields so removed flags clear cleanly
    prof.use_mmproj = false;
    prof.mmproj_rel_path.clear();
    prof.use_mtp_draft = false;
    prof.mtp_draft_rel_path.clear();
    prof.parallel_slots = 1;
    prof.reasoning_family = "none".to_string();
    prof.reasoning_mode = "off".to_string();
    if schema.supports_rpc && cfg.secondary.rpc_endpoint().is_some() {
        prof.use_rpc = false;
    }
    prof.engine_opts.clear();
    let mut extras = Vec::<String>::new();

    let mut i = 0;
    if let Some(sub) = schema.serve_subcommand.as_deref()
        && tokens.first().is_some_and(|t| t.eq_ignore_ascii_case(sub))
    {
        i += 1;
    }

    let mut saw_kv_unified = false;
    let mut saw_kv_split = false;

    while i < tokens.len() {
        let tok = tokens[i].as_str();
        let (flag, eq_val) = split_eq_flag(tok);

        if schema.fixed_leading_args.iter().any(|f| f == tok) {
            i += 1;
            continue;
        }

        // Model path (skip literal {model} placeholder without overwriting saved path)
        let is_model_flag = !schema.model_flag.is_empty()
            && (flag == schema.model_flag || (schema.model_flag == "-m" && flag == "--model"));
        if is_model_flag && let Some((val, step)) = take_val(&tokens, i, eq_val) {
            if val != "{model}" {
                prof.model_rel_path = strip_aux_prefix(val, dirs.models, dirs.models);
            }
            i += step;
            continue;
        }

        // Context size (skip literal {ctx} placeholder without leaking into extra_args)
        let is_ctx_flag = !schema.ctx_flag.is_empty()
            && (flag == schema.ctx_flag
                || (matches!(schema.ctx_flag.as_str(), "-c" | "--ctx") && flag == "--ctx-size"));
        if is_ctx_flag && let Some((val, step)) = take_val(&tokens, i, eq_val) {
            if let Ok(n) = val.parse::<u32>() {
                prof.ctx_size = n;
            }
            i += step;
            continue;
        }

        // mmproj & MTP/draft
        if let Some(mm_f) = schema.mmproj_flag.as_deref()
            && flag == mm_f
            && let Some((val, step)) = take_val(&tokens, i, eq_val)
        {
            prof.use_mmproj = true;
            if val != "{mmproj}" {
                prof.mmproj_rel_path = strip_aux_prefix(val, dirs.mmproj, dirs.models);
            }
            i += step;
            continue;
        }
        if let Some(mtp_f) = schema.mtp_flag.as_deref()
            && (flag == mtp_f || matches!(flag, "--mtp-model" | "--model-draft" | "--draft-model" | "-md"))
            && let Some((val, step)) = take_val(&tokens, i, eq_val)
        {
            prof.use_mtp_draft = true;
            if val != "{mtp}" && val != "{draft}" {
                prof.mtp_draft_rel_path = strip_aux_prefix(val, dirs.mtp, dirs.models);
            }
            i += step;
            continue;
        }

        // Parallel slots
        if let Some(pf) = schema.parallel_flag.as_deref()
            && (flag == pf || matches!(flag, "--parallel" | "-np"))
            && let Some((val, step)) = take_val(&tokens, i, eq_val)
            && let Ok(n) = val.parse::<u32>()
        {
            prof.parallel_slots = n.max(1);
            i += step;
            continue;
        }

        // Host / Port / Addr / Alias
        if matches!(flag, "--host" | "-H") && let Some((val, step)) = take_val(&tokens, i, eq_val) {
            if val != "{host}" {
                prof.host = val.to_string();
            }
            i += step;
            continue;
        }
        if matches!(flag, "--port" | "-p") && let Some((val, step)) = take_val(&tokens, i, eq_val) {
            if let Ok(p) = val.parse::<u16>() {
                prof.port = p;
            }
            i += step;
            continue;
        }
        if matches!(flag, "--addr" | "--listen" | "--bind")
            && let Some((val, step)) = take_val(&tokens, i, eq_val)
        {
            if let Some((h, p_s)) = val.rsplit_once(':') {
                if !h.is_empty() && h != "{host}" {
                    prof.host = h.to_string();
                }
                if let Ok(p) = p_s.parse::<u16>() {
                    prof.port = p;
                }
            }
            i += step;
            continue;
        }
        if flag == "--alias" && let Some((val, step)) = take_val(&tokens, i, eq_val) {
            prof.alias = val.to_string();
            i += step;
            continue;
        }

        // Centralized LAN RPC toggle
        if flag == "--rpc" && schema.supports_rpc {
            prof.use_rpc = true;
            i += if eq_val.is_none() && i + 1 < tokens.len() { 2 } else { 1 };
            continue;
        }

        // Native --reasoning-effort and --chat-template-kwargs on llama_cpp
        if schema.schema_id == "llama_cpp" {
            if flag == "--reasoning-effort" && let Some((val, step)) = take_val(&tokens, i, eq_val) {
                prof.reasoning_family = "effort3".to_string();
                prof.reasoning_mode = if val.eq_ignore_ascii_case("none") { "off".to_string() } else { val.to_string() };
                i += step;
                continue;
            }
            if flag == "--chat-template-kwargs"
                && let Some((val, step)) = take_val(&tokens, i, eq_val)
                && parse_reasoning_kwargs(val, prof)
            {
                i += step;
                continue;
            }
            if flag == "--reasoning-budget"
                && let Some((val, step)) = take_val(&tokens, i, eq_val)
                && val == "0"
                && prof.reasoning_mode == "off"
            {
                i += step;
                continue;
            }
        }

        // Declarative schema options
        if let Some((key, val, step)) = match_schema_option(&schema, &tokens, i, flag, eq_val) {
            if schema.schema_id == "rustingstrata" {
                if key == "kv" {
                    saw_kv_unified = true;
                } else if matches!(key.as_str(), "kv_k" | "kv_v") {
                    saw_kv_split = true;
                }
            }
            prof.engine_opts.insert(key, val);
            i += step;
            continue;
        }

        extras.push(quote_arg(tok));
        i += 1;
    }

    // Explicitly mark omitted default-true booleans (e.g. RustingStrata --gpu) as false
    for opt in schema.all_options() {
        if matches!(opt.option_kind(), OptionKind::Bool)
            && opt.default.trim().eq_ignore_ascii_case("true")
            && !prof.engine_opts.contains_key(&opt.key)
        {
            prof.engine_opts.insert(opt.key.clone(), "false".to_string());
        }
    }

    if schema.schema_id == "rustingstrata" {
        if saw_kv_split {
            prof.engine_opts.insert("kv_mode".to_string(), "separate".to_string());
        } else if saw_kv_unified {
            prof.engine_opts.insert("kv_mode".to_string(), "unified".to_string());
        }
    } else if matches!(schema.schema_id.as_str(), "llama_cpp" | "ik_llama") {
        let k = prof.engine_opts.get("cache_type_k").map(String::as_str).unwrap_or("default");
        let v = prof.engine_opts.get("cache_type_v").map(String::as_str).unwrap_or("default");
        if !k.eq_ignore_ascii_case(v) {
            prof.engine_opts.insert("kv_mode".to_string(), "separate".to_string());
        } else if !k.eq_ignore_ascii_case("default") {
            prof.engine_opts.insert("kv_mode".to_string(), "unified".to_string());
        }
    }

    prof.extra_args = extras.join(" ");
}

fn split_eq_flag(tok: &str) -> (&str, Option<&str>) {
    if tok.starts_with('-') && let Some((k, v)) = tok.split_once('=') {
        return (k, Some(v));
    }
    (tok, None)
}

fn take_val<'a>(tokens: &'a [String], idx: usize, eq_val: Option<&'a str>) -> Option<(&'a str, usize)> {
    if let Some(v) = eq_val {
        Some((v, 1))
    } else if idx + 1 < tokens.len() {
        Some((tokens[idx + 1].as_str(), 2))
    } else {
        None
    }
}

fn parse_reasoning_kwargs(json_str: &str, prof: &mut ModelProfile) -> bool {
    let lower = json_str.to_ascii_lowercase();
    if lower.contains("enable_thinking") {
        prof.reasoning_family = "binary".to_string();
        prof.reasoning_mode = if lower.contains("true") { "on".to_string() } else { "off".to_string() };
        return true;
    }
    if let Some(pos) = lower.find("reasoning_effort") {
        let rest = &json_str[pos..];
        for level in ["xhigh", "high", "medium", "low", "minimal", "none", "off"] {
            if rest.to_ascii_lowercase().contains(level) {
                prof.reasoning_family = "effort3".to_string();
                prof.reasoning_mode = if level == "none" { "off".to_string() } else { level.to_string() };
                return true;
            }
        }
    }
    false
}

fn match_schema_option(
    schema: &EngineSchema,
    tokens: &[String],
    idx: usize,
    flag: &str,
    eq_val: Option<&str>,
) -> Option<(String, String, usize)> {
    let opt = schema.all_options().find(|o| {
        !o.cli_flag.is_empty() && (o.cli_flag == flag || o.aliases.iter().any(|a| a == flag))
    })?;

    if matches!(opt.option_kind(), OptionKind::Bool) {
        let val = eq_val.unwrap_or("true").to_string();
        return Some((opt.key.clone(), val, 1));
    }

    let (v, step) = take_val(tokens, idx, eq_val)?;
    Some((opt.key.clone(), v.to_string(), step))
}