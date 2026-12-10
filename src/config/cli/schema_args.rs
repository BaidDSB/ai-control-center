use super::diff::*;
use super::tokenize::*;
use crate::config::routing::quote_for_swap;
use crate::config::schema::{ModelDirs, ModelProfile};
use std::path::Path;

// =========================================================================
// V1.5 SCHEMA-DRIVEN MULTI-ENGINE CLI BUILDER & TWO-WAY SYNC
// =========================================================================

impl ModelProfile {
    pub fn build_schema_args_with_dirs(
        &self,
        schema: &crate::config::EngineSchema,
        dirs: ModelDirs<'_>,
        port_token: &str,
        probed_flags: &[String],
    ) -> Vec<String> {
        self.build_schema_args_with_rpc(schema, dirs, port_token, None, probed_flags)
    }

    pub fn build_schema_args_with_rpc(
        &self,
        schema: &crate::config::EngineSchema,
        dirs: ModelDirs<'_>,
        port_token: &str,
        resolved_rpc: Option<&str>,
        probed_flags: &[String],
    ) -> Vec<String> {
        let live = crate::config::get_live_engine_schema(schema.schema_id);
        let mut args: Vec<String> = Vec::new();
        if let Some(sub) = live.serve_subcommand.as_deref().filter(|s| !s.trim().is_empty()) {
            args.push(sub.to_string());
        }
        for tok in &live.fixed_leading_args {
            if !tok.trim().is_empty() {
                args.push(tok.clone());
            }
        }

        let full_model = if self.single.model_rel_path.trim().is_empty() {
            String::new()
        } else if dirs.models.trim().is_empty() {
            self.single.model_rel_path.trim().to_string()
        } else {
            Path::new(dirs.models)
                .join(&self.single.model_rel_path)
                .to_string_lossy()
                .to_string()
        };

        if !full_model.is_empty() {
            if live.positional_model {
                args.push(full_model);
            } else if !live.model_flag.trim().is_empty() {
                args.push(live.model_flag.clone());
                args.push(full_model);
            }
        }

        if !live.ctx_flag.trim().is_empty() && self.single.ctx_size > 0 {
            args.push(live.ctx_flag.clone());
            args.push(self.single.ctx_size.to_string());
        }

        if let Some(mm_flag) = live.mmproj_flag.as_deref().filter(|s| !s.trim().is_empty())
            && self.single.use_mmproj
            && !self.single.mmproj_rel_path.trim().is_empty()
        {
            let mm_path = resolve_aux_gguf_path(
                dirs.effective_mmproj(),
                dirs.models,
                &self.single.mmproj_rel_path,
            )
            .to_string_lossy()
            .to_string();
            args.push(mm_flag.to_string());
            args.push(mm_path);
        }

        if let Some(mtp_flag) = live.mtp_flag.as_deref().filter(|s| !s.trim().is_empty())
            && self.single.is_mtp_draft_enabled()
            && !self.single.mtp_draft_model_rel.trim().is_empty()
        {
            let mtp_path = resolve_aux_gguf_path(
                dirs.effective_mtp(),
                dirs.models,
                &self.single.mtp_draft_model_rel,
            )
            .to_string_lossy()
            .to_string();
            args.push(mtp_flag.to_string());
            args.push(mtp_path);
        }

        if let Some(p_flag) = live.parallel_flag.as_deref().filter(|s| !s.trim().is_empty())
            && self.single.parallel_slots > 1
        {
            args.push(p_flag.to_string());
            args.push(self.single.parallel_slots.to_string());
        }

        let rs_kv_sep = live.schema_id == "rustingstrata"
            && crate::config::rustingstrata_kv_is_separate(&self.single.engine_opts);
        for sec in &live.sections {
            for opt in &sec.options {
                if !opt.is_visible_for_probed(probed_flags) {
                    continue;
                }
                if live.supports_rpc && opt.cli_flag.trim() == "--rpc" {
                    continue;
                }
                if live.schema_id == "rustingstrata"
                    && ((rs_kv_sep && opt.key == "kv")
                        || (!rs_kv_sep && (opt.key == "kv_k" || opt.key == "kv_v")))
                {
                    continue;
                }
                let raw = self.single.engine_opts.get(&opt.key).map(String::as_str);
                opt.push_cli_args(raw, &mut args);
            }
        }

        let host_s = if self.host.trim().is_empty() {
            "127.0.0.1"
        } else {
            self.host.trim()
        };
        match live.port_style {
            crate::config::EnginePortStyle::HostAndPort => {
                args.push("--host".to_string());
                args.push(host_s.to_string());
                args.push("--port".to_string());
                args.push(port_token.to_string());
            }
            crate::config::EnginePortStyle::CombinedAddr => {
                args.push("--addr".to_string());
                args.push(format!("{host_s}:{port_token}"));
            }
            crate::config::EnginePortStyle::PortOnly => {
                args.push("--port".to_string());
                args.push(port_token.to_string());
            }
        }

        if live.supports_rpc
            && let Some(ep) = resolved_rpc.map(str::trim).filter(|s| !s.is_empty())
            && !args.iter().any(|a| a == "--rpc")
            && !self.single.extra_args.contains("--rpc")
        {
            args.push("--rpc".to_string());
            args.push(ep.to_string());
        }

        if !self.single.extra_args.trim().is_empty() {
            let extra_toks = Self::split_quoted_args(&self.single.extra_args);
            args.extend(extra_toks);
        }

        let rpc_offline_fallback = live.supports_rpc
            && self.single.use_rpc
            && resolved_rpc.map(str::trim).filter(|s| !s.is_empty()).is_none()
            && port_token != "{port}";
        if rpc_offline_fallback {
            args = super::strip_multi_gpu_fallback_args(args);
        }

        args
    }

