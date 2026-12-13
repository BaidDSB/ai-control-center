use super::engine_schema::EngineSchema;
use super::schema::{EnginePreset, ModelDirs, ModelProfile, RoutingSet, StackConfig};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct AdaptedLaunchPlan {
    pub exe: PathBuf,
    pub work_dir: PathBuf,
    pub args: Vec<String>,
    pub envs: Vec<(String, String)>,
    pub check_endpoint: Option<&'static str>,
    pub note: Option<String>,
}

pub type LaunchAdapterFn = fn(
    cfg: &StackConfig,
    prof: &ModelProfile,
    schema: &EngineSchema,
    port_token: &str,
    for_swap: bool,
    prepare_files: bool,
) -> Result<Option<AdaptedLaunchPlan>, String>;

static LAUNCH_ADAPTER: OnceLock<Mutex<Option<LaunchAdapterFn>>> = OnceLock::new();

pub fn set_launch_adapter(adapter: Option<LaunchAdapterFn>) {
    let lock = LAUNCH_ADAPTER.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = adapter;
    }
}

pub fn run_launch_adapter(
    cfg: &StackConfig,
    prof: &ModelProfile,
    schema: &EngineSchema,
    port_token: &str,
    for_swap: bool,
    prepare_files: bool,
) -> Result<Option<AdaptedLaunchPlan>, String> {
    let adapter = LAUNCH_ADAPTER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| *g);
    match adapter {
        Some(f) => f(cfg, prof, schema, port_token, for_swap, prepare_files),
        None => Ok(None),
    }
}

impl ModelProfile {
    fn ensure_swap_port_in_args(args: &mut Vec<String>, host: &str) {
        if args.is_empty() || args.iter().any(|a| a.contains("${PORT}")) {
            return;
        }
        let mut patched = false;
        let mut i = 0;
        while i < args.len() {
            let tok = args[i].as_str();
            if matches!(tok, "--port" | "-p") && i + 1 < args.len() {
                args[i + 1] = "${PORT}".to_string();
                patched = true;
                break;
            }
            if let Some(prefix) = ["--port=", "-p="].iter().find(|p| tok.starts_with(*p)) {
                args[i] = format!("{prefix}${{PORT}}");
                patched = true;
                break;
            }
            if matches!(tok, "--addr" | "--listen" | "--bind") && i + 1 < args.len() {
                let h = args[i + 1].rsplit_once(':').map(|(a, _)| a).unwrap_or(host);
                args[i + 1] = format!("{h}:${{PORT}}");
                patched = true;
                break;
            }
            if let Some(prefix) = ["--addr=", "--listen=", "--bind="].iter().find(|p| tok.starts_with(*p)) {
                let val = &tok[prefix.len()..];
                let h = val.rsplit_once(':').map(|(a, _)| a).unwrap_or(host);
                args[i] = format!("{prefix}{h}:${{PORT}}");
                patched = true;
                break;
            }
            i += 1;
        }
        if !patched {
            let h = if host.trim().is_empty() { "127.0.0.1" } else { host.trim() };
            if args.first().map(|s| s.eq_ignore_ascii_case("serve")).unwrap_or(false) {
                args.push("--addr".to_string());
                args.push(format!("{h}:${{PORT}}"));
            } else {
                args.push("--port".to_string());
                args.push("${PORT}".to_string());
            }
        }
    }

    pub fn build_swap_cmd_and_env_with_engines(
        &self,
        models_dir: &str,
        global_llama_dir: &str,
        saved_engines: &[EnginePreset],
    ) -> (String, Vec<String>) {
        self.build_swap_cmd_and_env_with_engines_and_rpc(
            models_dir,
            global_llama_dir,
            saved_engines,
            self.single.legacy_rpc_opt(),
        )
    }

    pub fn build_swap_cmd_and_env_with_engines_and_rpc(
        &self,
        models_dir: &str,
        global_llama_dir: &str,
        saved_engines: &[EnginePreset],
        resolved_rpc: Option<&str>,
    ) -> (String, Vec<String>) {
        self.build_swap_cmd_and_env_with_dirs(
            ModelDirs::from_models_only(models_dir),
            global_llama_dir,
            saved_engines,
            resolved_rpc,
        )
    }

