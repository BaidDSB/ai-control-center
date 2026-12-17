//! MODULE: src/config/legacy_v19_models.rs
//! OWNS: v1.9 `engine_families`/`saved_engines` and `groups`/`profiles` conversion into v2.0 structs.
//! DEPENDS_ON: config::{engine, legacy_v19, model}, toml
//! INVARIANTS: Preserves all `engine_opts`, `single.*`, `extra_args`, `rpc_policy` & `paired_local_profile_id`.
//! TESTS: tests/config_tests.rs

use super::engine::{EngineFamily, EngineVersion, default_engine_rgb, detect_schema_id_for_exe};
use super::legacy_v19::{
    format_num, get_bool, get_f64, get_i64, get_rgb, get_str, get_string_map, get_string_vec,
    parse_profile_rpc_policy,
};
use super::model::{ModelGroup, ModelProfile, slugify_id};
use std::collections::{BTreeMap, BTreeSet};
use toml::Value;

pub(super) fn convert_v19_engines(root: &Value) -> Vec<EngineFamily> {
    let mut families = Vec::new();
    if let Some(arr) = root.get("engine_families").and_then(Value::as_array) {
        for fam in arr {
            let (id, name) = (get_str(fam, "id").trim(), get_str(fam, "name").trim());
            if id.is_empty() && name.is_empty() { continue; }
            let fam_id = if id.is_empty() { slugify_id(name) } else { id.to_string() };
            let fam_name = if name.is_empty() { fam_id.clone() } else { name.to_string() };
            let schema_raw = get_str(fam, "schema_id").trim();
            let schema_id = if schema_raw.is_empty() { detect_schema_id_for_exe(&fam_name).to_string() } else { schema_raw.to_string() };
            let color_rgb = get_rgb(fam, "color_rgb").unwrap_or_else(|| default_engine_rgb(&fam_name));
            let versions = fam.get("versions").and_then(Value::as_array).map(|vers| {
                vers.iter().map(|v| {
                    let (vid, lbl) = (get_str(v, "id").trim(), get_str(v, "label").trim());
                    let probed_flags: BTreeSet<String> = get_string_vec(v, "probed_flags").into_iter().collect();
                    EngineVersion {
                        id: if vid.is_empty() { slugify_id(lbl) } else { vid.to_string() },
                        label: if lbl.is_empty() { "Default".to_string() } else { lbl.to_string() },
                        dir_path: get_str(v, "dir_path").to_string(),
                        exe_name: get_str(v, "exe_name").to_string(),
                        default_args: get_str(v, "default_args").to_string(),
                        env_vars: get_string_map(v, "env_vars"),
                        probed_version: get_str(v, "probed_version").to_string(),
                        probed_flags,
                    }
                }).collect()
            }).unwrap_or_default();
            families.push(EngineFamily {
                id: fam_id, name: fam_name, schema_id, color_rgb,
                default_env: get_string_map(fam, "default_env"), versions,
            });
        }
    }
    if !families.is_empty() { return families; }

    if let Some(arr) = root.get("saved_engines").and_then(Value::as_array) {
        for eng in arr {
            let (lbl, dir, exe) = (get_str(eng, "label").trim(), get_str(eng, "dir_path").trim(), get_str(eng, "exe_name").trim());
            if lbl.is_empty() && exe.is_empty() { continue; }
            let schema_id = detect_schema_id_for_exe(&format!("{lbl} {dir} {exe}")).to_string();
            let ver = EngineVersion {
                id: format!("{schema_id}-{}", slugify_id(if lbl.is_empty() { exe } else { lbl })),
                label: if lbl.is_empty() { exe.to_string() } else { lbl.to_string() },
                dir_path: dir.to_string(),
                exe_name: exe.to_string(),
                default_args: get_str(eng, "default_args").to_string(),
                ..EngineVersion::default()
            };
            if let Some(existing) = families.iter_mut().find(|f| f.id == schema_id) {
                existing.versions.push(ver);
            } else {
                let color_rgb = get_rgb(eng, "color_rgb").unwrap_or_else(|| default_engine_rgb(if lbl.is_empty() { &schema_id } else { lbl }));
                families.push(EngineFamily {
                    id: schema_id.clone(),
                    name: if lbl.is_empty() { schema_id.clone() } else { lbl.to_string() },
                    schema_id, color_rgb, default_env: BTreeMap::new(), versions: vec![ver],
                });
            }
        }
    }
    if families.is_empty() { families.push(EngineFamily::default()); }
    families
}

pub(super) fn convert_v19_groups(root: &Value, engines: &[EngineFamily]) -> Vec<ModelGroup> {
    let Some(groups_arr) = root.get("groups").and_then(Value::as_array) else { return Vec::new(); };
    groups_arr.iter().map(|g| {
        let profiles = g.get("profiles").and_then(Value::as_array).map(|arr| {
            arr.iter().map(|p| convert_profile(p, engines)).collect()
        }).unwrap_or_default();
        ModelGroup {
            title: get_str(g, "model_title").to_string(),
            subtitle: get_str(g, "subtitle").to_string(),
            profiles,
        }
    }).collect()
}

