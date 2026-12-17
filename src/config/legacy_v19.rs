//! MODULE: src/config/legacy_v19.rs
//! OWNS: Non-destructive v1.9 (`control_center_config_v3.toml`) to v2.0 (`config.toml`) migration.
//! DEPENDS_ON: config::{app_config, engine, legacy_v19_models, model, node, routing, ui_prefs}, platform, toml
//! INVARIANTS: Never mutates or deletes `control_center_config_v3.toml`; zero personal paths or IPs.
//! TESTS: tests/config_tests.rs

use super::app_config::AppConfig;
use super::engine::RpcBackendKind;
use super::legacy_v19_models::{convert_v19_engines, convert_v19_groups};
use super::model::ProfileRpcPolicy;
use super::node::{CompanionService, NodeRole, QuickScript, RpcFallbackPolicy};
use super::routing::{RoutingMode, RoutingSet, SwapGroup, SwapPeer};
use super::ui_prefs::{ThemeMode, UiStyle};
use crate::platform::default_exe_name;
use std::collections::BTreeMap;
use std::path::Path;
use toml::Value;

pub const LEGACY_V19_FILENAME: &str = "control_center_config_v3.toml";

pub(super) fn get_str<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

pub(super) fn get_bool(v: &Value, key: &str, default_val: bool) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(default_val)
}

pub(super) fn get_i64(v: &Value, key: &str, default_val: i64) -> i64 {
    v.get(key).and_then(Value::as_integer).unwrap_or(default_val)
}

pub(super) fn get_f64(v: &Value, key: &str, default_val: f64) -> f64 {
    v.get(key)
        .and_then(|x| x.as_float().or_else(|| x.as_integer().map(|i| i as f64)))
        .unwrap_or(default_val)
}

pub(super) fn get_rgb(v: &Value, key: &str) -> Option<[u8; 3]> {
    let arr = v.get(key)?.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    Some([
        arr[0].as_integer()?.clamp(0, 255) as u8,
        arr[1].as_integer()?.clamp(0, 255) as u8,
        arr[2].as_integer()?.clamp(0, 255) as u8,
    ])
}

pub(super) fn get_string_vec(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).map(ToOwned::to_owned).collect())
        .unwrap_or_default()
}

pub(super) fn get_string_map(v: &Value, key: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(tbl) = v.get(key).and_then(Value::as_table) {
        for (k, val) in tbl {
            if let Some(s) = val.as_str() {
                out.insert(k.clone(), s.to_string());
            } else if let Some(b) = val.as_bool() {
                out.insert(k.clone(), b.to_string());
            } else if let Some(i) = val.as_integer() {
                out.insert(k.clone(), i.to_string());
            } else if let Some(f) = val.as_float() {
                out.insert(k.clone(), format_num(f));
            }
        }
    }
    out
}

pub(super) fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub(super) fn parse_profile_rpc_policy(raw: &str) -> Option<ProfileRpcPolicy> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(ProfileRpcPolicy::Auto),
        "strict" => Some(ProfileRpcPolicy::Strict),
        "paired" | "pairedfallback" | "paired_fallback" => Some(ProfileRpcPolicy::PairedFallback),
        _ => None,
    }
}

fn parse_theme_mode(raw: &str) -> ThemeMode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "grey" | "dark_grey" | "darkgrey" => ThemeMode::DarkGrey,
        "light" | "warm_light" | "warmlight" => ThemeMode::WarmLight,
        _ => ThemeMode::OledBlack,
    }
}

fn parse_node_role(raw: &str) -> NodeRole {
    match raw.trim().to_ascii_lowercase().as_str() {
        "primary" => NodeRole::Primary,
        "secondary" => NodeRole::Secondary,
        _ => NodeRole::Standalone,
    }
}

fn parse_rpc_fallback(raw: &str) -> RpcFallbackPolicy {
    if raw.trim().eq_ignore_ascii_case("strict") { RpcFallbackPolicy::Strict } else { RpcFallbackPolicy::Auto }
}

fn parse_rpc_backend(raw: &str) -> RpcBackendKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ikllama" | "ik_llama" => RpcBackendKind::IkLlama,
        _ => RpcBackendKind::LlamaCpp,
    }
}