    pub fn build_swap_cmd_and_env_with_dirs(
        &self,
        dirs: ModelDirs<'_>,
        global_llama_dir: &str,
        saved_engines: &[EnginePreset],
        resolved_rpc: Option<&str>,
    ) -> (String, Vec<String>) {
        let exe = Path::new(self.effective_engine_dir(global_llama_dir)).join(self.effective_engine_exe());
        let exe_s = quote_for_swap(&exe.to_string_lossy());
        let mut args = self.build_args_with_dirs(dirs, "${PORT}", resolved_rpc);

        if args.is_empty() && self.effective_engine_kind() == "custom" {
            let lbl = self.engine_label.trim();
            let ex = self.effective_engine_exe();
            if let Some(eng) = saved_engines.iter().find(|e| {
                (!lbl.is_empty() && e.label.eq_ignore_ascii_case(lbl)) || e.exe_name.eq_ignore_ascii_case(ex)
            })
                && !eng.default_args.trim().is_empty() {
                    args = self.expand_custom_template_with_dirs(&eng.default_args, dirs, "${PORT}");
                }
        }
        Self::ensure_swap_port_in_args(&mut args, &self.host);

        let mut env_vars = Vec::new();
        if self.should_disable_cuda_pinned() {
            env_vars.push("GGML_CUDA_NO_PINNED=1".to_string());
        }
        let mut parts = Vec::with_capacity(args.len() + 1);
        parts.push(exe_s);
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--chat-template-kwargs" && i + 1 < args.len() {
                env_vars.push(format!("LLAMA_ARG_CHAT_TEMPLATE_KWARGS={}", args[i + 1]));
                i += 2;
            } else {
                parts.push(quote_for_swap(&args[i]));
                i += 1;
            }
        }
        (parts.join(" "), env_vars)
    }

    pub fn build_swap_cmd_and_env(&self, models_dir: &str, global_llama_dir: &str) -> (String, Vec<String>) {
        let exe = Path::new(self.effective_engine_dir(global_llama_dir)).join(self.effective_engine_exe());
        let exe_s = quote_for_swap(&exe.to_string_lossy());
        let args = self.build_args_with_port(models_dir, "${PORT}");

        let mut env_vars = Vec::new();
        if self.should_disable_cuda_pinned() {
            env_vars.push("GGML_CUDA_NO_PINNED=1".to_string());
        }
        let mut parts = Vec::with_capacity(args.len() + 1);
        parts.push(exe_s);
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--chat-template-kwargs" && i + 1 < args.len() {
                env_vars.push(format!("LLAMA_ARG_CHAT_TEMPLATE_KWARGS={}", args[i + 1]));
                i += 2;
            } else {
                parts.push(quote_for_swap(&args[i]));
                i += 1;
            }
        }
        (parts.join(" "), env_vars)
    }
}

pub(crate) fn quote_for_swap(tok: &str) -> String {
    if tok.contains('"') || tok.contains(' ') {
        format!("\"{}\"", tok.replace('"', "\\\""))
    } else {
        tok.to_string()
    }
}

impl RoutingSet {
    pub fn effective_initial_pid<'a>(&'a self, override_pid: Option<&'a str>) -> Option<&'a str> {
        if let Some(pid) = override_pid
            && self.profile_ids.iter().any(|id| id == pid)
        {
            return Some(pid);
        }
        self.profile_ids.first().map(|s| s.as_str())
    }
}

impl StackConfig {
    pub fn build_routing_set_yaml(&self, set: &RoutingSet) -> String {
        self.build_routing_set_yaml_with_options(set, None, None)
    }

    pub fn build_routing_set_yaml_with_rpc_status(
        &self,
        set: &RoutingSet,
        rpc_reachable: Option<bool>,
    ) -> String {
        self.build_routing_set_yaml_with_options(set, rpc_reachable, None)
    }