fn convert_profile(p: &Value, engines: &[EngineFamily]) -> ModelProfile {
    let (fam_id, ver_id, schema_id) = match_engine_ids(p, engines);
    let single = p.get("single").unwrap_or(p);
    let mut engine_opts = get_string_map(single, "engine_opts");
    populate_llama_single_opts(single, &schema_id, &mut engine_opts);

    let alias = if get_bool(single, "use_alias", true) { get_str(single, "alias").to_string() } else { String::new() };
    let mtp_rel = get_str(single, "mtp_draft_model_rel").to_string();
    let use_mtp_draft = single.get("use_mtp_draft_model").and_then(Value::as_bool).unwrap_or(!mtp_rel.trim().is_empty());
    let extra_args = {
        let s_ex = get_str(single, "extra_args").trim();
        if !s_ex.is_empty() { s_ex.to_string() }
        else if get_bool(p, "use_advanced_flags", false) { get_str(p, "advanced_flags").to_string() }
        else { String::new() }
    };
    let host_raw = get_str(p, "host");
    let paired_id = {
        let s = get_str(single, "paired_local_profile_id");
        if !s.is_empty() { s.to_string() } else { get_str(p, "paired_local_profile_id").to_string() }
    };

    ModelProfile {
        id: get_str(p, "id").to_string(),
        name: get_str(p, "name").to_string(),
        role_tag: get_str(p, "role_tag").to_string(),
        description: get_str(p, "packed_description").to_string(),
        alias,
        model_rel_path: get_str(single, "model_rel_path").to_string(),
        ctx_size: get_i64(single, "ctx_size", 32768).clamp(512, 2_097_152) as u32,
        parallel_slots: get_i64(single, "parallel_slots", 1).clamp(1, 32) as u32,
        use_mmproj: get_bool(single, "use_mmproj", false),
        mmproj_rel_path: get_str(single, "mmproj_rel_path").to_string(),
        use_mtp_draft,
        mtp_draft_rel_path: mtp_rel,
        engine_family_id: fam_id,
        engine_version_id: ver_id,
        host: if host_raw.is_empty() { "127.0.0.1".to_string() } else { host_raw.to_string() },
        port: get_i64(p, "port", 8080).clamp(1, 65535) as u16,
        check_endpoint: get_str(p, "check_endpoint").to_string(),
        disable_cuda_pinned: get_bool(single, "disable_cuda_pinned", false),
        use_rpc: get_bool(p, "use_rpc", false) || get_bool(single, "use_rpc", false),
        rpc_policy: parse_profile_rpc_policy(get_str(single, "rpc_policy"))
            .or_else(|| parse_profile_rpc_policy(get_str(p, "rpc_policy"))),
        paired_local_profile_id: paired_id,
        reasoning_family: get_str(single, "reasoning_family").to_string(),
        reasoning_mode: get_str(single, "reasoning_mode").to_string(),
        engine_opts,
        extra_args,
        use_manual_flags: get_bool(p, "use_manual_flags", false),
        manual_flags: get_str(p, "manual_flags").to_string(),
        help_key: get_str(p, "help_key").to_string(),
        help_variant: get_str(p, "help_variant").to_string(),
    }
}

fn match_engine_ids(p: &Value, engines: &[EngineFamily]) -> (String, String, String) {
    let (raw_fam, raw_ver) = (get_str(p, "engine_family_id").trim(), get_str(p, "engine_version_id").trim());
    if !raw_fam.is_empty() && let Some(fam) = engines.iter().find(|f| f.id == raw_fam) {
        let vid = if !raw_ver.is_empty() && fam.versions.iter().any(|v| v.id == raw_ver) {
            raw_ver.to_string()
        } else {
            fam.versions.first().map(|v| v.id.clone()).unwrap_or_default()
        };
        return (fam.id.clone(), vid, fam.schema_id.clone());
    }
    let (label, dir_ov, exe_ov) = (get_str(p, "engine_label").trim(), get_str(p, "engine_dir_override").trim(), get_str(p, "engine_exe_override").trim());
    if !label.is_empty() {
        for fam in engines {
            if let Some(v) = fam.versions.iter().find(|v| v.label.eq_ignore_ascii_case(label)) {
                return (fam.id.clone(), v.id.clone(), fam.schema_id.clone());
            }
            if fam.name.eq_ignore_ascii_case(label) {
                return (fam.id.clone(), fam.versions.first().map(|v| v.id.clone()).unwrap_or_default(), fam.schema_id.clone());
            }
        }
    }
    if !dir_ov.is_empty() || !exe_ov.is_empty() {
        let sid = detect_schema_id_for_exe(&format!("{label} {dir_ov} {exe_ov}"));
        if let Some(fam) = engines.iter().find(|f| f.schema_id == sid) {
            let vid = fam.versions.iter().find(|v| !dir_ov.is_empty() && v.dir_path.eq_ignore_ascii_case(dir_ov))
                .or_else(|| fam.versions.first()).map(|v| v.id.clone()).unwrap_or_default();
            return (fam.id.clone(), vid, fam.schema_id.clone());
        }
    }
    let fam = &engines[0];
    (fam.id.clone(), fam.versions.first().map(|v| v.id.clone()).unwrap_or_default(), fam.schema_id.clone())
}