    pub fn generate_manual_template_for_schema(
        &self,
        schema: &crate::config::EngineSchema,
        dirs: ModelDirs<'_>,
        resolved_rpc: Option<&str>,
        probed_flags: &[String],
    ) -> String {
        let live = crate::config::get_live_engine_schema(schema.schema_id);
        if live.uses_llama_cpp_inspector || live.schema_id == "generic_custom" {
            return self.generate_manual_template_with_dirs(dirs, resolved_rpc);
        }
        let mut args = self.build_schema_args_with_rpc(schema, dirs, "{port}", resolved_rpc, probed_flags);
        let full_model = if self.single.model_rel_path.trim().is_empty() {
            String::new()
        } else if dirs.models.trim().is_empty() {
            self.single.model_rel_path.trim().to_string()
        } else {
            Path::new(dirs.models)
                .join(&self.single.model_rel_path)
                .to_string_lossy()
                .to_string()
        };
        let mut i = 0;
        while i < args.len() {
            if !full_model.is_empty() && args[i] == full_model {
                args[i] = "{model}".to_string();
            } else if !live.ctx_flag.is_empty() && args[i] == live.ctx_flag && i + 1 < args.len() {
                args[i + 1] = "{ctx}".to_string();
                i += 1;
            } else if args[i] == "--host" && i + 1 < args.len() {
                args[i + 1] = "{host}".to_string();
                i += 1;
            } else if args[i] == "--addr" && i + 1 < args.len() {
                args[i + 1] = "{addr}".to_string();
                i += 1;
            }
            i += 1;
        }
        args.into_iter()
            .map(|a| quote_for_swap(&a))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn sync_simple_from_manual_flags_for_schema(
        &mut self,
        schema: &crate::config::EngineSchema,
        dirs: ModelDirs<'_>,
    ) {
        let live = crate::config::get_live_engine_schema(schema.schema_id);
        if live.uses_llama_cpp_inspector || live.schema_id == "generic_custom" {
            self.sync_simple_from_manual_flags_with_dirs(dirs);
            return;
        }

        let tokens = Self::split_quoted_args(&self.manual_flags);
        self.single.use_mmproj = false;
        self.single.mmproj_rel_path.clear();
        self.single.use_mtp_draft_model = Some(false);
        self.single.mtp_draft_model_rel.clear();
        self.single.parallel_slots = 1;
        self.single.engine_opts.clear();

        // Any BoolFlag with default=true must explicitly record "false" unless present in manual_flags
        for sec in &live.sections {
            for opt in &sec.options {
                if opt.is_bool() && opt.default_bool() {
                    self.single
                        .engine_opts
                        .insert(opt.key.clone(), "false".to_string());
                }
            }
        }

        let mut unknown: Vec<String> = Vec::new();
        let mut i = 0;

        if let Some(sub) = live.serve_subcommand.as_deref()
            && i < tokens.len()
            && tokens[i].eq_ignore_ascii_case(sub)
        {
            i += 1;
        }
        if !live.fixed_leading_args.is_empty()
            && i + live.fixed_leading_args.len() <= tokens.len()
            && live
                .fixed_leading_args
                .iter()
                .enumerate()
                .all(|(k, expected)| tokens[i + k] == *expected)
        {
            i += live.fixed_leading_args.len();
        }
        if live.positional_model && i < tokens.len() && !tokens[i].starts_with('-') {
            let val = tokens[i].as_str();
            if val != "{model}" {
                self.single.model_rel_path = strip_aux_prefix(val, dirs.models, dirs.models);
            }
            i += 1;
        }

        while i < tokens.len() {
            let tok = tokens[i].as_str();
            let (flag, val_opt): (&str, Option<(String, usize)>) =
                if let Some((k, v)) = tok.split_once('=') {
                    (k, Some((v.to_string(), 1)))
                } else if i + 1 < tokens.len() {
                    (tok, Some((tokens[i + 1].clone(), 2)))
                } else {
                    (tok, None)
                };

            if !live.model_flag.is_empty() && flag == live.model_flag {
                if let Some((val, step)) = val_opt {
                    if val != "{model}" {
                        self.single.model_rel_path = strip_aux_prefix(&val, dirs.models, dirs.models);
                    }
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }
            if !live.ctx_flag.is_empty() && flag == live.ctx_flag {
                if let Some((val, step)) = val_opt {
                    if let Ok(c) = val.parse::<u32>()
                        && c > 0
                    {
                        self.single.ctx_size = c;
                    }
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }
            if matches!(flag, "--host" | "--port" | "--addr") {
                if let Some((val, step)) = val_opt {
                    if flag == "--host" && val != "{host}" {
                        self.host = val;
                    } else if flag == "--port"
                        && let Ok(p) = val.parse::<u16>()
                    {
                        self.port = p;
                    } else if flag == "--addr"
                        && val != "{addr}"
                        && let Some((h, p_s)) = val.rsplit_once(':')
                    {
                        if !h.is_empty() && h != "{host}" {
                            self.host = h.to_string();
                        }
                        if let Ok(p) = p_s.parse::<u16>() {
                            self.port = p;
                        }
                    }
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }
            if live.mmproj_flag.as_deref() == Some(flag) {
                if let Some((val, step)) = val_opt {
                    self.single.use_mmproj = true;
                    if val != "{mmproj}" {
                        self.single.mmproj_rel_path =
                            strip_aux_prefix(&val, dirs.effective_mmproj(), dirs.models);
                    }
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }
            if live.mtp_flag.as_deref() == Some(flag) {
                if let Some((val, step)) = val_opt {
                    self.single.use_mtp_draft_model = Some(true);
                    if val != "{mtp}" && val != "{draft}" {
                        self.single.mtp_draft_model_rel =
                            strip_aux_prefix(&val, dirs.effective_mtp(), dirs.models);
                    }
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }
            if live.parallel_flag.as_deref() == Some(flag) {
                if let Some((val, step)) = val_opt {
                    if let Ok(n) = val.parse::<u32>()
                        && n > 0
                    {
                        self.single.parallel_slots = n;
                    }
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }

            if let Some(opt) = live.find_option_by_flag(flag) {
                if opt.is_bool() {
                    self.single
                        .engine_opts
                        .insert(opt.key.clone(), "true".to_string());
                    i += 1;
                } else if let Some((val, step)) = val_opt {
                    self.single.engine_opts.insert(opt.key.clone(), val);
                    i += step;
                } else {
                    i += 1;
                }
                continue;
            }

            unknown.push(quote_for_swap(&tokens[i]));
            i += 1;
        }

        self.single.extra_args = unknown.join(" ");
    }
}
impl crate::config::StackConfig {
    pub fn resolve_profile_engine_schema_and_probe(
        &self,
        prof: &ModelProfile,
    ) -> (&'static crate::config::EngineSchema, Vec<String>) {
        let schema_id = self.resolve_profile_engine_schema_id(prof);
        let schema = crate::config::get_engine_schema(&schema_id);
        let probed = self
            .find_engine_version(&prof.engine_family_id, &prof.engine_version_id)
            .map(|(_, v)| v.probed_flags.clone())
            .unwrap_or_default();
        (schema, probed)
    }

    pub fn resolve_profile_env_vars(&self, prof: &ModelProfile) -> Vec<(String, String)> {
        let mut merged: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        if let Some((fam, ver)) =
            self.find_engine_version(&prof.engine_family_id, &prof.engine_version_id)
        {
            for (k, v) in &fam.default_env {
                if !k.trim().is_empty() {
                    merged.insert(k.trim().to_string(), v.clone());
                }
            }
            for (k, v) in &ver.env_vars {
                if !k.trim().is_empty() {
                    merged.insert(k.trim().to_string(), v.clone());
                }
            }
        }
        merged.into_iter().collect()
    }

    pub fn build_profile_launch_args(
        &self,
        prof: &ModelProfile,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        let (schema, probed) = self.resolve_profile_engine_schema_and_probe(prof);
        if schema.uses_llama_cpp_inspector || schema.schema_id == "generic_custom" {
            return prof.build_args_with_dirs(self.model_dirs(), port_token, resolved_rpc);
        }
        if prof.use_manual_flags && !prof.manual_flags.trim().is_empty() {
            return prof.expand_custom_template_with_dirs(
                &prof.manual_flags,
                self.model_dirs(),
                port_token,
            );
        }
        prof.build_schema_args_with_rpc(schema, self.model_dirs(), port_token, resolved_rpc, &probed)
    }
}
pub fn resolve_schema_and_probe_from_families(
    families: &[crate::config::EngineFamily],
    prof: &ModelProfile,
) -> (&'static crate::config::EngineSchema, Vec<String>) {
    if !prof.engine_family_id.trim().is_empty()
        && let Some(fam) = families.iter().find(|f| f.id == prof.engine_family_id)
    {
        let probed = fam
            .versions
            .iter()
            .find(|v| v.id == prof.engine_version_id)
            .map(|v| v.probed_flags.clone())
            .unwrap_or_default();
        return (crate::config::get_engine_schema(&fam.schema_id), probed);
    }
    let lbl = prof.engine_label.trim();
    if !lbl.is_empty() {
        for fam in families {
            if let Some(ver) = fam
                .versions
                .iter()
                .find(|v| fam.preset_label_for(v).eq_ignore_ascii_case(lbl))
            {
                return (
                    crate::config::get_engine_schema(&fam.schema_id),
                    ver.probed_flags.clone(),
                );
            }
            if fam.name.eq_ignore_ascii_case(lbl) {
                let probed = fam
                    .versions
                    .first()
                    .map(|v| v.probed_flags.clone())
                    .unwrap_or_default();
                return (crate::config::get_engine_schema(&fam.schema_id), probed);
            }
        }
    }
    let sid = crate::config::infer_schema_id(
        lbl,
        prof.effective_engine_kind(),
        &prof.engine_exe_override,
    );
    (crate::config::get_engine_schema(&sid), Vec::new())
}

impl crate::config::StackConfig {
    pub fn code_text_for_profile(
        &self,
        prof: &ModelProfile,
        resolved_rpc: Option<&str>,
    ) -> String {
        let mut lines = Vec::new();
        if prof.should_disable_cuda_pinned() {
            lines.push("$env:GGML_CUDA_NO_PINNED = \"1\"".to_string());
        }
        for (k, v) in self.resolve_profile_env_vars(prof) {
            lines.push(format!("$env:{k} = \"{v}\""));
        }
        let port_s = prof.port.to_string();
        let (schema, _) = self.resolve_profile_engine_schema_and_probe(prof);
        if let Ok(Some(plan)) =
            crate::config::run_launch_adapter(self, prof, schema, &port_s, false, false)
        {
            if let Some(note) = plan.note {
                lines.push(format!("# {note}"));
            }
            for (k, v) in plan.envs {
                lines.push(format!("$env:{k} = \"{v}\""));
            }
            let cmd = format!(
                "{} {}",
                quote_for_swap(&plan.exe.to_string_lossy()),
                plan.args
                    .into_iter()
                    .map(|a| quote_for_swap(&a))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            lines.push(cmd);
            return lines.join("\n");
        }
        let args = self.build_profile_launch_args(prof, &port_s, resolved_rpc);
        let cmd = format!(
            "{} {}",
            prof.effective_engine_exe(),
            args.into_iter()
                .map(|a| quote_for_swap(&a))
                .collect::<Vec<_>>()
                .join(" ")
        );
        lines.push(cmd);
        lines.join("\n")
    }

    pub fn compute_cli_diff_for_profile(
        &self,
        current: &ModelProfile,
        saved_cfg: &crate::config::StackConfig,
        saved: &ModelProfile,
        cur_rpc: Option<&str>,
        sav_rpc: Option<&str>,
    ) -> CliDiff {
        let mut removed = Vec::new();
        let mut change_count = 0usize;

        let env_pinned = if current.should_disable_cuda_pinned() {
            if !saved.should_disable_cuda_pinned() {
                change_count += 1;
                Some(DiffKind::Added)
            } else {
                Some(DiffKind::Modified)
            }
        } else {
            if saved.should_disable_cuda_pinned() {
                removed.push("GGML_CUDA_NO_PINNED=1".to_string());
                change_count += 1;
            }
            None
        };

        if current.engine_dir_override != saved.engine_dir_override
            || current.engine_kind != saved.engine_kind
            || current.engine_exe_override != saved.engine_exe_override
            || current.engine_family_id != saved.engine_family_id
            || current.engine_version_id != saved.engine_version_id
            || current.use_manual_flags != saved.use_manual_flags
            || current.use_advanced_flags != saved.use_advanced_flags
        {
            change_count += 1;
        }

        let cur_port = current.port.to_string();
        let sav_port = saved.port.to_string();
        let cur_args = self.build_profile_launch_args(current, &cur_port, cur_rpc);
        let sav_args = saved_cfg.build_profile_launch_args(saved, &sav_port, sav_rpc);
        let (cur_pairs, cur_map) = parse_cli_pairs(&cur_args);
        let (sav_pairs, sav_map) = parse_cli_pairs(&sav_args);

        let mut tokens = Vec::with_capacity(cur_pairs.len());
        for (k, v) in &cur_pairs {
            let pair_str = if v.is_empty() {
                k.clone()
            } else {
                format!("{k} {v}")
            };
            match sav_map.get(k) {
                None => {
                    tokens.push((pair_str, DiffKind::Added));
                    change_count += 1;
                }
                Some(old_v) if old_v != v => {
                    tokens.push((pair_str, DiffKind::Modified));
                    change_count += 1;
                }
                Some(_) => {
                    tokens.push((pair_str, DiffKind::Unchanged));
                }
            }
        }

        for (k, v) in &sav_pairs {
            if !cur_map.contains_key(k) {
                let pair_str = if v.is_empty() {
                    k.clone()
                } else {
                    format!("{k} {v}")
                };
                removed.push(pair_str);
                change_count += 1;
            }
        }

        CliDiff {
            exe_name: current.effective_engine_exe().to_string(),
            env_pinned,
            tokens,
            removed,
            change_count,
        }
    }
}
