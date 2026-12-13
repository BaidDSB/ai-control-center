use crate::config::help::guess_help_key;
use serde::Deserialize;
use super::*;
use std::fs;

impl StackConfig {
    pub fn load() -> Self {
        Self::load_with_hooks(None, None, None)
    }

    pub fn load_with_hooks(
        default_fn: Option<fn() -> StackConfig>,
        migrator_fn: Option<LegacyMigratorFn>,
        post_load_fn: Option<fn(&mut StackConfig)>,
    ) -> Self {
        let v3_path = Self::config_path();
        let mut preserved_theme: Option<(ThemeMode, [u8; 3])> = None;

        if let Ok(raw) = fs::read_to_string(&v3_path) {
            if let Ok(mut cfg) = toml::from_str::<StackConfig>(&raw) {
                if !cfg.groups.is_empty() {
                    if cfg.selected_group_idx >= cfg.groups.len() { cfg.selected_group_idx = 0; }
                    let plen = cfg.groups[cfg.selected_group_idx].profiles.len();
                    if plen > 0 && cfg.selected_profile_idx >= plen { cfg.selected_profile_idx = 0; }
                    if !cfg.routing_sets.is_empty() && cfg.selected_set_idx >= cfg.routing_sets.len() {
                        cfg.selected_set_idx = 0;
                    }
                    if !cfg.theme_user_override && cfg.theme_mode == ThemeMode::Grey {
                        cfg.theme_user_override = true;
                    }
                    cfg.migrate_legacy_rpc_to_secondary_node();
                    if let Some(post) = post_load_fn { post(&mut cfg); }
                    cfg.ensure_engine_families_migrated();
                    return cfg;
                }
            } else {
                if let Ok(flat_meta) = toml::from_str::<FlatThemeHint>(&raw) {
                    preserved_theme = Some((flat_meta.theme_mode, flat_meta.accent_rgb));
                }
                let bak = Self::exe_dir().join("control_center_config_v3.flat.bak.toml");
                if !bak.exists() { let _ = fs::copy(&v3_path, &bak); }
            }
        }

        let v2_path = Self::exe_dir().join(LEGACY_V2_CFG);
        if let Ok(raw) = fs::read_to_string(&v2_path) {
            let res = match migrator_fn {
                Some(f) => f(&raw),
                None => migrate_from_v2(&raw),
            };
            if let Ok(mut migrated) = res {
                if let Some((tm, acc)) = preserved_theme {
                    migrated.theme_mode = tm;
                    migrated.accent_rgb = acc;
                }
                migrated.migrate_legacy_rpc_to_secondary_node();
                if let Some(post) = post_load_fn { post(&mut migrated); }
                migrated.ensure_engine_families_migrated();
                let _ = migrated.save();
                return migrated;
            }
        }

        let mut def = match default_fn {
            Some(f) => f(),
            None => Self::default(),
        };
        if let Some((tm, acc)) = preserved_theme {
            def.theme_mode = tm;
            def.accent_rgb = acc;
        }
        if let Some(post) = post_load_fn { post(&mut def); }
        def.ensure_engine_families_migrated();
        let _ = def.save();
        def
    }

    pub fn save(&self) -> Result<(), String> {
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(Self::config_path(), raw).map_err(|e| e.to_string())
    }
}


impl Default for StackConfig {
    fn default() -> Self {
        let llama_exe = crate::platform::default_exe_name("llama-server");
        let swap_exe = crate::platform::default_exe_name("llama-swap");

        let starter_profile = ModelProfile {
            id: "starter-model".to_string(),
            name: "Default Profile".to_string(),
            role_tag: "Starter Profile".to_string(),
            packed_description: "Enable Edit Mode to pick a GGUF file, configure engines, and add more profiles.".to_string(),
            engine_label: "llama.cpp".to_string(),
            engine_kind: "llama_cpp".to_string(),
            engine_dir_override: String::new(),
            engine_exe_override: llama_exe.clone(),
            ..ModelProfile::default()
        };

        let groups = vec![ModelGroup {
            model_title: "My First Model".to_string(),
            subtitle: "Starter Model Family (click Edit Mode to customize)".to_string(),
            profiles: vec![starter_profile],
        }];

        Self {
            app_title: "AI Control Center".to_string(),
            theme_mode: ThemeMode::OledBlack,
            theme_user_override: false,
            accent_rgb: default_accent(),
            accent_oled_rgb: None,
            accent_grey_rgb: None,
            accent_light_rgb: None,
            show_vram_sparkline: false,
            llama_dir: String::new(),
            llama_swap_exe: swap_exe,
            llama_swap_yaml_path: "llama-swap.yaml".to_string(),
            help_md_path: "help.md".to_string(),
            saved_engines: vec![EnginePreset {
                label: "llama.cpp".to_string(),
                engine_kind: "llama_cpp".to_string(),
                dir_path: String::new(),
                exe_name: llama_exe.clone(),
                color_rgb: Some([59, 130, 246]),
                default_args: String::new(),
            }],
            engine_families: vec![EngineFamily::default_llama_cpp(&llama_exe)],
            models_dir: String::new(),
            mmproj_dir: String::new(),
            mtp_dir: String::new(),
            opencode_config_path: String::new(),
            owu_scripts_dir: String::new(),
            update_owu_bat: String::new(),
            update_python_bat: String::new(),
            favicon_path: String::new(),
            router_ini_path: "models.ini".to_string(),
            server_host: "127.0.0.1".to_string(),
            server_port: 8080,
            owu_port: 3000,
            frontend_name: String::new(),
            frontend_exe: String::new(),
            frontend_args: String::new(),
            frontend_url: "http://127.0.0.1:{port}".to_string(),
            companion_services: Vec::new(),
            quick_scripts: Vec::new(),
            enable_mcpo_toggle: false,
            mcpo_port: 8000,
            mcpo_url: String::new(),
            use_external_cmd_windows: false,
            minimize_to_tray: false,
            auto_unload_enabled: default_auto_unload_enabled(),
            auto_unload_seconds: default_ttl(),
            selected_set_idx: 0,
            selected_group_idx: 0,
            selected_profile_idx: 0,
            secondary_node: SecondaryNodeConfig::default(),
            routing_sets: vec![RoutingSet {
                id: "default-set".to_string(),
                name: "Default Set".to_string(),
                description: "Starter Routing Set.".to_string(),
                mode: "llama_swap".to_string(),
                no_models_autoload: false,
                profile_ids: vec!["starter-model".to_string()],
                peers: Vec::new(),
                concurrent_groups: Vec::new(),
            }],
            groups,
        }
    }
}