fn populate_llama_single_opts(single: &Value, schema_id: &str, opts: &mut BTreeMap<String, String>) {
    if !matches!(schema_id, "llama_cpp" | "ik_llama") { return; }
    let mut set = |k: &str, v: String| { if !v.is_empty() { opts.entry(k.to_string()).or_insert(v); } };

    let (ngl_mode, ngl_layers) = (get_str(single, "ngl_mode"), get_i64(single, "ngl_layers", -1));
    if ngl_mode.eq_ignore_ascii_case("custom") && ngl_layers >= 0 { set("ngl", ngl_layers.to_string()); }
    else if ngl_mode.eq_ignore_ascii_case("all") { set("ngl", "999".to_string()); }

    for (k, skip) in [("flash_attn", "auto"), ("cache_type_k", "f16"), ("cache_type_v", "f16"), ("reasoning_format", "none")] {
        let v = get_str(single, k).trim();
        if !v.is_empty() && !v.eq_ignore_ascii_case(skip) { set(k, v.to_string()); }
    }
    for k in ["no_kv_offload", "kv_unified", "swa_full", "jinja", "reasoning_preserve", "enable_metrics"] {
        if get_bool(single, k, false) { set(k, "true".to_string()); }
    }
    for (src_k, dst_k, min_v, skip_v) in [
        ("ctx_checkpoints", "ctx_checkpoints", 1, -1), ("batch_size", "batch_size", 1, 2048),
        ("ubatch_size", "ubatch_size", 1, 512), ("threads", "threads", 1, -1),
        ("threads_batch", "threads_batch", 1, -1), ("n_cpu_ffn", "n_cpu_ffn", 1, -1),
        ("verbosity", "verbosity", 0, -1), ("server_timeout", "timeout", 1, -1),
    ] {
        let v = get_i64(single, src_k, -1);
        if v >= min_v && v != skip_v { set(dst_k, v.to_string()); }
    }
    let cram = get_i64(single, "cache_ram_mib", -1);
    if cram >= 0 { set(if schema_id == "ik_llama" { "cache_ram" } else { "cache_ram_mib" }, cram.to_string()); }

    let fit = get_str(single, "fit_mode").trim();
    if !fit.is_empty() && !fit.eq_ignore_ascii_case("default") {
        set("fit_mode", fit.to_string());
        if fit.eq_ignore_ascii_case("on") {
            let ft = get_i64(single, "fit_target_mib", 1024);
            if ft > 0 { set("fit_target_mib", ft.to_string()); }
        }
    }
    let lm = get_str(single, "load_mode").trim();
    if !lm.is_empty() && !lm.eq_ignore_ascii_case("auto") {
        if schema_id == "ik_llama" {
            if lm.eq_ignore_ascii_case("no-mmap") || lm.eq_ignore_ascii_case("no_mmap") { set("no_mmap", "true".to_string()); }
            else if lm.eq_ignore_ascii_case("mlock") { set("mlock", "true".to_string()); }
        } else {
            set("load_mode", lm.to_string());
        }
    }
    if get_bool(single, "moe_enabled", false) {
        if get_bool(single, "all_moe_cpu", false) {
            set(if schema_id == "ik_llama" { "cpu_moe" } else { "all_moe_cpu" }, "true".to_string());
        } else {
            let ncm = get_i64(single, "n_cpu_moe", 0);
            if ncm > 0 { set("n_cpu_moe", ncm.to_string()); }
        }
        let mcm = get_i64(single, "moe_cache_mib", 0);
        if mcm > 0 { set("moe_cache_mib", mcm.to_string()); }
        let mcs = get_f64(single, "moe_cache_cpu_share", 0.0);
        if mcs > 0.001 { set("moe_cache_cpu_share", format_num(mcs)); }
    }
    if get_bool(single, "mtp_enabled", false) {
        let st = get_str(single, "spec_type").trim();
        if !st.is_empty() && !st.eq_ignore_ascii_case("none") { set("spec_type", st.to_string()); }
        let dmax = get_i64(single, "mtp_draft_max", 0);
        if dmax > 0 { set("spec_draft_max", dmax.to_string()); }
        let pmin = get_f64(single, "mtp_draft_p_min", 0.0);
        if pmin > 0.0001 { set("spec_draft_p_min", format_num(pmin)); }
    }
    if get_bool(single, "use_custom_sampling", false) {
        for (k, is_int) in [
            ("temp", false), ("min_p", false), ("top_p", false), ("top_k", true),
            ("presence_penalty", false), ("repeat_penalty", false), ("dry_multiplier", false),
            ("dry_base", false), ("dry_allowed_length", true),
        ] {
            if single.get(k).is_none() { continue; }
            if is_int {
                let iv = get_i64(single, k, 0);
                if iv > 0 { set(k, iv.to_string()); }
            } else {
                let fv = get_f64(single, k, 0.0);
                if fv > 0.0 || k == "min_p" || k == "temp" { set(k, format_num(fv)); }
            }
        }
    }
}