use serde::{Deserialize, Serialize};
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelSpec {
    pub slot_name: String,
    pub model_rel_path: String,
    #[serde(default)]
    pub use_mmproj: bool,
    #[serde(default)]
    pub mmproj_rel_path: String,
    pub use_alias: bool,
    pub alias: String,
    pub ctx_size: u32,
    pub ngl_mode: String,
    pub ngl_layers: i32,
    pub flash_attn: String,
    pub cache_type_k: String,
    pub cache_type_v: String,
    #[serde(default)]
    pub no_kv_offload: bool,
    #[serde(default)]
    pub kv_unified: bool,
    #[serde(default)]
    pub swa_full: bool,
    #[serde(default)]
    pub ctx_checkpoints: u32,
    #[serde(default = "default_cache_ram")]
    pub cache_ram_mib: i32,
    pub batch_size: u32,
    pub ubatch_size: u32,
    pub threads: u32,
    #[serde(default)]
    pub threads_batch: u32,
    pub parallel_slots: u32,
    pub jinja: bool,
    pub fit_mode: String,
    #[serde(default = "default_fit_target")]
    pub fit_target_mib: u32,
    #[serde(default = "default_load_mode")]
    pub load_mode: String,
    #[serde(default)]
    pub disable_cuda_pinned: bool,
    pub moe_enabled: bool,
    #[serde(default)]
    pub all_moe_cpu: bool,
    pub n_cpu_moe: u32,
    #[serde(default)]
    pub moe_cache_mib: u32,
    #[serde(default)]
    pub moe_cache_cpu_share: f32,
    #[serde(default)]
    pub n_cpu_ffn: u32,
    pub reasoning_family: String,
    pub reasoning_mode: String,
    pub reasoning_format: String,
    #[serde(default)]
    pub reasoning_preserve: bool,
    pub mtp_enabled: bool,
    #[serde(default)]
    pub spec_type: String,
    pub mtp_draft_max: u32,
    #[serde(default)]
    pub mtp_draft_p_min: f32,
    #[serde(default)]
    pub use_mtp_draft_model: Option<bool>,
    pub mtp_draft_model_rel: String,
    #[serde(default)]
    pub enable_metrics: bool,
    #[serde(default = "default_verbosity")]
    pub verbosity: i32,
    #[serde(default)]
    pub server_timeout: u32,
    pub use_custom_sampling: bool,
    pub temp: f32,
    pub min_p: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub presence_penalty: f32,
    pub repeat_penalty: f32,
    pub dry_multiplier: f32,
    pub dry_base: f32,
    pub dry_allowed_length: u32,
    pub use_rpc: bool,
    pub rpc_endpoint: String,
    #[serde(default)]
    pub rpc_policy: Option<ProfileRpcPolicy>,
    #[serde(default)]
    pub rpc_fallback_profile_id: String,
    pub extra_args: String,
    #[serde(default)]
    pub engine_opts: std::collections::BTreeMap<String, String>,
}

