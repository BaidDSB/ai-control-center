use super::schema::ModelDirs;
use super::routing::quote_for_swap;
use super::schema::{ModelProfile, ModelSpec};
use std::collections::HashMap;
use std::path::Path;

pub fn split_cli_tokens(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' {
                    if let Some(&next) = chars.peek() {
                        if next == '"' || next == '\\' {
                            cur.push(chars.next().unwrap());
                        } else {
                            cur.push(ch);
                        }
                    } else {
                        cur.push(ch);
                    }
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(ch);
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn resolve_aux_gguf_path(
    primary_dir: &str,
    fallback_dir: &str,
    rel_or_abs: &str,
) -> std::path::PathBuf {
    let trimmed = rel_or_abs.trim();
    let p = Path::new(trimmed);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let base = if !primary_dir.trim().is_empty() {
        primary_dir.trim()
    } else {
        fallback_dir.trim()
    };
    if base.is_empty() {
        p.to_path_buf()
    } else {
        Path::new(base).join(trimmed)
    }
}

fn strip_aux_prefix(raw: &str, primary_dir: &str, fallback_dir: &str) -> String {
    let trimmed = raw.trim();
    for prefix in [
        "__MODELS__\\",
        "__MODELS__/",
        "__MMPROJ__\\",
        "__MMPROJ__/",
        "__MTP__\\",
        "__MTP__/",
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    for dir in [primary_dir, fallback_dir] {
        let d = dir.trim().trim_end_matches(['\\', '/']);
        if !d.is_empty() && trimmed.len() > d.len() && trimmed.is_char_boundary(d.len()) {
            let matches_dir = if cfg!(windows) {
                trimmed[..d.len()].eq_ignore_ascii_case(d)
            } else {
                &trimmed[..d.len()] == d
            };
            if matches_dir {
                let after = &trimmed[d.len()..];
                if after.starts_with('\\') || after.starts_with('/') {
                    let rest = after.trim_start_matches(['\\', '/']);
                    if !rest.is_empty() {
                        return rest.to_string();
                    }
                }
            }
        }
    }
    trimmed.to_string()
}

fn strip_model_prefix(raw: &str, models_dir: &str) -> String {
    strip_aux_prefix(raw, models_dir, models_dir)
}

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
                "xhigh" => args.extend(["--chat-template-kwargs".to_string(), r#"{"reasoning_effort":"xhigh"}"#.to_string()]),
                "medium" => args.extend(["--chat-template-kwargs".to_string(), r#"{"reasoning_effort":"medium"}"#.to_string()]),
                "low" => args.extend(["--chat-template-kwargs".to_string(), r#"{"reasoning_effort":"low"}"#.to_string()]),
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

        if let Some(ep) = resolved_rpc.map(str::trim).filter(|s| !s.is_empty()) {
            args.extend(["--rpc".to_string(), ep.to_string(), "--cache-ram".to_string(), "0".to_string()]);
        } else if self.cache_ram_mib >= 0 {
            args.extend(["--cache-ram".to_string(), self.cache_ram_mib.to_string()]);
        }

        if self.enable_metrics { args.push("--metrics".to_string()); }
        if self.verbosity >= 0 { args.extend(["-lv".to_string(), self.verbosity.to_string()]); }
        if self.server_timeout > 0 { args.extend(["--timeout".to_string(), self.server_timeout.to_string()]); }

        args.extend(["--host".to_string(), host.trim().to_string(), "--port".to_string(), port_token.to_string()]);
        for extra in split_cli_tokens(&self.extra_args) {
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
                "xhigh" => lines.push(r#"chat-template-kwargs = {"reasoning_effort":"xhigh"}"#.to_string()),
                "medium" => lines.push(r#"chat-template-kwargs = {"reasoning_effort":"medium"}"#.to_string()),
                "low" => lines.push(r#"chat-template-kwargs = {"reasoning_effort":"low"}"#.to_string()),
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

        if let Some(ep) = resolved_rpc.map(str::trim).filter(|s| !s.is_empty()) {
            lines.push(format!("rpc = {ep}"));
            lines.push("cache-ram = 0".to_string());
        } else if self.cache_ram_mib >= 0 {
            lines.push(format!("cache-ram = {}", self.cache_ram_mib));
        }

        let tokens = split_cli_tokens(&self.extra_args);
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

    pub fn sync_simple_from_manual_flags(&mut self, models_dir: &str) {
        self.sync_simple_from_manual_flags_with_dirs(ModelDirs::from_models_only(models_dir));
    }

    pub fn sync_simple_from_manual_flags_with_dirs(&mut self, dirs: ModelDirs<'_>) {
        if self.effective_engine_kind() == "custom" {
            self.single.extra_args = self.manual_flags.clone();
            self.single.use_mmproj = false;
            self.single.mmproj_rel_path.clear();
            self.single.use_mtp_draft_model = Some(false);
            self.single.mtp_draft_model_rel.clear();
            let tokens = Self::split_quoted_args(&self.manual_flags);
            let mut i = 0;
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
                match flag {
                    "--mmproj" => {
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
                    }
                    "--mtp-model" | "--draft-model" | "--model-draft" | "-md" => {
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
                    }
                    "--parallel" | "-np" => {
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
                    }
                    _ => {
                        i += 1;
                    }
                }
            }
            return;
        }
        let models_dir = dirs.models;

        let tokens = Self::split_quoted_args(&self.manual_flags);
        let prev_reasoning_family = self.single.reasoning_family.clone();

        // Reset optional/toggleable Simple Mode fields so removed flags turn off cleanly.
        self.single.use_mmproj = false;
        self.single.mmproj_rel_path.clear();
        self.single.use_alias = false;
        self.single.threads_batch = 0;
        self.single.no_kv_offload = false;
        self.single.kv_unified = false;
        self.single.swa_full = false;
        self.single.ctx_checkpoints = 0;
        self.single.load_mode = "auto".to_string();
        self.single.fit_mode = "default".to_string();
        self.single.fit_target_mib = 1024;
        self.single.jinja = false;
        self.single.moe_enabled = false;
        self.single.all_moe_cpu = false;
        self.single.moe_cache_mib = 0;
        self.single.moe_cache_cpu_share = 0.0;
        self.single.n_cpu_ffn = 0;
        self.single.reasoning_preserve = false;
        self.single.mtp_draft_p_min = 0.0;
        self.single.use_mtp_draft_model = Some(false);
        self.single.mtp_draft_model_rel.clear();
        self.single.use_rpc = false;
        self.single.enable_metrics = false;
        self.single.verbosity = -1;
        self.single.server_timeout = 0;

        let mut saw_reasoning_mode = false;
        let mut parsed_reasoning_format: Option<String> = None;
        let mut parsed_reasoning_preserve = false;
        let mut parsed_spec_type: Option<String> = None;
        let mut parsed_model_draft: Option<String> = None;
        let mut parsed_cache_ram: Option<i32> = None;

        let mut saw_sampler = false;
        let mut saw_presence = false;
        let mut saw_repeat = false;
        let mut saw_dry_mult = false;

        let mut extra_tokens: Vec<String> = Vec::new();
        let mut i = 0;

        while i < tokens.len() {
            let tok = &tokens[i];
            let (flag_name, inline_val): (&str, Option<&str>) = if tok.starts_with('-') {
                if let Some((k, v)) = tok.split_once('=') {
                    (k, Some(v))
                } else {
                    (tok.as_str(), None)
                }
            } else {
                (tok.as_str(), None)
            };

            let val_opt: Option<(String, usize)> = if let Some(v) = inline_val {
                Some((v.to_string(), 1))
            } else if i + 1 < tokens.len() {
                Some((tokens[i + 1].clone(), 2))
            } else {
                None
            };

            match flag_name {
                "-m" | "--model" => {
                    if let Some((val, step)) = val_opt {
                        if val != "{model}" && !val.trim().is_empty() {
                            self.single.model_rel_path = strip_model_prefix(&val, models_dir);
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--alias" | "-a" => {
                    if let Some((val, step)) = val_opt {
                        self.single.use_alias = true;
                        self.single.alias = val;
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-c" | "--ctx-size" => {
                    if let Some((val, step)) = val_opt {
                        if val != "{ctx}"
                            && let Ok(n) = val.parse::<u32>()
                            && n >= 512
                        {
                            self.single.ctx_size = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-b" | "--batch-size" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>()
                            && n > 0
                        {
                            self.single.batch_size = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-ub" | "--ubatch-size" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>()
                            && n > 0
                        {
                            self.single.ubatch_size = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-ngl" | "--n-gpu-layers" | "--gpu-layers" => {
                    if let Some((val, step)) = val_opt {
                        if val.eq_ignore_ascii_case("auto") {
                            self.single.ngl_mode = "auto".to_string();
                        } else if val.eq_ignore_ascii_case("all") {
                            self.single.ngl_mode = "custom".to_string();
                            self.single.ngl_layers = 999;
                        } else if let Ok(n) = val.parse::<i32>() {
                            self.single.ngl_mode = "custom".to_string();
                            self.single.ngl_layers = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-t" | "--threads" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>()
                            && n > 0
                        {
                            self.single.threads = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-tb" | "--threads-batch" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.threads_batch = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-fa" | "--flash-attn" => {
                    if let Some(v) = inline_val {
                        match v.to_ascii_lowercase().as_str() {
                            "on" | "1" | "true" => self.single.flash_attn = "on".to_string(),
                            "off" | "0" | "false" => self.single.flash_attn = "off".to_string(),
                            "auto" => self.single.flash_attn = "auto".to_string(),
                            _ => extra_tokens.push(tok.clone()),
                        }
                        i += 1;
                    } else if i + 1 < tokens.len()
                        && matches!(
                            tokens[i + 1].to_ascii_lowercase().as_str(),
                            "on" | "off" | "auto" | "1" | "0"
                        )
                    {
                        match tokens[i + 1].to_ascii_lowercase().as_str() {
                            "on" | "1" => self.single.flash_attn = "on".to_string(),
                            "off" | "0" => self.single.flash_attn = "off".to_string(),
                            _ => self.single.flash_attn = "auto".to_string(),
                        }
                        i += 2;
                    } else {
                        self.single.flash_attn = "on".to_string();
                        i += 1;
                    }
                }
                "-ctk" | "--cache-type-k" => {
                    if let Some((val, step)) = val_opt {
                        self.single.cache_type_k = val;
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-ctv" | "--cache-type-v" => {
                    if let Some((val, step)) = val_opt {
                        self.single.cache_type_v = val;
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--parallel" | "-np" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>()
                            && n > 0
                        {
                            self.single.parallel_slots = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-nkvo" | "--no-kv-offload" => {
                    self.single.no_kv_offload = true;
                    i += 1;
                }
                "-kvu" | "--kv-unified" => {
                    self.single.kv_unified = true;
                    i += 1;
                }
                "--swa-full" => {
                    self.single.swa_full = true;
                    i += 1;
                }
                "--ctx-checkpoints" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.ctx_checkpoints = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-lm" | "--load-mode" => {
                    if let Some((val, step)) = val_opt {
                        self.single.load_mode = val;
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-fit" | "--fit" => {
                    if let Some((val, step)) = val_opt {
                        let lower = val.to_ascii_lowercase();
                        if matches!(lower.as_str(), "on" | "off" | "default") {
                            self.single.fit_mode = lower;
                        } else {
                            extra_tokens.push(tok.clone());
                            if step == 2 {
                                extra_tokens.push(val);
                            }
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--fit-target" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.fit_target_mib = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--jinja" => {
                    self.single.jinja = true;
                    i += 1;
                }
                "-cmoe" | "--cpu-moe" => {
                    self.single.moe_enabled = true;
                    self.single.all_moe_cpu = true;
                    i += 1;
                }
                "--n-cpu-moe" | "-ncmoe" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.moe_enabled = true;
                            self.single.all_moe_cpu = false;
                            self.single.n_cpu_moe = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--moe-cache-mib" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.moe_enabled = true;
                            self.single.moe_cache_mib = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--moe-cache-cpu-share" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            self.single.moe_enabled = true;
                            self.single.moe_cache_cpu_share = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "-ncffn" | "--n-cpu-ffn" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.n_cpu_ffn = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--chat-template-kwargs" => {
                    if let Some((val, step)) = val_opt {
                        let compact: String = val.chars().filter(|c| !c.is_whitespace()).collect();
                        match compact.as_str() {
                            r#"{"reasoning_effort":"xhigh"}"# | "{reasoning_effort:xhigh}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "xhigh".to_string();
                                saw_reasoning_mode = true;
                            }
                            r#"{"reasoning_effort":"medium"}"# | "{reasoning_effort:medium}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "medium".to_string();
                                saw_reasoning_mode = true;
                            }
                            r#"{"reasoning_effort":"low"}"# | "{reasoning_effort:low}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "low".to_string();
                                saw_reasoning_mode = true;
                            }
                            r#"{"enable_thinking":true}"# | "{enable_thinking:true}" => {
                                self.single.reasoning_family = "binary".to_string();
                                self.single.reasoning_mode = "on".to_string();
                                saw_reasoning_mode = true;
                            }
                            r#"{"enable_thinking":false}"# | "{enable_thinking:false}" => {
                                self.single.reasoning_family = if prev_reasoning_family == "effort3" {
                                    "effort3".to_string()
                                } else {
                                    "binary".to_string()
                                };
                                self.single.reasoning_mode = "off".to_string();
                                saw_reasoning_mode = true;
                            }
                            _ => {
                                extra_tokens.push(tok.clone());
                                if step == 2 {
                                    extra_tokens.push(val);
                                }
                            }
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--reasoning" => {
                    if let Some((val, step)) = val_opt {
                        match val.to_ascii_lowercase().as_str() {
                            "off" => {
                                self.single.reasoning_family = if prev_reasoning_family == "effort3" {
                                    "effort3".to_string()
                                } else {
                                    "binary".to_string()
                                };
                                self.single.reasoning_mode = "off".to_string();
                                saw_reasoning_mode = true;
                            }
                            "on" => {
                                self.single.reasoning_family = "binary".to_string();
                                self.single.reasoning_mode = "on".to_string();
                                saw_reasoning_mode = true;
                            }
                            _ => {
                                extra_tokens.push(tok.clone());
                                if step == 2 {
                                    extra_tokens.push(val);
                                }
                            }
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--reasoning-budget" => {
                    if let Some((val, step)) = val_opt {
                        if val.trim() == "0" {
                            if !saw_reasoning_mode {
                                self.single.reasoning_family = if prev_reasoning_family == "effort3" {
                                    "effort3".to_string()
                                } else {
                                    "binary".to_string()
                                };
                                self.single.reasoning_mode = "off".to_string();
                                saw_reasoning_mode = true;
                            }
                        } else {
                            extra_tokens.push(tok.clone());
                            if step == 2 {
                                extra_tokens.push(val);
                            }
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--reasoning-format" => {
                    if let Some((val, step)) = val_opt {
                        parsed_reasoning_format = Some(val);
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--reasoning-preserve" => {
                    parsed_reasoning_preserve = true;
                    i += 1;
                }
                "--spec-type" => {
                    if let Some((val, step)) = val_opt {
                        parsed_spec_type = Some(val);
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--spec-draft-n-max" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.mtp_draft_max = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--spec-draft-p-min" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            self.single.mtp_draft_p_min = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--mmproj" => {
                    if let Some((val, step)) = val_opt {
                        self.single.use_mmproj = true;
                        if val != "{mmproj}" {
                            self.single.mmproj_rel_path =
                                strip_aux_prefix(&val, dirs.effective_mmproj(), models_dir);
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--model-draft" | "-md" => {
                    if let Some((val, step)) = val_opt {
                        parsed_model_draft = Some(val);
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--temp" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            self.single.temp = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--min-p" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            self.single.min_p = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--top-p" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            self.single.top_p = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--top-k" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<i32>() {
                            saw_sampler = true;
                            self.single.top_k = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--presence-penalty" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            saw_presence = true;
                            self.single.presence_penalty = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--repeat-penalty" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            saw_repeat = true;
                            self.single.repeat_penalty = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--dry-multiplier" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            saw_dry_mult = true;
                            self.single.dry_multiplier = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--dry-base" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(f) = val.parse::<f32>() {
                            saw_sampler = true;
                            self.single.dry_base = f;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--dry-allowed-length" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            saw_sampler = true;
                            self.single.dry_allowed_length = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--rpc" => {
                    if let Some((val, step)) = val_opt {
                        self.single.use_rpc = true;
                        if !val.trim().is_empty() {
                            self.single.rpc_endpoint = val;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--cache-ram" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<i32>() {
                            parsed_cache_ram = Some(n);
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--metrics" => {
                    self.single.enable_metrics = true;
                    i += 1;
                }
                "-lv" | "--log-verbosity" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<i32>() {
                            self.single.verbosity = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--timeout" | "-to" => {
                    if let Some((val, step)) = val_opt {
                        if let Ok(n) = val.parse::<u32>() {
                            self.single.server_timeout = n;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--host" => {
                    if let Some((val, step)) = val_opt {
                        if val != "{host}" && !val.trim().is_empty() {
                            self.host = val;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                "--port" => {
                    if let Some((val, step)) = val_opt {
                        if val != "{port}"
                            && let Ok(p) = val.parse::<u16>()
                            && p >= 1024
                        {
                            self.port = p;
                        }
                        i += step;
                    } else {
                        extra_tokens.push(tok.clone());
                        i += 1;
                    }
                }
                _ => {
                    extra_tokens.push(tok.clone());
                    i += 1;
                }
            }
        }

        // Finalize reasoning fields without dropping standalone flags.
        if saw_reasoning_mode {
            if self.single.reasoning_mode != "off" {
                self.single.reasoning_format =
                    parsed_reasoning_format.unwrap_or_else(|| "default".to_string());
                self.single.reasoning_preserve = parsed_reasoning_preserve;
            } else {
                if let Some(fmt) = parsed_reasoning_format {
                    extra_tokens.push("--reasoning-format".to_string());
                    extra_tokens.push(fmt);
                }
                if parsed_reasoning_preserve {
                    extra_tokens.push("--reasoning-preserve".to_string());
                }
            }
        } else {
            self.single.reasoning_family = "none".to_string();
            self.single.reasoning_mode = "off".to_string();
            if let Some(fmt) = parsed_reasoning_format {
                extra_tokens.push("--reasoning-format".to_string());
                extra_tokens.push(fmt);
            }
            if parsed_reasoning_preserve {
                extra_tokens.push("--reasoning-preserve".to_string());
            }
        }

        // Finalize speculative decoding / MTP fields.
        if let Some(st) = parsed_spec_type {
            self.single.set_spec_type(&st);
        } else {
            self.single.set_spec_type("off");
            self.single.mtp_draft_p_min = 0.0;
        }
        if let Some(md) = parsed_model_draft {
            self.single.use_mtp_draft_model = Some(true);
            if md != "{mtp}" && md != "{draft}" {
                self.single.mtp_draft_model_rel =
                    strip_aux_prefix(&md, dirs.effective_mtp(), models_dir);
            }
        } else {
            self.single.use_mtp_draft_model = Some(false);
            self.single.mtp_draft_model_rel.clear();
        }

        // Finalize custom samplers.
        self.single.use_custom_sampling = saw_sampler;
        if saw_sampler {
            if !saw_presence {
                self.single.presence_penalty = 0.0;
            }
            if !saw_repeat {
                self.single.repeat_penalty = 1.0;
            }
            if !saw_dry_mult {
                self.single.dry_multiplier = 0.0;
            }
        }

        // Finalize cache-ram (treat --cache-ram 0 alongside --rpc as RPC's auto default).
        self.single.cache_ram_mib = match parsed_cache_ram {
            Some(0) if self.single.use_rpc => -1,
            Some(n) => n,
            None => -1,
        };

        self.single.extra_args = extra_tokens
            .into_iter()
            .map(|t| quote_for_swap(&t))
            .collect::<Vec<_>>()
            .join(" ");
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

fn parse_cli_pairs(tokens: &[String]) -> (Vec<(String, String)>, HashMap<String, String>) {
    let mut ordered = Vec::new();
    let mut map = HashMap::new();
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.starts_with('-') {
            if i + 1 < tokens.len() && !tokens[i + 1].starts_with('-') {
                let val = tokens[i + 1].clone();
                ordered.push((tok.clone(), val.clone()));
                map.insert(tok.clone(), val);
                i += 2;
            } else {
                ordered.push((tok.clone(), String::new()));
                map.insert(tok.clone(), String::new());
                i += 1;
            }
        } else {
            ordered.push((tok.clone(), String::new()));
            i += 1;
        }
    }
    (ordered, map)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Unchanged,
    Added,
    Modified,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CliDiff {
    pub exe_name: String,
    pub env_pinned: Option<DiffKind>,
    pub tokens: Vec<(String, DiffKind)>,
    pub removed: Vec<String>,
    pub change_count: usize,
}

pub fn compute_cli_diff(current: &ModelProfile, saved: &ModelProfile, models_dir: &str) -> CliDiff {
    compute_cli_diff_with_rpc(
        current,
        saved,
        models_dir,
        current.single.legacy_rpc_opt(),
        saved.single.legacy_rpc_opt(),
    )
}

pub fn compute_cli_diff_with_rpc(
    current: &ModelProfile,
    saved: &ModelProfile,
    models_dir: &str,
    cur_rpc: Option<&str>,
    sav_rpc: Option<&str>,
) -> CliDiff {
    let dirs = ModelDirs::from_models_only(models_dir);
    compute_cli_diff_with_dirs(current, saved, dirs, dirs, cur_rpc, sav_rpc)
}

pub fn compute_cli_diff_with_dirs(
    current: &ModelProfile,
    saved: &ModelProfile,
    cur_dirs: ModelDirs<'_>,
    sav_dirs: ModelDirs<'_>,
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
        || current.use_manual_flags != saved.use_manual_flags
        || current.use_advanced_flags != saved.use_advanced_flags
    {
        change_count += 1;
    }

    let cur_args = current.build_llama_args_with_dirs(cur_dirs, cur_rpc);
    let sav_args = saved.build_llama_args_with_dirs(sav_dirs, sav_rpc);
    let (cur_pairs, cur_map) = parse_cli_pairs(&cur_args);
    let (sav_pairs, sav_map) = parse_cli_pairs(&sav_args);

    let mut tokens = Vec::with_capacity(cur_pairs.len());
    for (k, v) in &cur_pairs {
        let pair_str = if v.is_empty() { k.clone() } else { format!("{k} {v}") };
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
            let pair_str = if v.is_empty() { k.clone() } else { format!("{k} {v}") };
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
        let mut args: Vec<String> = Vec::new();
        if let Some(sub) = schema.serve_subcommand {
            args.push(sub.to_string());
        }
        for &tok in schema.fixed_leading_args {
            args.push(tok.to_string());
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
            if schema.positional_model {
                args.push(full_model);
            } else if !schema.model_flag.is_empty() {
                args.push(schema.model_flag.to_string());
                args.push(full_model);
            }
        }

        if !schema.ctx_flag.is_empty() && self.single.ctx_size > 0 {
            args.push(schema.ctx_flag.to_string());
            args.push(self.single.ctx_size.to_string());
        }

        if let Some(mm_flag) = schema.mmproj_flag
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

        if let Some(mtp_flag) = schema.mtp_flag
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

        if let Some(p_flag) = schema.parallel_flag
            && self.single.parallel_slots > 1
        {
            args.push(p_flag.to_string());
            args.push(self.single.parallel_slots.to_string());
        }

        crate::config::append_override_cli_args(
            schema.schema_id,
            |k| self.single.engine_opts.get(k).map(String::as_str),
            &mut args,
        );

        for sec in schema.sections {
            for opt in sec.options {
                if !opt.is_visible_for_probed(probed_flags) {
                    continue;
                }
                let raw = self.single.engine_opts.get(opt.key).map(String::as_str);
                match opt.kind {
                    crate::config::EngineOptionKind::BoolFlag { default } => {
                        let enabled = raw
                            .map(|r| crate::config::EngineOptionSpec::parse_bool(r, default))
                            .unwrap_or(default);
                        if enabled {
                            args.push(opt.cli_flag.to_string());
                        }
                    }
                    crate::config::EngineOptionKind::IntRange {
                        default,
                        omit_default,
                        ..
                    } => {
                        if let Some(r) = raw
                            && let Ok(v) = r.trim().parse::<i32>()
                            && (!omit_default || v != default)
                        {
                            args.push(opt.cli_flag.to_string());
                            args.push(v.to_string());
                        }
                    }
                    crate::config::EngineOptionKind::FloatRange {
                        default,
                        omit_default,
                        ..
                    } => {
                        if let Some(r) = raw
                            && let Ok(v) = r.trim().parse::<f32>()
                            && (!omit_default || (v - default).abs() >= 1e-4)
                        {
                            args.push(opt.cli_flag.to_string());
                            args.push(format!("{v:.2}"));
                        }
                    }
                    crate::config::EngineOptionKind::Select { default, .. } => {
                        if let Some(r) = raw {
                            let val = r.trim();
                            if !val.is_empty() && !val.eq_ignore_ascii_case(default) {
                                args.push(opt.cli_flag.to_string());
                                args.push(val.to_string());
                            }
                        }
                    }
                    crate::config::EngineOptionKind::Text { default, .. } => {
                        if let Some(r) = raw {
                            let val = r.trim();
                            if !val.is_empty() && val != default {
                                args.push(opt.cli_flag.to_string());
                                args.push(val.to_string());
                            }
                        }
                    }
                }
            }
        }

        let host_s = if self.host.trim().is_empty() {
            "127.0.0.1"
        } else {
            self.host.trim()
        };
        match schema.port_style {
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

        if !self.single.extra_args.trim().is_empty() {
            let extra_toks = Self::split_quoted_args(&self.single.extra_args);
            args.extend(extra_toks);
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
        if schema.uses_llama_cpp_inspector || schema.schema_id == "generic_custom" {
            return self.generate_manual_template_with_dirs(dirs, resolved_rpc);
        }
        let mut args = self.build_schema_args_with_dirs(schema, dirs, "{port}", probed_flags);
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
            } else if !schema.ctx_flag.is_empty() && args[i] == schema.ctx_flag && i + 1 < args.len() {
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
        if schema.uses_llama_cpp_inspector || schema.schema_id == "generic_custom" {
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
        for sec in schema.sections {
            for opt in sec.options {
                if let crate::config::EngineOptionKind::BoolFlag { default: true } = opt.kind {
                    self.single
                        .engine_opts
                        .insert(opt.key.to_string(), "false".to_string());
                }
            }
        }

        let mut unknown: Vec<String> = Vec::new();
        let mut i = 0;

        // Skip leading serve subcommand & fixed leading args
        if let Some(sub) = schema.serve_subcommand
            && i < tokens.len()
            && tokens[i].eq_ignore_ascii_case(sub)
        {
            i += 1;
        }
        if !schema.fixed_leading_args.is_empty()
            && i + schema.fixed_leading_args.len() <= tokens.len()
            && schema
                .fixed_leading_args
                .iter()
                .enumerate()
                .all(|(k, expected)| tokens[i + k] == *expected)
        {
            i += schema.fixed_leading_args.len();
        }
        if schema.positional_model && i < tokens.len() && !tokens[i].starts_with('-') {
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

            if !schema.model_flag.is_empty() && flag == schema.model_flag {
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
            if !schema.ctx_flag.is_empty() && flag == schema.ctx_flag {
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
            if schema.mmproj_flag == Some(flag) {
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
            if schema.mtp_flag == Some(flag) {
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
            if schema.parallel_flag == Some(flag) {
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

            if let Some(opt) = schema.find_option_by_flag(flag) {
                match opt.kind {
                    crate::config::EngineOptionKind::BoolFlag { .. } => {
                        self.single
                            .engine_opts
                            .insert(opt.key.to_string(), "true".to_string());
                        i += 1;
                    }
                    _ => {
                        if let Some((val, step)) = val_opt {
                            self.single.engine_opts.insert(opt.key.to_string(), val);
                            i += step;
                        } else {
                            i += 1;
                        }
                    }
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
        prof.build_schema_args_with_dirs(schema, self.model_dirs(), port_token, &probed)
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