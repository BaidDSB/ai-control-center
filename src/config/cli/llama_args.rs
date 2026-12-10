use super::tokenize::*;
use crate::config::routing::quote_for_swap;
use crate::config::schema::{ModelDirs, ModelProfile, ModelSpec};
use std::path::Path;

impl ModelSpec {
    pub fn effective_spec_type(&self) -> &str {
        let s = self.spec_type.trim();
        if !s.is_empty() { s } else if self.mtp_enabled { "draft-mtp" } else { "off" }
    }

    pub fn set_spec_type(&mut self, stype: &str) {
        self.spec_type = stype.to_string();
        self.mtp_enabled = stype != "off";
    }

    pub fn short_summary(&self) -> String {
        let ngl_txt = if self.ngl_mode == "auto" { "auto".to_string() } else { self.ngl_layers.to_string() };
        let offload_txt = if self.moe_enabled {
            let base = if self.all_moe_cpu { "MoE:ALL-CPU".to_string() } else { format!("MoE-CPU:{}", self.n_cpu_moe) };
            if self.moe_cache_mib > 0 {
                if self.moe_cache_cpu_share > 0.001 {
                    format!("{base} ({}MiB/{:.2})", self.moe_cache_mib, self.moe_cache_cpu_share)
                } else {
                    format!("{base} ({}MiB)", self.moe_cache_mib)
                }
            } else { base }
        } else if self.n_cpu_ffn > 0 {
            format!("FFN-CPU:{}", self.n_cpu_ffn)
        } else {
            "Standard".to_string()
        };
        let stype = self.effective_spec_type();
        let spec_txt = if stype != "off" {
            if self.mtp_draft_p_min > 0.001 {
                format!("{stype}:{}@{:.2}", self.mtp_draft_max, self.mtp_draft_p_min)
            } else {
                format!("{stype}:{}", self.mtp_draft_max)
            }
        } else {
            "NoSpec".to_string()
        };
        let r_txt = match self.reasoning_family.as_str() {
            "effort3" => format!("Effort:{}", self.reasoning_mode),
            "binary" => format!("Think:{}", self.reasoning_mode.to_uppercase()),
            _ => "Instruct".to_string(),
        };
        format!(
            "Ctx:{} | GPU:{} | {} | {} | {} | KV:{}/{}",
            self.ctx_size, ngl_txt, offload_txt, spec_txt, r_txt, self.cache_type_k, self.cache_type_v
        )
    }

    fn append_missing_sampler_args(&self, args: &mut Vec<String>) {
        if !self.use_custom_sampling {
            return;
        }
        let has = |flag: &str, list: &[String]| list.iter().any(|a| a == flag);
        if !has("--temp", args) {
            args.extend(["--temp".to_string(), format!("{:.2}", self.temp)]);
        }
        if !has("--min-p", args) {
            args.extend(["--min-p".to_string(), format!("{:.2}", self.min_p)]);
        }
        if !has("--top-p", args) {
            args.extend(["--top-p".to_string(), format!("{:.2}", self.top_p)]);
        }
        if !has("--top-k", args) {
            args.extend(["--top-k".to_string(), self.top_k.to_string()]);
        }
        if self.presence_penalty.abs() > 0.001 && !has("--presence-penalty", args) {
            args.extend(["--presence-penalty".to_string(), format!("{:.2}", self.presence_penalty)]);
        }
        if (self.repeat_penalty - 1.0).abs() > 0.001 && !has("--repeat-penalty", args) {
            args.extend(["--repeat-penalty".to_string(), format!("{:.2}", self.repeat_penalty)]);
        }
        if self.dry_multiplier > 0.001 {
            if !has("--dry-multiplier", args) {
                args.extend(["--dry-multiplier".to_string(), format!("{:.2}", self.dry_multiplier)]);
            }
            if !has("--dry-base", args) {
                args.extend(["--dry-base".to_string(), format!("{:.2}", self.dry_base)]);
            }
            if !has("--dry-allowed-length", args) {
                args.extend(["--dry-allowed-length".to_string(), self.dry_allowed_length.to_string()]);
            }
        }
    }

    pub fn legacy_rpc_opt(&self) -> Option<&str> {
        if self.use_rpc && !self.rpc_endpoint.trim().is_empty() {
            Some(self.rpc_endpoint.trim())
        } else {
            None
        }
    }

    pub fn build_cli_args_with_port(&self, models_dir: &str, host: &str, port_token: &str) -> Vec<String> {
        self.build_cli_args_with_port_and_rpc(models_dir, host, port_token, self.legacy_rpc_opt())
    }