impl Default for ModelSpec {
    fn default() -> Self {
        Self {
            slot_name: "Model-Slot".to_string(),
            model_rel_path: "Qwen3.5-4B-UD-Q4_K_XL.gguf".to_string(),
            use_mmproj: false,
            mmproj_rel_path: String::new(),
            use_alias: true,
            alias: "local-model".to_string(),
            ctx_size: 32768,
            ngl_mode: "custom".to_string(),
            ngl_layers: 999,
            flash_attn: "on".to_string(),
            cache_type_k: "q8_0".to_string(),
            cache_type_v: "q8_0".to_string(),
            no_kv_offload: false,
            kv_unified: false,
            swa_full: false,
            ctx_checkpoints: 0,
            cache_ram_mib: -1,
            batch_size: 2048,
            ubatch_size: 2048,
            threads: 6,
            threads_batch: 0,
            parallel_slots: 1,
            jinja: true,
            fit_mode: "default".to_string(),
            fit_target_mib: 1024,
            load_mode: "auto".to_string(),
            disable_cuda_pinned: false,
            moe_enabled: false,
            all_moe_cpu: false,
            n_cpu_moe: 40,
            moe_cache_mib: 0,
            moe_cache_cpu_share: 0.0,
            n_cpu_ffn: 0,
            reasoning_family: "binary".to_string(),
            reasoning_mode: "off".to_string(),
            reasoning_format: "deepseek".to_string(),
            reasoning_preserve: false,
            mtp_enabled: false,
            spec_type: String::new(),
            mtp_draft_max: 2,
            mtp_draft_p_min: 0.0,
            use_mtp_draft_model: None,
            mtp_draft_model_rel: String::new(),
            enable_metrics: false,
            verbosity: -1,
            server_timeout: 0,
            use_custom_sampling: false,
            temp: 0.6,
            min_p: 0.0,
            top_p: 0.95,
            top_k: 20,
            presence_penalty: 0.0,
            repeat_penalty: 1.0,
            dry_multiplier: 0.0,
            dry_base: 1.75,
            dry_allowed_length: 2,
            use_rpc: false,
            rpc_endpoint: "127.0.0.1:50052".to_string(),
            rpc_policy: None,
            rpc_fallback_profile_id: String::new(),
            extra_args: String::new(),
            engine_opts: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelProfile {
    pub id: String,
    pub name: String,
    pub role_tag: String,
    pub packed_description: String,
    #[serde(default)]
    pub help_key: String,
    #[serde(default)]
    pub help_variant: String,
    #[serde(default = "default_ttl")]
    pub ttl_seconds: u32,
    #[serde(default)]
    pub check_endpoint: String,
    #[serde(default)]
    pub engine_label: String,
    #[serde(default)]
    pub engine_kind: String, // "llama_cpp" | "custom"
    #[serde(default)]
    pub engine_dir_override: String,
    #[serde(default)]
    pub engine_exe_override: String,
    #[serde(default)]
    pub engine_family_id: String,
    #[serde(default)]
    pub engine_version_id: String,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub use_manual_flags: bool,
    #[serde(default)]
    pub manual_flags: String,
    #[serde(default)]
    pub use_advanced_flags: bool,
    #[serde(default)]
    pub advanced_flags: String,
    pub single: ModelSpec,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self {
            id: "custom-model".to_string(),
            name: "Default Mode".to_string(),
            role_tag: "General Mode".to_string(),
            packed_description: "Custom GGUF profile.".to_string(),
            help_key: String::new(),
            help_variant: String::new(),
            ttl_seconds: 600,
            check_endpoint: String::new(),
            engine_label: String::new(),
            engine_kind: String::new(),
            engine_dir_override: String::new(),
            engine_exe_override: String::new(),
            engine_family_id: String::new(),
            engine_version_id: String::new(),
            host: "127.0.0.1".to_string(),
            port: 8080,
            use_manual_flags: false,
            manual_flags: String::new(),
            use_advanced_flags: false,
            advanced_flags: String::new(),
            single: ModelSpec::default(),
        }
    }
}

impl ModelProfile {
    pub fn effective_engine_kind(&self) -> &str {
        let k = self.engine_kind.trim();
        if k.is_empty() { "llama_cpp" } else { k }
    }

    pub fn effective_engine_dir<'a>(&'a self, global_llama_dir: &'a str) -> &'a str {
        let o = self.engine_dir_override.trim();
        if o.is_empty() { global_llama_dir } else { o }
    }

    pub fn effective_engine_exe(&self) -> &str {
        let o = self.engine_exe_override.trim();
        if !o.is_empty() { o } else { EnginePreset::default_exe_for_kind(self.effective_engine_kind()) }
    }

    pub fn engine_badge_name(&self) -> &str {
        let l = self.engine_label.trim();
        if !l.is_empty() { l } else if self.effective_engine_kind() == "custom" { self.effective_engine_exe() } else { "llama.cpp" }
    }

    pub fn help_engine_tag(&self) -> &'static str {
        let hay = format!(
            "{} {} {}",
            self.engine_label, self.engine_dir_override, self.engine_exe_override
        ).to_ascii_lowercase();
        if hay.contains("rusting") { "rustingstrata" }
        else if hay.contains("turbo") { "turboquant" }
        else { "llama.cpp" }
    }

    pub fn swap_model_id(&self) -> String {
        if self.single.use_alias && !self.single.alias.trim().is_empty() {
            self.single.alias.trim().to_string()
        } else if !self.id.trim().is_empty() {
            self.id.trim().to_string()
        } else {
            slugify(&self.name)
        }
    }

    pub fn should_disable_cuda_pinned(&self) -> bool {
        self.single.disable_cuda_pinned
    }


}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelGroup {
    pub model_title: String,
    pub subtitle: String,
    pub profiles: Vec<ModelProfile>,
}


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelDirs<'a> {
    pub models: &'a str,
    pub mmproj: &'a str,
    pub mtp: &'a str,
}

impl<'a> ModelDirs<'a> {
    pub fn from_models_only(models: &'a str) -> Self {
        Self {
            models,
            mmproj: models,
            mtp: models,
        }
    }

    pub fn effective_mmproj(&self) -> &'a str {
        let d = self.mmproj.trim();
        if d.is_empty() {
            self.models
        } else {
            d
        }
    }

    pub fn effective_mtp(&self) -> &'a str {
        let d = self.mtp.trim();
        if d.is_empty() {
            self.models
        } else {
            d
        }
    }
}

impl ModelSpec {
    pub fn is_mtp_draft_enabled(&self) -> bool {
        self.use_mtp_draft_model
            .unwrap_or_else(|| !self.mtp_draft_model_rel.trim().is_empty())
    }
}


pub fn profile_matches_search(group_title: &str, group_subtitle: &str, prof: &ModelProfile, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    group_title.to_ascii_lowercase().contains(&q)
        || group_subtitle.to_ascii_lowercase().contains(&q)
        || prof.name.to_ascii_lowercase().contains(&q)
        || prof.role_tag.to_ascii_lowercase().contains(&q)
        || prof.single.alias.to_ascii_lowercase().contains(&q)
        || prof.single.model_rel_path.to_ascii_lowercase().contains(&q)
        || prof.engine_badge_name().to_ascii_lowercase().contains(&q)
}