/// Converts a raw v1.9 `control_center_config_v3.toml` document into a v2.0 `AppConfig`.
pub fn convert_v19_toml_str(raw: &str) -> Result<AppConfig, String> {
    let root: Value = toml::from_str(raw).map_err(|e| format!("Failed parsing v1.9 TOML: {e}"))?;
    let mut cfg = AppConfig::default();

    // UI preferences
    cfg.ui.app_title = get_str(&root, "app_title").to_string();
    cfg.ui.ui_style = UiStyle::Classic19;
    cfg.ui.theme_mode = parse_theme_mode(get_str(&root, "theme_mode"));
    cfg.ui.theme_user_selected = get_bool(&root, "theme_user_override", false);
    let legacy_acc = get_rgb(&root, "accent_rgb");
    if let Some(rgb) = get_rgb(&root, "accent_oled_rgb").or(legacy_acc) { cfg.ui.accent_oled_rgb = rgb; }
    if let Some(rgb) = get_rgb(&root, "accent_grey_rgb").or(legacy_acc) { cfg.ui.accent_grey_rgb = rgb; }
    if let Some(rgb) = get_rgb(&root, "accent_light_rgb").or(legacy_acc) { cfg.ui.accent_light_rgb = rgb; }
    cfg.ui.show_vram_sparkline = get_bool(&root, "show_vram_sparkline", false);
    cfg.ui.use_external_consoles = get_bool(&root, "use_external_cmd_windows", false);
    cfg.ui.minimize_to_tray = get_bool(&root, "minimize_to_tray", false);
    cfg.ui.auto_unload_enabled = get_bool(&root, "auto_unload_enabled", true);
    cfg.ui.auto_unload_seconds = get_i64(&root, "auto_unload_seconds", 600).clamp(0, 86_400) as u32;

    // Paths
    cfg.paths.models_dir = get_str(&root, "models_dir").to_string();
    cfg.paths.mmproj_dir = get_str(&root, "mmproj_dir").to_string();
    cfg.paths.mtp_dir = get_str(&root, "mtp_dir").to_string();
    let llama_dir = get_str(&root, "llama_dir");
    if !llama_dir.trim().is_empty() {
        cfg.paths.engines_dir = Path::new(llama_dir)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| llama_dir.to_string());
    }
    cfg.paths.llama_swap_exe = get_str(&root, "llama_swap_exe").to_string();
    for (src_k, dst) in [
        ("llama_swap_yaml_path", &mut cfg.paths.llama_swap_yaml),
        ("router_ini_path", &mut cfg.paths.router_ini),
        ("help_md_path", &mut cfg.paths.help_md),
    ] {
        let s = get_str(&root, src_k);
        if !s.is_empty() { *dst = s.to_string(); }
    }
    cfg.paths.opencode_config = get_str(&root, "opencode_config_path").to_string();
    cfg.paths.favicon = get_str(&root, "favicon_path").to_string();

    // Frontend & Network
    let fe_name = get_str(&root, "frontend_name");
    if !fe_name.is_empty() { cfg.frontend.name = fe_name.to_string(); }
    let owu_dir = get_str(&root, "owu_scripts_dir");
    let fe_exe = get_str(&root, "frontend_exe");
    let owu_port = get_i64(&root, "owu_port", 3000).clamp(1, 65535) as u16;
    cfg.frontend.port = owu_port;
    cfg.frontend.work_dir = owu_dir.to_string();
    cfg.frontend.exe = if !fe_exe.trim().is_empty() {
        fe_exe.to_string()
    } else if !owu_dir.trim().is_empty() {
        Path::new(owu_dir).join(default_exe_name("open-webui")).to_string_lossy().to_string()
    } else {
        String::new()
    };
    let fe_args = get_str(&root, "frontend_args");
    cfg.frontend.args = if !fe_args.trim().is_empty() { fe_args.to_string() } else { format!("serve --port {owu_port}") };
    let fe_url = get_str(&root, "frontend_url");
    if !fe_url.is_empty() { cfg.frontend.url = fe_url.to_string(); }

    let sh = get_str(&root, "server_host");
    if !sh.is_empty() { cfg.network.server_host = sh.to_string(); }
    cfg.network.server_port = get_i64(&root, "server_port", 8080).clamp(1, 65535) as u16;

    // Secondary / LAN Node
    if let Some(sec) = root.get("secondary_node") {
        cfg.secondary.enabled = get_bool(sec, "enabled", false);
        cfg.secondary.role = parse_node_role(get_str(sec, "role"));
        let lbl = get_str(sec, "label");
        if !lbl.is_empty() { cfg.secondary.label = lbl.to_string(); }
        cfg.secondary.host = get_str(sec, "host").to_string();
        cfg.secondary.control_port = get_i64(sec, "control_port", 11450).clamp(1, 65535) as u16;
        cfg.secondary.rpc_port = get_i64(sec, "rpc_port", 50052).clamp(1, 65535) as u16;
        cfg.secondary.peer_port = get_i64(sec, "peer_port", 8080).clamp(1, 65535) as u16;
        cfg.secondary.auth_token = get_str(sec, "node_auth_token").to_string();
        let bind_ip = get_str(sec, "bind_ip");
        if !bind_ip.is_empty() { cfg.secondary.bind_ip = bind_ip.to_string(); }
        cfg.secondary.allowed_primary_ip = get_str(sec, "allowed_primary_ip").to_string();
        cfg.secondary.llama_rpc_exe = get_str(sec, "rpc_server_exe").to_string();
        cfg.secondary.ik_rpc_exe = get_str(sec, "ik_rpc_server_exe").to_string();
        cfg.secondary.active_rpc_backend = parse_rpc_backend(get_str(sec, "active_rpc_backend"));
        cfg.secondary.rpc_enable_cache = get_bool(sec, "rpc_enable_cache", true);
        cfg.secondary.rpc_fallback = parse_rpc_fallback(get_str(sec, "rpc_fallback"));
        cfg.secondary.pre_rpc_cleanup_enabled = get_bool(sec, "pre_rpc_cleanup_enabled", false);
        cfg.secondary.pre_rpc_close_processes = get_string_vec(sec, "pre_rpc_close_processes");
    }

    // Plus companions, quick scripts, mcpo
    cfg.plus.enable_mcpo = get_bool(&root, "enable_mcpo_toggle", false);
    cfg.plus.mcpo_port = get_i64(&root, "mcpo_port", 8000).clamp(1, 65535) as u16;
    cfg.plus.mcpo_url = get_str(&root, "mcpo_url").to_string();
    if let Some(arr) = root.get("companion_services").and_then(Value::as_array) {
        cfg.plus.companion_services = arr.iter().map(|c| CompanionService {
            name: get_str(c, "name").to_string(),
            start_cmd: get_str(c, "start_cmd").to_string(),
            stop_cmd: get_str(c, "stop_cmd").to_string(),
            check_port: get_i64(c, "check_port", 0).clamp(0, 65535) as u16,
            check_process: get_str(c, "check_process").to_string(),
            url: get_str(c, "url").to_string(),
            enabled: get_bool(c, "enabled", true),
        }).collect();
    }
    if let Some(arr) = root.get("quick_scripts").and_then(Value::as_array) {
        cfg.plus.quick_scripts = arr.iter().map(|q| QuickScript {
            label: get_str(q, "label").to_string(),
            path: get_str(q, "path").to_string(),
        }).collect();
    }

    // Engines, Groups & Routing Sets
    cfg.engines = convert_v19_engines(&root);
    let groups = convert_v19_groups(&root, &cfg.engines);
    if !groups.is_empty() { cfg.groups = groups; }

    if let Some(sets_arr) = root.get("routing_sets").and_then(Value::as_array) {
        let sets: Vec<RoutingSet> = sets_arr.iter().map(|s| {
            let mode = match get_str(s, "mode").trim().to_ascii_lowercase().as_str() {
                "llama_ini" | "router_ini" => RoutingMode::LlamaIni,
                _ => RoutingMode::LlamaSwap,
            };
            let peers = s.get("peers").and_then(Value::as_array).map(|arr| {
                arr.iter().map(|p| SwapPeer {
                    enabled: get_bool(p, "enabled", true),
                    name: get_str(p, "name").to_string(),
                    proxy: get_str(p, "proxy").to_string(),
                    api_key: get_str(p, "api_key").to_string(),
                    models: get_string_vec(p, "models"),
                }).collect()
            }).unwrap_or_default();
            let concurrent_groups = s.get("concurrent_groups").and_then(Value::as_array).map(|arr| {
                arr.iter().map(|cg| SwapGroup {
                    name: get_str(cg, "name").to_string(),
                    swap: get_bool(cg, "swap", false),
                    exclusive: get_bool(cg, "exclusive", false),
                    persistent: get_bool(cg, "persistent", false),
                    members: get_string_vec(cg, "members"),
                }).collect()
            }).unwrap_or_default();
            RoutingSet {
                id: get_str(s, "id").to_string(),
                name: get_str(s, "name").to_string(),
                description: get_str(s, "description").to_string(),
                mode,
                no_models_autoload: get_bool(s, "no_models_autoload", false),
                profile_ids: get_string_vec(s, "profile_ids"),
                peers,
                concurrent_groups,
            }
        }).collect();
        if !sets.is_empty() { cfg.routing_sets = sets; }
    }

    cfg.selected_set_idx = get_i64(&root, "selected_set_idx", 0).max(0) as usize;
    cfg.selected_group_idx = get_i64(&root, "selected_group_idx", 0).max(0) as usize;
    cfg.selected_profile_idx = get_i64(&root, "selected_profile_idx", 0).max(0) as usize;
    cfg.clamp_selections();
    Ok(cfg)
}