    pub fn build_cli_args_with_port_and_rpc(
        &self,
        models_dir: &str,
        host: &str,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        self.build_cli_args_with_dirs(
            ModelDirs::from_models_only(models_dir),
            host,
            port_token,
            resolved_rpc,
        )
    }

    pub fn build_cli_args_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        host: &str,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        let full_model_path = Path::new(dirs.models).join(&self.model_rel_path);
        let mut args = vec!["-m".to_string(), full_model_path.to_string_lossy().to_string()];
        if self.use_mmproj && !self.mmproj_rel_path.trim().is_empty() {
            let mmproj_path = resolve_aux_gguf_path(
                dirs.effective_mmproj(),
                dirs.models,
                &self.mmproj_rel_path,
            );
            args.push("--mmproj".to_string());
            args.push(mmproj_path.to_string_lossy().to_string());
        }

        if self.use_alias && !self.alias.trim().is_empty() {
            args.push("--alias".to_string());
            args.push(self.alias.trim().to_string());
        }

        args.extend([
            "-c".to_string(), self.ctx_size.to_string(),
            "-b".to_string(), self.batch_size.to_string(),
            "-ub".to_string(), self.ubatch_size.to_string(),
            "-ngl".to_string(), if self.ngl_mode == "auto" { "auto".to_string() } else { self.ngl_layers.to_string() },
            "-t".to_string(), self.threads.to_string(),
        ]);

        if self.threads_batch > 0 {
            args.extend(["-tb".to_string(), self.threads_batch.to_string()]);
        }

        args.extend([
            "-fa".to_string(), self.flash_attn.clone(),
            "-ctk".to_string(), self.cache_type_k.clone(),
            "-ctv".to_string(), self.cache_type_v.clone(),
            "--parallel".to_string(), self.parallel_slots.to_string(),
        ]);

        if self.no_kv_offload { args.push("-nkvo".to_string()); }
        if self.kv_unified { args.push("-kvu".to_string()); }
        if self.swa_full { args.push("--swa-full".to_string()); }
        if self.ctx_checkpoints > 0 {
            args.extend(["--ctx-checkpoints".to_string(), self.ctx_checkpoints.to_string()]);
        }
        if self.load_mode != "auto" {
            args.extend(["-lm".to_string(), self.load_mode.clone()]);
        }
        if self.fit_mode != "default" {
            args.extend(["-fit".to_string(), self.fit_mode.clone()]);
            if self.fit_mode == "on" && self.fit_target_mib != 1024 {
                args.extend(["--fit-target".to_string(), self.fit_target_mib.to_string()]);
            }
        }
        if self.jinja { args.push("--jinja".to_string()); }

        if self.moe_enabled {
            if self.all_moe_cpu {
                args.push("-cmoe".to_string());
            } else if self.n_cpu_moe > 0 {
                args.extend(["--n-cpu-moe".to_string(), self.n_cpu_moe.to_string()]);
            }
            if self.moe_cache_mib > 0 {
                args.extend(["--moe-cache-mib".to_string(), self.moe_cache_mib.to_string()]);
                if self.moe_cache_cpu_share > 0.001 {
                    args.extend([
                        "--moe-cache-cpu-share".to_string(),
                        format!("{:.2}", self.moe_cache_cpu_share),
                    ]);
                }
            }
        }
        if self.n_cpu_ffn > 0 {
            args.extend(["-ncffn".to_string(), self.n_cpu_ffn.to_string()]);
        }