    pub fn build_routing_set_yaml_with_options(
        &self,
        set: &RoutingSet,
        rpc_reachable: Option<bool>,
        initial_profile_id: Option<&str>,
    ) -> String {
        let mut models_block = String::new();
        let mut used_names: HashSet<String> = HashSet::new();
        let mut emitted_eff: HashMap<String, String> = HashMap::new();
        let mut pid_to_key: HashMap<String, String> = HashMap::new();
        for pid in &set.profile_ids {
            let Some(prof) = self.find_profile(pid) else { continue; };
            let (eff_prof, resolved_rpc, _used_twin) =
                self.resolve_slot_profile(prof, rpc_reachable);
            if let Some(existing_key) = emitted_eff.get(&eff_prof.id) {
                pid_to_key.insert(prof.id.clone(), existing_key.clone());
                continue;
            }
            let mut key = eff_prof.swap_model_id();
            if used_names.contains(&key) {
                key = eff_prof.id.clone();
            }
            used_names.insert(key.clone());
            emitted_eff.insert(eff_prof.id.clone(), key.clone());
            pid_to_key.insert(prof.id.clone(), key.clone());
            let (cmd, env_vars, schema_default_ep) =
                self.build_swap_cmd_and_env_for_profile(eff_prof, resolved_rpc.as_deref());
            models_block.push_str(&format!("  \"{}\":\n", key));
            let ttl = self.effective_auto_unload_seconds();
            if ttl > 0 {
                models_block.push_str(&format!("    ttl: {}\n", ttl));
            }
            let check_ep = if !eff_prof.check_endpoint.trim().is_empty() {
                eff_prof.check_endpoint.trim()
            } else if !prof.check_endpoint.trim().is_empty() {
                prof.check_endpoint.trim()
            } else {
                schema_default_ep
            };
            if !check_ep.is_empty() {
                let safe_ep = check_ep.replace('"', "\\\"");
                models_block.push_str(&format!("    checkEndpoint: \"{safe_ep}\"\n"));
            }
            if !env_vars.is_empty() {
                models_block.push_str("    env:\n");
                for ev in env_vars {
                    let safe = ev.replace('\'', "''");
                    models_block.push_str(&format!("      - '{safe}'\n"));
                }
            }
            models_block.push_str("    cmd: |\n");
            models_block.push_str(&format!("      {}\n\n", cmd));
        }

        let mut out = String::new();
        out.push_str(&format!("# Auto-generated by AI Control Center v{}\n", env!("CARGO_PKG_VERSION")));
        out.push_str(&format!("# Routing Set: {}\n", set.name));
        out.push_str("healthCheckTimeout: 180\nlogToStdout: \"both\"\n\n");

        if let Some(init_pid) = set.effective_initial_pid(initial_profile_id)
            && let Some(preload_key) = pid_to_key.get(init_pid)
        {
            let safe_key = preload_key.replace('"', "\\\"");
            out.push_str("hooks:\n  on_startup:\n    preload:\n");
            out.push_str(&format!("      - \"{safe_key}\"\n\n"));
        }

        out.push_str("models:\n");
        out.push_str(&models_block);

        // Optional concurrent groups (llama-swap `groups:`)
        let mut emitted_groups = false;
        for grp in &set.concurrent_groups {
            let gname = grp.name.trim();
            if gname.is_empty() {
                continue;
            }
            let mut member_keys: Vec<String> = Vec::new();
            for m in &grp.members {
                let resolved = pid_to_key
                    .get(m)
                    .cloned()
                    .or_else(|| if used_names.contains(m) { Some(m.clone()) } else { None });
                if let Some(k) = resolved
                    && !member_keys.contains(&k) {
                        member_keys.push(k);
                    }
            }
            if member_keys.is_empty() {
                continue;
            }
            if !emitted_groups {
                out.push_str("groups:\n");
                emitted_groups = true;
            }
            let safe_gn = gname.replace('"', "\\\"");
            out.push_str(&format!("  \"{safe_gn}\":\n"));
            out.push_str(&format!("    swap: {}\n", grp.swap));
            out.push_str(&format!("    exclusive: {}\n", grp.exclusive));
            out.push_str(&format!("    persistent: {}\n", grp.persistent));
            out.push_str("    members:\n");
            for mk in member_keys {
                let safe_mk = mk.replace('"', "\\\"");
                out.push_str(&format!("      - \"{safe_mk}\"\n"));
            }
            out.push('\n');
        }

        // Optional remote peers (llama-swap `peers:`)
        let mut emitted_peers = false;
        for peer in &set.peers {
            if !peer.enabled {
                continue;
            }
            let pname = peer.name.trim();
            let proxy = peer.proxy.trim();
            if pname.is_empty() || proxy.is_empty() {
                continue;
            }
            if !emitted_peers {
                out.push_str("peers:\n");
                emitted_peers = true;
            }
            let safe_pn = pname.replace('"', "\\\"");
            let safe_px = proxy.replace('"', "\\\"");
            out.push_str(&format!("  \"{safe_pn}\":\n"));
            out.push_str(&format!("    proxy: \"{safe_px}\"\n"));
            let ak = peer.api_key.trim();
            if !ak.is_empty() {
                let safe_ak = ak.replace('"', "\\\"");
                out.push_str(&format!("    apiKey: \"{safe_ak}\"\n"));
            }
            let models: Vec<&str> = peer
                .models
                .iter()
                .map(|m| m.trim())
                .filter(|m| !m.is_empty())
                .collect();
            if !models.is_empty() {
                out.push_str("    models:\n");
                for m in models {
                    let safe_m = m.replace('"', "\\\"");
                    out.push_str(&format!("      - \"{safe_m}\"\n"));
                }
            }
            out.push('\n');
        }
        out
    }

