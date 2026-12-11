use super::tokenize::*;
use crate::config::routing::quote_for_swap;
use crate::config::schema::{ModelDirs, ModelProfile};

impl ModelProfile {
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
                            r#"{"reasoning_effort":"max"}"# | "{reasoning_effort:max}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "max".to_string();
                                saw_reasoning_mode = true;
                            }
                            r#"{"reasoning_effort":"xhigh"}"# | "{reasoning_effort:xhigh}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "xhigh".to_string();
                                saw_reasoning_mode = true;
                            }
                            r#"{"reasoning_effort":"high"}"# | "{reasoning_effort:high}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "high".to_string();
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
                            r#"{"reasoning_effort":"minimal"}"# | "{reasoning_effort:minimal}" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = "minimal".to_string();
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
                "--reasoning-effort" => {
                    if let Some((val, step)) = val_opt {
                        let lv = val.trim().to_ascii_lowercase();
                        match lv.as_str() {
                            "minimal" | "low" | "medium" | "high" | "xhigh" | "max" => {
                                self.single.reasoning_family = "effort3".to_string();
                                self.single.reasoning_mode = lv;
                                saw_reasoning_mode = true;
                            }
                            "off" | "none" => {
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

}