        match self.reasoning_family.as_str() {
            "effort3" => match self.reasoning_mode.as_str() {
                "minimal" | "low" | "medium" | "high" | "xhigh" | "max" => args.extend([
                    "--chat-template-kwargs".to_string(),
                    format!(r#"{{"reasoning_effort":"{}"}}"#, self.reasoning_mode),
                ]),
                "off" => args.extend([
                    "--chat-template-kwargs".to_string(), r#"{"enable_thinking":false}"#.to_string(),
                    "--reasoning-budget".to_string(), "0".to_string(),
                ]),
                _ => {}
            },
            "binary" => match self.reasoning_mode.as_str() {
                "on" => args.extend(["--chat-template-kwargs".to_string(), r#"{"enable_thinking":true}"#.to_string()]),
                "off" => args.extend([
                    "--chat-template-kwargs".to_string(), r#"{"enable_thinking":false}"#.to_string(),
                    "--reasoning-budget".to_string(), "0".to_string(),
                ]),
                _ => {}
            },
            _ => {}
        }

        if self.reasoning_family != "none" && self.reasoning_mode != "off" {
            if self.reasoning_format != "default" {
                args.extend(["--reasoning-format".to_string(), self.reasoning_format.clone()]);
            }
            if self.reasoning_preserve {
                args.push("--reasoning-preserve".to_string());
            }
        }

        let stype = self.effective_spec_type();
        if stype != "off" {
            args.extend([
                "--spec-type".to_string(), stype.to_string(),
                "--spec-draft-n-max".to_string(), self.mtp_draft_max.to_string(),
            ]);
            if self.mtp_draft_p_min > 0.001 {
                args.extend(["--spec-draft-p-min".to_string(), format!("{:.2}", self.mtp_draft_p_min)]);
            }
        }
        if self.is_mtp_draft_enabled() && !self.mtp_draft_model_rel.trim().is_empty() {
            let draft_path = resolve_aux_gguf_path(
                dirs.effective_mtp(),
                dirs.models,
                &self.mtp_draft_model_rel,
            );
            args.push("--model-draft".to_string());
            args.push(draft_path.to_string_lossy().to_string());
        }

        self.append_missing_sampler_args(&mut args);

        let rpc_ep = resolved_rpc.map(str::trim).filter(|s| !s.is_empty());
        let rpc_offline_fallback = self.use_rpc && rpc_ep.is_none() && port_token != "{port}";
        if let Some(ep) = rpc_ep {
            args.extend(["--rpc".to_string(), ep.to_string(), "--cache-ram".to_string(), "0".to_string()]);
        } else if self.cache_ram_mib >= 0 {
            args.extend(["--cache-ram".to_string(), self.cache_ram_mib.to_string()]);
        }

        if self.enable_metrics { args.push("--metrics".to_string()); }
        if self.verbosity >= 0 { args.extend(["-lv".to_string(), self.verbosity.to_string()]); }
        if self.server_timeout > 0 { args.extend(["--timeout".to_string(), self.server_timeout.to_string()]); }

        crate::config::append_llama_cpp_schema_section_args(
            |k| self.engine_opts.get(k).map(String::as_str),
            &mut args,
        );

        args.extend(["--host".to_string(), host.trim().to_string(), "--port".to_string(), port_token.to_string()]);
        let extra_toks = split_cli_tokens(&self.extra_args);
        let extra_toks = if rpc_offline_fallback {
            super::strip_multi_gpu_fallback_args(extra_toks)
        } else {
            extra_toks
        };
        for extra in extra_toks {
            args.push(extra);
        }
        args
    }

    pub fn build_template_flags_string(&self, models_dir: &str) -> String {
        let mut clone_no_samplers = self.clone();
        clone_no_samplers.use_custom_sampling = false;
        let full_model = Path::new(models_dir).join(&self.model_rel_path).to_string_lossy().to_string();
        let args = clone_no_samplers.build_cli_args_with_port(models_dir, "{host}", "{port}");
        let mut out = Vec::with_capacity(args.len());
        for tok in args {
            let replaced = if tok == full_model {
                "{model}".to_string()
            } else if tok == self.ctx_size.to_string() && out.last().map(|s: &String| s == "-c").unwrap_or(false) {
                "{ctx}".to_string()
            } else {
                tok
            };
            if replaced.contains(' ') || replaced.contains('"') {
                out.push(format!("'{replaced}'"));
            } else {
                out.push(replaced);
            }
        }
        out.join(" ")
    }

    pub fn expand_manual_args(&self, raw: &str, models_dir: &str, host: &str, port_token: &str) -> Vec<String> {
        let full_model = Path::new(models_dir).join(&self.model_rel_path).to_string_lossy().to_string();
        let ctx_s = self.ctx_size.to_string();
        let host_s = host.trim();
        let addr_s = format!("{host_s}:{port_token}");
        split_cli_tokens(raw)
            .into_iter()
            .map(|tok| {
                tok.replace("{model}", &full_model)
                    .replace("{ctx}", &ctx_s)
                    .replace("{host}", host_s)
                    .replace("{port}", port_token)
                    .replace("{addr}", &addr_s)
            })
            .collect()
    }

    pub fn build_ini_section(&self, models_dir: &str, fallback_name: &str) -> String {
        self.build_ini_section_with_rpc(models_dir, fallback_name, self.legacy_rpc_opt())
    }

    pub fn build_ini_section_with_rpc(
        &self,
        models_dir: &str,
        fallback_name: &str,
        resolved_rpc: Option<&str>,
    ) -> String {
        self.build_ini_section_with_dirs(
            ModelDirs::from_models_only(models_dir),
            fallback_name,
            resolved_rpc,
        )
    }

    pub fn build_ini_section_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        fallback_name: &str,
        resolved_rpc: Option<&str>,
    ) -> String {
        let sec_name = if !self.alias.trim().is_empty() {
            self.alias.trim()
        } else if !self.slot_name.trim().is_empty() {
            self.slot_name.trim()
        } else {
            fallback_name
        };
        let full_path = Path::new(dirs.models).join(&self.model_rel_path);
        let mut lines = vec![
            format!("[{sec_name}]"),
            format!("model = {}", full_path.display()),
        ];
        if self.use_mmproj && !self.mmproj_rel_path.trim().is_empty() {
            let mmproj_path = resolve_aux_gguf_path(
                dirs.effective_mmproj(),
                dirs.models,
                &self.mmproj_rel_path,
            );
            lines.push(format!("mmproj = {}", mmproj_path.display()));
        }
        lines.extend([
            format!("ctx-size = {}", self.ctx_size),
            format!("batch-size = {}", self.batch_size),
            format!("ubatch-size = {}", self.ubatch_size),
            format!("n-gpu-layers = {}", if self.ngl_mode == "auto" { "auto".to_string() } else { self.ngl_layers.to_string() }),
            format!("threads = {}", self.threads),
        ]);
        if self.threads_batch > 0 { lines.push(format!("threads-batch = {}", self.threads_batch)); }
        lines.extend([
            format!("flash-attn = {}", self.flash_attn),
            format!("cache-type-k = {}", self.cache_type_k),
            format!("cache-type-v = {}", self.cache_type_v),
            format!("parallel = {}", self.parallel_slots),
            format!("jinja = {}", if self.jinja { "true" } else { "false" }),
        ]);

        if self.no_kv_offload { lines.push("no-kv-offload = true".to_string()); }
        if self.kv_unified { lines.push("kv-unified = true".to_string()); }
        if self.swa_full { lines.push("swa-full = true".to_string()); }
        if self.ctx_checkpoints > 0 { lines.push(format!("ctx-checkpoints = {}", self.ctx_checkpoints)); }
        if self.load_mode != "auto" { lines.push(format!("load-mode = {}", self.load_mode)); }
        if self.fit_mode != "default" {
            lines.push(format!("fit = {}", self.fit_mode));
            if self.fit_mode == "on" && self.fit_target_mib != 1024 {
                lines.push(format!("fit-target = {}", self.fit_target_mib));
            }
        }
        if self.moe_enabled {
            if self.all_moe_cpu { lines.push("cpu-moe = true".to_string()); }
            else if self.n_cpu_moe > 0 { lines.push(format!("n-cpu-moe = {}", self.n_cpu_moe)); }
            if self.moe_cache_mib > 0 {
                lines.push(format!("moe-cache-mib = {}", self.moe_cache_mib));
                if self.moe_cache_cpu_share > 0.001 {
                    lines.push(format!("moe-cache-cpu-share = {:.2}", self.moe_cache_cpu_share));
                }
            }
        }
        if self.n_cpu_ffn > 0 { lines.push(format!("n-cpu-ffn = {}", self.n_cpu_ffn)); }

        match self.reasoning_family.as_str() {
            "effort3" => match self.reasoning_mode.as_str() {
                "minimal" | "low" | "medium" | "high" | "xhigh" | "max" => lines.push(format!(
                    r#"chat-template-kwargs = {{"reasoning_effort":"{}"}}"#,
                    self.reasoning_mode
                )),
                "off" => {
                    lines.push(r#"chat-template-kwargs = {"enable_thinking":false}"#.to_string());
                    lines.push("reasoning-budget = 0".to_string());
                }
                _ => {}
            },
            "binary" => match self.reasoning_mode.as_str() {
                "on" => lines.push(r#"chat-template-kwargs = {"enable_thinking":true}"#.to_string()),
                "off" => {
                    lines.push(r#"chat-template-kwargs = {"enable_thinking":false}"#.to_string());
                    lines.push("reasoning-budget = 0".to_string());
                }
                _ => {}
            },
            _ => {}
        }

        if self.reasoning_family != "none" && self.reasoning_mode != "off" {
            if self.reasoning_format != "default" { lines.push(format!("reasoning-format = {}", self.reasoning_format)); }
            if self.reasoning_preserve { lines.push("reasoning-preserve = true".to_string()); }
        }

        let stype = self.effective_spec_type();
        if stype != "off" {
            lines.push(format!("spec-type = {stype}"));
            lines.push(format!("spec-draft-n-max = {}", self.mtp_draft_max));
            if self.mtp_draft_p_min > 0.001 { lines.push(format!("spec-draft-p-min = {:.2}", self.mtp_draft_p_min)); }
        }
        if self.is_mtp_draft_enabled() && !self.mtp_draft_model_rel.trim().is_empty() {
            let draft_path = resolve_aux_gguf_path(
                dirs.effective_mtp(),
                dirs.models,
                &self.mtp_draft_model_rel,
            );
            lines.push(format!("model-draft = {}", draft_path.display()));
        }

        if self.use_custom_sampling {
            lines.push(format!("temp = {:.2}", self.temp));
            lines.push(format!("min-p = {:.2}", self.min_p));
            lines.push(format!("top-p = {:.2}", self.top_p));
            lines.push(format!("top-k = {}", self.top_k));
            if self.presence_penalty.abs() > 0.001 { lines.push(format!("presence-penalty = {:.2}", self.presence_penalty)); }
            if (self.repeat_penalty - 1.0).abs() > 0.001 { lines.push(format!("repeat-penalty = {:.2}", self.repeat_penalty)); }
            if self.dry_multiplier > 0.001 {
                lines.push(format!("dry-multiplier = {:.2}", self.dry_multiplier));
                lines.push(format!("dry-base = {:.2}", self.dry_base));
                lines.push(format!("dry-allowed-length = {}", self.dry_allowed_length));
            }
        }

        let rpc_ep = resolved_rpc.map(str::trim).filter(|s| !s.is_empty());
        let rpc_offline_fallback = self.use_rpc && rpc_ep.is_none();
        if let Some(ep) = rpc_ep {
            lines.push(format!("rpc = {ep}"));
            lines.push("cache-ram = 0".to_string());
        } else if self.cache_ram_mib >= 0 {
            lines.push(format!("cache-ram = {}", self.cache_ram_mib));
        }

        let tokens = split_cli_tokens(&self.extra_args);
        let tokens = if rpc_offline_fallback {
            super::strip_multi_gpu_fallback_args(tokens)
        } else {
            tokens
        };
        let mut i = 0;
        while i < tokens.len() {
            let k = tokens[i].trim_start_matches('-');
            if i + 1 < tokens.len() && !tokens[i + 1].starts_with('-') {
                lines.push(format!("{} = {}", k, tokens[i + 1]));
                i += 2;
            } else {
                lines.push(format!("{} = true", k));
                i += 1;
            }
        }
        lines.join("\n")
    }
}


impl ModelProfile {


    pub fn seed_advanced_flags_from_simple(&self, models_dir: &str) -> String {
        if self.effective_engine_kind() == "custom" {
            self.single.extra_args.clone()
        } else {
            self.single.build_template_flags_string(models_dir)
        }
    }

    pub fn split_quoted_args(raw: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut quote: Option<char> = None;
        let mut chars = raw.chars().peekable();
        while let Some(ch) = chars.next() {
            if let Some(q) = quote {
                if q == '"' && ch == '\\' && chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            } else {
                match ch {
                    '"' | '\'' => quote = Some(ch),
                    c if c.is_whitespace() => {
                        if !cur.is_empty() {
                            out.push(std::mem::take(&mut cur));
                        }
                    }
                    c => cur.push(c),
                }
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }

    pub fn build_manual_args_with_port(&self, models_dir: &str, host: &str, port_token: &str) -> Vec<String> {
        self.build_manual_args_with_port_and_rpc(models_dir, host, port_token, self.single.legacy_rpc_opt())
    }

    pub fn build_manual_args_with_port_and_rpc(
        &self,
        models_dir: &str,
        host: &str,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        self.build_manual_args_with_dirs(
            ModelDirs::from_models_only(models_dir),
            host,
            port_token,
            resolved_rpc,
        )
    }

    pub fn build_manual_args_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        host: &str,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        let full_model = Path::new(dirs.models)
            .join(&self.single.model_rel_path)
            .to_string_lossy()
            .to_string();
        let full_mmproj = if !self.single.mmproj_rel_path.trim().is_empty() {
            resolve_aux_gguf_path(
                dirs.effective_mmproj(),
                dirs.models,
                &self.single.mmproj_rel_path,
            )
            .to_string_lossy()
            .to_string()
        } else {
            String::new()
        };
        let full_mtp = if !self.single.mtp_draft_model_rel.trim().is_empty() {
            resolve_aux_gguf_path(
                dirs.effective_mtp(),
                dirs.models,
                &self.single.mtp_draft_model_rel,
            )
            .to_string_lossy()
            .to_string()
        } else {
            String::new()
        };
        let ctx_s = self.single.ctx_size.to_string();
        let host_s = host.trim();
        let addr_s = format!("{host_s}:{port_token}");
        let models_root = dirs.models.trim().trim_end_matches(['\\', '/']);
        let mmproj_root = dirs.effective_mmproj().trim().trim_end_matches(['\\', '/']);
        let mtp_root = dirs.effective_mtp().trim().trim_end_matches(['\\', '/']);
        let raw_args: Vec<String> = Self::split_quoted_args(&self.manual_flags)
            .into_iter()
            .map(|tok| {
                let mut t = tok
                    .replace("{model}", &full_model)
                    .replace("{mmproj}", &full_mmproj)
                    .replace("{mtp}", &full_mtp)
                    .replace("{draft}", &full_mtp)
                    .replace("{ctx}", &ctx_s)
                    .replace("{host}", host_s)
                    .replace("{port}", port_token)
                    .replace("{addr}", &addr_s);
                if let Some(rest) = t.strip_prefix("__MODELS__\\").or_else(|| t.strip_prefix("__MODELS__/")) {
                    t = Path::new(models_root).join(rest).to_string_lossy().to_string();
                } else if let Some(rest) = t.strip_prefix("__MMPROJ__\\").or_else(|| t.strip_prefix("__MMPROJ__/")) {
                    t = Path::new(mmproj_root).join(rest).to_string_lossy().to_string();
                } else if let Some(rest) = t.strip_prefix("__MTP__\\").or_else(|| t.strip_prefix("__MTP__/")) {
                    t = Path::new(mtp_root).join(rest).to_string_lossy().to_string();
                }
                t
            })
            .collect();

        let resolved_ep = resolved_rpc.map(str::trim).filter(|s| !s.is_empty());
        let rpc_offline_fallback =
            self.single.use_rpc && resolved_ep.is_none() && port_token != "{port}";
        let mut args: Vec<String> = Vec::with_capacity(raw_args.len());
        let mut i = 0;
        while i < raw_args.len() {
            if raw_args[i] == "--rpc" && i + 1 < raw_args.len() {
                if let Some(ep) = resolved_ep {
                    args.push("--rpc".to_string());
                    args.push(ep.to_string());
                } else if !self.single.use_rpc {
                    args.push(raw_args[i].clone());
                    args.push(raw_args[i + 1].clone());
                }
                i += 2;
            } else if raw_args[i].starts_with("--rpc=") {
                if let Some(ep) = resolved_ep {
                    args.push(format!("--rpc={ep}"));
                } else if !self.single.use_rpc {
                    args.push(raw_args[i].clone());
                }
                i += 1;
            } else {
                args.push(raw_args[i].clone());
                i += 1;
            }
        }
        if rpc_offline_fallback {
            args = super::strip_multi_gpu_fallback_args(args);
        }

        if self.single.use_custom_sampling && !args.iter().any(|a| a == "--temp") {
            args.extend([
                "--temp".to_string(), format!("{:.2}", self.single.temp),
                "--min-p".to_string(), format!("{:.2}", self.single.min_p),
                "--top-p".to_string(), format!("{:.2}", self.single.top_p),
                "--top-k".to_string(), self.single.top_k.to_string(),
            ]);
            if self.single.presence_penalty.abs() > 0.001 {
                args.extend(["--presence-penalty".to_string(), format!("{:.2}", self.single.presence_penalty)]);
            }
            if (self.single.repeat_penalty - 1.0).abs() > 0.001 {
                args.extend(["--repeat-penalty".to_string(), format!("{:.2}", self.single.repeat_penalty)]);
            }
            if self.single.dry_multiplier > 0.001 {
                args.extend([
                    "--dry-multiplier".to_string(), format!("{:.2}", self.single.dry_multiplier),
                    "--dry-base".to_string(), format!("{:.2}", self.single.dry_base),
                    "--dry-allowed-length".to_string(), self.single.dry_allowed_length.to_string(),
                ]);
            }
        }
        args
    }

    pub fn generate_manual_template(&self) -> String {
        self.generate_manual_template_with_rpc(self.single.legacy_rpc_opt())
    }

    pub fn generate_manual_template_with_rpc(&self, resolved_rpc: Option<&str>) -> String {
        self.generate_manual_template_with_dirs(
            ModelDirs::from_models_only("__MODELS__"),
            resolved_rpc,
        )
    }

    pub fn custom_mtp_flag_name(&self) -> &'static str {
        let lbl = self.engine_label.to_ascii_lowercase();
        let exe = self.effective_engine_exe().to_ascii_lowercase();
        if lbl.contains("rusting") || lbl.contains("strata") || exe.contains("rusting") || exe.contains("strata") {
            "--mtp-model"
        } else {
            "--model-draft"
        }
    }

    pub fn merge_custom_aux_flags(&self, raw_flags: &str, dirs: ModelDirs<'_>) -> String {
        if raw_flags.trim().is_empty() {
            return String::new();
        }
        let tokens = Self::split_quoted_args(raw_flags);
        let mmproj_path = if self.single.use_mmproj && !self.single.mmproj_rel_path.trim().is_empty() {
            Some(
                resolve_aux_gguf_path(
                    dirs.effective_mmproj(),
                    dirs.models,
                    &self.single.mmproj_rel_path,
                )
                .to_string_lossy()
                .to_string(),
            )
        } else {
            None
        };
        let mtp_path = if self.single.is_mtp_draft_enabled()
            && !self.single.mtp_draft_model_rel.trim().is_empty()
        {
            Some(
                resolve_aux_gguf_path(
                    dirs.effective_mtp(),
                    dirs.models,
                    &self.single.mtp_draft_model_rel,
                )
                .to_string_lossy()
                .to_string(),
            )
        } else {
            None
        };

        let mut out: Vec<String> = Vec::with_capacity(tokens.len() + 6);
        let mut wrote_mmproj = false;
        let mut wrote_mtp = false;
        let mut wrote_parallel = false;
        let mut i = 0;

        while i < tokens.len() {
            let tok = tokens[i].as_str();
            let (flag, eq_val): (&str, Option<&str>) = match tok.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (tok, None),
            };
            match flag {
                "--mmproj" => {
                    let step = if eq_val.is_none() && i + 1 < tokens.len() { 2 } else { 1 };
                    if let Some(ref p) = mmproj_path
                        && !wrote_mmproj
                    {
                        out.push("--mmproj".to_string());
                        out.push(p.clone());
                        wrote_mmproj = true;
                    }
                    i += step;
                }
                "--mtp-model" | "--draft-model" | "--model-draft" | "-md" => {
                    let step = if eq_val.is_none() && i + 1 < tokens.len() { 2 } else { 1 };
                    if let Some(ref p) = mtp_path
                        && !wrote_mtp
                    {
                        out.push(flag.to_string());
                        out.push(p.clone());
                        wrote_mtp = true;
                    }
                    i += step;
                }
                "--parallel" | "-np" => {
                    let step = if eq_val.is_none() && i + 1 < tokens.len() { 2 } else { 1 };
                    if !wrote_parallel {
                        out.push(flag.to_string());
                        out.push(self.single.parallel_slots.max(1).to_string());
                        wrote_parallel = true;
                    }
                    i += step;
                }
                _ => {
                    out.push(tokens[i].clone());
                    i += 1;
                }
            }
        }

        if let Some(p) = mmproj_path
            && !wrote_mmproj
        {
            out.push("--mmproj".to_string());
            out.push(p);
        }
        if let Some(p) = mtp_path
            && !wrote_mtp
        {
            out.push(self.custom_mtp_flag_name().to_string());
            out.push(p);
        }
        if !wrote_parallel && self.single.parallel_slots > 1 {
            out.push("--parallel".to_string());
            out.push(self.single.parallel_slots.to_string());
        }

        out.into_iter()
            .map(|a| quote_for_swap(&a))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn generate_manual_template_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        resolved_rpc: Option<&str>,
    ) -> String {
        if self.effective_engine_kind() == "custom" {
            let base = if !self.single.extra_args.trim().is_empty() {
                self.single.extra_args.as_str()
            } else {
                self.manual_flags.as_str()
            };
            return self.merge_custom_aux_flags(base, dirs);
        }
        let template_dirs = ModelDirs {
            models: "__MODELS__",
            mmproj: if dirs.effective_mmproj().trim().is_empty() {
                "__MMPROJ__"
            } else {
                dirs.effective_mmproj()
            },
            mtp: if dirs.effective_mtp().trim().is_empty() {
                "__MTP__"
            } else {
                dirs.effective_mtp()
            },
        };
        let mut args =
            self.single
                .build_cli_args_with_dirs(template_dirs, &self.host, "{port}", resolved_rpc);
        let mut i = 0;
        while i + 1 < args.len() {
            if args[i] == "-m" {
                args[i + 1] = "{model}".to_string();
            } else if args[i] == "-c" {
                args[i + 1] = "{ctx}".to_string();
            } else if args[i] == "--host" {
                args[i + 1] = "{host}".to_string();
            }
            i += 1;
        }
        args.into_iter().map(|a| quote_for_swap(&a)).collect::<Vec<_>>().join(" ")
    }

    pub fn build_args_with_port(&self, models_dir: &str, port_token: &str) -> Vec<String> {
        self.build_args_with_port_and_rpc(models_dir, port_token, self.single.legacy_rpc_opt())
    }

    pub fn build_args_with_port_and_rpc(
        &self,
        models_dir: &str,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        self.build_args_with_dirs(
            ModelDirs::from_models_only(models_dir),
            port_token,
            resolved_rpc,
        )
    }

    pub fn build_args_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        port_token: &str,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        if self.use_manual_flags && !self.manual_flags.trim().is_empty() {
            self.build_manual_args_with_dirs(dirs, &self.host, port_token, resolved_rpc)
        } else if self.effective_engine_kind() == "custom" {
            self.expand_custom_template_with_dirs(&self.single.extra_args, dirs, port_token)
        } else {
            self.single
                .build_cli_args_with_dirs(dirs, &self.host, port_token, resolved_rpc)
        }
    }

    pub fn build_llama_args(&self, models_dir: &str) -> Vec<String> {
        self.build_args_with_port(models_dir, &self.port.to_string())
    }

    pub fn build_llama_args_with_rpc(&self, models_dir: &str, resolved_rpc: Option<&str>) -> Vec<String> {
        self.build_args_with_port_and_rpc(models_dir, &self.port.to_string(), resolved_rpc)
    }

    pub fn build_llama_args_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        resolved_rpc: Option<&str>,
    ) -> Vec<String> {
        self.build_args_with_dirs(dirs, &self.port.to_string(), resolved_rpc)
    }

    pub fn expand_custom_template(&self, template: &str, models_dir: &str, port_token: &str) -> Vec<String> {
        self.expand_custom_template_with_dirs(
            template,
            ModelDirs::from_models_only(models_dir),
            port_token,
        )
    }

    pub fn expand_custom_template_with_dirs(
        &self,
        template: &str,
        dirs: ModelDirs<'_>,
        port_token: &str,
    ) -> Vec<String> {
        let merged = self.merge_custom_aux_flags(template, dirs);
        if merged.trim().is_empty() {
            return Vec::new();
        }
        let full_model = Path::new(dirs.models)
            .join(&self.single.model_rel_path)
            .to_string_lossy()
            .to_string();
        let full_mmproj = if !self.single.mmproj_rel_path.trim().is_empty() {
            resolve_aux_gguf_path(
                dirs.effective_mmproj(),
                dirs.models,
                &self.single.mmproj_rel_path,
            )
            .to_string_lossy()
            .to_string()
        } else {
            String::new()
        };
        let full_mtp = if !self.single.mtp_draft_model_rel.trim().is_empty() {
            resolve_aux_gguf_path(
                dirs.effective_mtp(),
                dirs.models,
                &self.single.mtp_draft_model_rel,
            )
            .to_string_lossy()
            .to_string()
        } else {
            String::new()
        };
        let ctx_s = self.single.ctx_size.to_string();
        let host_s = self.host.trim();
        let addr_s = format!("{host_s}:{port_token}");
        let models_root = dirs.models.trim().trim_end_matches(['\\', '/']);
        let mmproj_root = dirs.effective_mmproj().trim().trim_end_matches(['\\', '/']);
        let mtp_root = dirs.effective_mtp().trim().trim_end_matches(['\\', '/']);
        Self::split_quoted_args(&merged)
            .into_iter()
            .map(|tok| {
                let mut t = tok
                    .replace("{model}", &full_model)
                    .replace("{mmproj}", &full_mmproj)
                    .replace("{mtp}", &full_mtp)
                    .replace("{draft}", &full_mtp)
                    .replace("{ctx}", &ctx_s)
                    .replace("{host}", host_s)
                    .replace("{port}", port_token)
                    .replace("{addr}", &addr_s);
                if let Some(rest) = t.strip_prefix("__MODELS__\\").or_else(|| t.strip_prefix("__MODELS__/")) {
                    t = Path::new(models_root).join(rest).to_string_lossy().to_string();
                } else if let Some(rest) = t.strip_prefix("__MMPROJ__\\").or_else(|| t.strip_prefix("__MMPROJ__/")) {
                    t = Path::new(mmproj_root).join(rest).to_string_lossy().to_string();
                } else if let Some(rest) = t.strip_prefix("__MTP__\\").or_else(|| t.strip_prefix("__MTP__/")) {
                    t = Path::new(mtp_root).join(rest).to_string_lossy().to_string();
                }
                t
            })
            .collect()
    }





    pub fn code_text(&self, models_dir: &str) -> String {
        self.code_text_with_rpc(models_dir, self.single.legacy_rpc_opt())
    }

    pub fn code_text_with_rpc(&self, models_dir: &str, resolved_rpc: Option<&str>) -> String {
        self.code_text_with_dirs(ModelDirs::from_models_only(models_dir), resolved_rpc)
    }

    pub fn code_text_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        resolved_rpc: Option<&str>,
    ) -> String {
        let env_prefix = if self.should_disable_cuda_pinned() {
            "$env:GGML_CUDA_NO_PINNED = \"1\"\n"
        } else {
            ""
        };
        format!(
            "{env_prefix}{} {}",
            self.effective_engine_exe(),
            self.build_llama_args_with_dirs(dirs, resolved_rpc).join(" ")
        )
    }
}