    pub fn build_routing_set_ini(&self, set: &RoutingSet) -> String {
        self.build_routing_set_ini_with_options(set, None, None)
    }

    pub fn build_routing_set_ini_with_rpc_status(
        &self,
        set: &RoutingSet,
        rpc_reachable: Option<bool>,
    ) -> String {
        self.build_routing_set_ini_with_options(set, rpc_reachable, None)
    }

    pub fn build_routing_set_ini_with_options(
        &self,
        set: &RoutingSet,
        rpc_reachable: Option<bool>,
        initial_profile_id: Option<&str>,
    ) -> String {
        let mut out = String::from("[*]\nflash-attn = on\nthreads = 6\nparallel = 1\njinja = true\n\n");
        let mut ordered_pids: Vec<&str> = Vec::with_capacity(set.profile_ids.len());
        if let Some(init_pid) = set.effective_initial_pid(initial_profile_id) {
            ordered_pids.push(init_pid);
        }
        for pid in &set.profile_ids {
            if !ordered_pids.contains(&pid.as_str()) {
                ordered_pids.push(pid.as_str());
            }
        }
        let mut emitted_eff_ids: HashSet<String> = HashSet::new();
        for pid in ordered_pids {
            if let Some(prof) = self.find_profile(pid) {
                let (eff_prof, resolved_rpc, _used_twin) =
                    self.resolve_slot_profile(prof, rpc_reachable);
                if !emitted_eff_ids.insert(eff_prof.id.clone()) {
                    continue;
                }
                if eff_prof.effective_engine_kind() != "custom" {
                    let sec_name = eff_prof.swap_model_id();
                    if (eff_prof.use_manual_flags && !eff_prof.manual_flags.trim().is_empty())
                        || eff_prof.use_advanced_flags
                    {
                        out.push_str(&format!("[{sec_name}]\n"));
                        let toks = eff_prof.build_args_with_dirs(
                            self.model_dirs(),
                            "8080",
                            resolved_rpc.as_deref(),
                        );
                        let mut i = 0;
                        while i < toks.len() {
                            let flag = toks[i].as_str();
                            if flag == "--host" || flag == "--port" || flag == "--alias" {
                                i += 2;
                                continue;
                            }
                            if flag == "-m" && i + 1 < toks.len() {
                                out.push_str(&format!("model = {}\n", toks[i + 1]));
                                i += 2;
                            } else if flag.starts_with('-') {
                                let k = flag.trim_start_matches('-');
                                if i + 1 < toks.len() && !toks[i + 1].starts_with('-') {
                                    out.push_str(&format!("{k} = {}\n", toks[i + 1]));
                                    i += 2;
                                } else {
                                    out.push_str(&format!("{k} = true\n"));
                                    i += 1;
                                }
                            } else {
                                i += 1;
                            }
                        }
                        out.push('\n');
                    } else {
                        let sec = eff_prof.single.build_ini_section_with_dirs(
                            self.model_dirs(),
                            &eff_prof.id,
                            resolved_rpc.as_deref(),
                        );
                        out.push_str(&sec);
                        out.push_str("\n\n");
                    }
                }
            }
        }
        out
    }
}