impl StackConfig {
    /// Resolves active theme: follows OS (Light -> Warm Matte Light, Dark -> OLED Black)
    /// until the user explicitly chooses a fixed theme once (`theme_user_override = true`).
    pub fn effective_theme_mode(&self, system_prefers_light: bool) -> ThemeMode {
        if self.theme_user_override {
            self.theme_mode
        } else if system_prefers_light {
            ThemeMode::Light
        } else {
            ThemeMode::OledBlack
        }
    }
}

#[cfg(test)]
mod theme_override_tests {
    use super::*;

    #[test]
    fn effective_theme_follows_system_until_overridden() {
        let mut cfg = StackConfig::default();
        assert!(!cfg.theme_user_override);
        assert_eq!(cfg.effective_theme_mode(true), ThemeMode::Light);
        assert_eq!(cfg.effective_theme_mode(false), ThemeMode::OledBlack);

        cfg.theme_user_override = true;
        cfg.theme_mode = ThemeMode::Grey;
        assert_eq!(cfg.effective_theme_mode(true), ThemeMode::Grey);
        assert_eq!(cfg.effective_theme_mode(false), ThemeMode::Grey);

        cfg.theme_mode = ThemeMode::OledBlack;
        assert_eq!(cfg.effective_theme_mode(true), ThemeMode::OledBlack);
    }
}

#[derive(Deserialize)]
struct FlatThemeHint {
    #[serde(default)]
    theme_mode: ThemeMode,
    #[serde(default = "default_accent")]
    accent_rgb: [u8; 3],
}

#[derive(Deserialize, Default)]
struct LegacyV2Profile {
    #[serde(default)] name: String,
    #[serde(default)] role_tag: String,
    #[serde(default)] packed_description: String,
    #[serde(default)] is_router_mode: bool,
    #[serde(default)] engine_label: String,
    #[serde(default)] engine_kind: String,
    #[serde(default)] engine_dir_override: String,
    #[serde(default)] engine_exe_override: String,
    #[serde(default = "default_host")] host: String,
    #[serde(default = "default_port")] port: u16,
    #[serde(default)] single: ModelSpec,
}

#[derive(Deserialize, Default)]
struct LegacyV2Group {
    #[serde(default)] model_title: String,
    #[serde(default)] subtitle: String,
    #[serde(default)] profiles: Vec<LegacyV2Profile>,
}

#[derive(Deserialize, Default)]
struct LegacyV2Config {
    #[serde(default)] app_title: String,
    #[serde(default)] llama_dir: String,
    #[serde(default)] saved_engines: Vec<EnginePreset>,
    #[serde(default)] models_dir: String,
    #[serde(default)] owu_scripts_dir: String,
    #[serde(default)] update_owu_bat: String,
    #[serde(default)] update_python_bat: String,
    #[serde(default)] favicon_path: String,
    #[serde(default)] router_ini_path: String,
    #[serde(default)] owu_port: u16,
    #[serde(default)] enable_mcpo_toggle: bool,
    #[serde(default)] mcpo_port: u16,
    #[serde(default)] mcpo_url: String,
    #[serde(default)] use_external_cmd_windows: bool,
    #[serde(default)] groups: Vec<LegacyV2Group>,
}