impl StackConfig {
    pub fn build_swap_cmd_and_env_for_profile(
        &self,
        prof: &ModelProfile,
        resolved_rpc: Option<&str>,
    ) -> (String, Vec<String>, &'static str) {
        let (schema, probed) = self.resolve_profile_engine_schema_and_probe(prof);
        let extra_env = self.resolve_profile_env_vars(prof);

        if let Ok(Some(plan)) = run_launch_adapter(self, prof, schema, "${PORT}", true, false) {
            let mut env_vars: Vec<String> = plan
                .envs
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            for (k, v) in extra_env {
                let prefix = format!("{k}=");
                if !env_vars.iter().any(|e| e.starts_with(&prefix)) {
                    env_vars.push(format!("{k}={v}"));
                }
            }
            if prof.should_disable_cuda_pinned() {
                env_vars.push("GGML_CUDA_NO_PINNED=1".to_string());
            }
            let mut parts = Vec::with_capacity(plan.args.len() + 1);
            parts.push(quote_for_swap(&plan.exe.to_string_lossy()));
            for a in plan.args {
                parts.push(quote_for_swap(&a));
            }
            let default_ep = plan.check_endpoint.unwrap_or("");
            return (parts.join(" "), env_vars, default_ep);
        }

        if schema.uses_llama_cpp_inspector || schema.schema_id == "generic_custom" {
            let (cmd, mut env_vars) = prof.build_swap_cmd_and_env_with_dirs(
                self.model_dirs(),
                &self.llama_dir,
                &self.saved_engines,
                resolved_rpc,
            );
            for (k, v) in extra_env {
                env_vars.push(format!("{k}={v}"));
            }
            return (cmd, env_vars, "");
        }

        let exe = Path::new(prof.effective_engine_dir(&self.llama_dir))
            .join(prof.effective_engine_exe());
        let exe_s = quote_for_swap(&exe.to_string_lossy());
        let mut args = if prof.use_manual_flags && !prof.manual_flags.trim().is_empty() {
            prof.expand_custom_template_with_dirs(&prof.manual_flags, self.model_dirs(), "${PORT}")
        } else {
            prof.build_schema_args_with_rpc(schema, self.model_dirs(), "${PORT}", resolved_rpc, &probed)
        };
        ModelProfile::ensure_swap_port_in_args(&mut args, &prof.host);

        let mut env_vars: Vec<String> = extra_env
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        if prof.should_disable_cuda_pinned() {
            env_vars.push("GGML_CUDA_NO_PINNED=1".to_string());
        }
        let mut parts = Vec::with_capacity(args.len() + 1);
        parts.push(exe_s);
        for a in args {
            parts.push(quote_for_swap(&a));
        }
        let default_ep = if schema.default_check_endpoint == "/health" {
            ""
        } else {
            schema.default_check_endpoint
        };
        (parts.join(" "), env_vars, default_ep)
    }
}

#[cfg(test)]
mod auto_unload_tests {
    use super::*;

    #[test]
    fn global_auto_unload_defaults_to_ten_minutes_and_controls_swap_ttl() {
        let mut cfg = StackConfig::default();
        assert!(cfg.auto_unload_enabled);
        assert_eq!(cfg.auto_unload_seconds, 600);
        assert_eq!(cfg.effective_auto_unload_seconds(), 600);

        // Legacy profile with 5-minute TTL still obeys global 10:00 timer
        cfg.groups[0].profiles[0].ttl_seconds = 300;
        let set = cfg.routing_sets[0].clone();
        let yaml_default = cfg.build_routing_set_yaml(&set);
        assert!(yaml_default.contains("    ttl: 600\n"));

        // Exact MM:SS update (7m 35s = 455s)
        cfg.auto_unload_seconds = 455;
        let yaml_custom = cfg.build_routing_set_yaml(&set);
        assert!(yaml_custom.contains("    ttl: 455\n"));

        // Disabled omits ttl completely
        cfg.auto_unload_enabled = false;
        assert_eq!(cfg.effective_auto_unload_seconds(), 0);
        let yaml_off = cfg.build_routing_set_yaml(&set);
        assert!(!yaml_off.contains("    ttl:"));
    }
}