fn migrate_from_v2(raw: &str) -> Result<StackConfig, String> {
    let old: LegacyV2Config = toml::from_str(raw).map_err(|e| e.to_string())?;
    if old.groups.is_empty() {
        return Err("Empty v2 config".to_string());
    }
    let mut cfg = StackConfig::default();
    if !old.app_title.is_empty() { cfg.app_title = old.app_title; }
    if !old.llama_dir.is_empty() { cfg.llama_dir = migrate_engine_path(&old.llama_dir); }
    if !old.models_dir.is_empty() { cfg.models_dir = old.models_dir; }
    if !old.owu_scripts_dir.is_empty() { cfg.owu_scripts_dir = old.owu_scripts_dir; }
    if !old.update_owu_bat.is_empty() { cfg.update_owu_bat = old.update_owu_bat; }
    if !old.update_python_bat.is_empty() { cfg.update_python_bat = old.update_python_bat; }
    if !old.favicon_path.is_empty() { cfg.favicon_path = old.favicon_path; }
    if !old.router_ini_path.is_empty() { cfg.router_ini_path = old.router_ini_path; }
    if old.owu_port > 0 { cfg.owu_port = old.owu_port; }
    cfg.enable_mcpo_toggle = old.enable_mcpo_toggle;
    if old.mcpo_port > 0 { cfg.mcpo_port = old.mcpo_port; }
    if !old.mcpo_url.is_empty() { cfg.mcpo_url = old.mcpo_url; }
    cfg.use_external_cmd_windows = old.use_external_cmd_windows;

    if !old.saved_engines.is_empty() {
        cfg.saved_engines = old
            .saved_engines
            .into_iter()
            .map(|mut e| {
                e.dir_path = migrate_engine_path(&e.dir_path);
                e
            })
            .collect();
    }

    let mut migrated_groups = Vec::new();
    let mut seen_ids = HashSet::new();

    for g in old.groups {
        let mut sub_profiles = Vec::new();
        for p in &g.profiles {
            if p.is_router_mode { continue; }
            let full_label = format!("{} {}", g.model_title, p.name);
            let mut base_id = slugify(&full_label);
            if base_id.is_empty() { base_id = format!("profile-{}", seen_ids.len() + 1); }
            let mut id = base_id.clone();
            let mut n = 2;
            while seen_ids.contains(&id) {
                id = format!("{base_id}-{n}");
                n += 1;
            }
            seen_ids.insert(id.clone());
            let help_key = guess_help_key(&full_label, &p.single.model_rel_path);

            sub_profiles.push(ModelProfile {
                id,
                name: p.name.clone(),
                role_tag: p.role_tag.clone(),
                packed_description: p.packed_description.clone(),
                help_key,
                help_variant: String::new(),
                ttl_seconds: 600,
                check_endpoint: String::new(),
                engine_label: p.engine_label.clone(),
                engine_kind: p.engine_kind.clone(),
                engine_dir_override: migrate_engine_path(&p.engine_dir_override),
                engine_exe_override: p.engine_exe_override.clone(),
                engine_family_id: String::new(),
                engine_version_id: String::new(),
                host: p.host.clone(),
                port: p.port,
                use_manual_flags: false,
                manual_flags: String::new(),
                use_advanced_flags: false,
                advanced_flags: String::new(),
                single: p.single.clone(),
            });
        }

        if !sub_profiles.is_empty() {
            migrated_groups.push(ModelGroup {
                model_title: g.model_title,
                subtitle: g.subtitle,
                profiles: sub_profiles,
            });
        }
    }

    if !migrated_groups.is_empty() {
        cfg.groups = migrated_groups;
    }
    Ok(cfg)
}

pub type LegacyMigratorFn = fn(&str) -> Result<StackConfig, String>;

impl StackConfig {
    pub fn accent_for_theme(&self, mode: ThemeMode) -> [u8; 3] {
        let saved = match mode {
            ThemeMode::OledBlack => self.accent_oled_rgb,
            ThemeMode::Grey => self.accent_grey_rgb,
            ThemeMode::Light => self.accent_light_rgb,
        };
        saved.unwrap_or(self.accent_rgb)
    }

    pub fn set_accent_for_theme(&mut self, mode: ThemeMode, rgb: [u8; 3]) {
        match mode {
            ThemeMode::OledBlack => self.accent_oled_rgb = Some(rgb),
            ThemeMode::Grey => self.accent_grey_rgb = Some(rgb),
            ThemeMode::Light => self.accent_light_rgb = Some(rgb),
        }
    }
}

#[cfg(test)]
mod per_theme_accent_tests {
    use super::*;

    #[test]
    fn each_theme_persists_its_own_accent_color() {
        let mut cfg = StackConfig::default();
        cfg.set_accent_for_theme(ThemeMode::OledBlack, [139, 92, 246]);
        cfg.set_accent_for_theme(ThemeMode::Light, [16, 185, 129]);
        cfg.set_accent_for_theme(ThemeMode::Grey, [245, 158, 11]);

        assert_eq!(cfg.accent_for_theme(ThemeMode::OledBlack), [139, 92, 246]);
        assert_eq!(cfg.accent_for_theme(ThemeMode::Light), [16, 185, 129]);
        assert_eq!(cfg.accent_for_theme(ThemeMode::Grey), [245, 158, 11]);
    }
}
