use serde::{Deserialize, Serialize};
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EnginePreset {
    pub label: String,
    pub engine_kind: String, // "llama_cpp" | "custom"
    pub dir_path: String,
    #[serde(default = "default_llama_exe")]
    pub exe_name: String,
    #[serde(default)]
    pub color_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub default_args: String,
}

impl EnginePreset {
    pub fn default_exe_for_kind(_kind: &str) -> &'static str {
        #[cfg(windows)]
        {
            "llama-server.exe"
        }
        #[cfg(not(windows))]
        {
            "llama-server"
        }
    }
}

pub const KNOWN_ENGINE_SCHEMAS: &[(&str, &str)] = &[
    ("llama_cpp", "llama.cpp (Mainline / TurboQuant)"),
    ("ik_llama", "ik_llama.cpp (Fused MoE / MLA / RTR)"),
    ("polystrata", "PolyStrata (strata-poly)"),
    ("rustingstrata", "RustingStrata"),
    ("strata", "Strata (Niko1221)"),
    ("basalt", "Basalt (jesdga95 — Blackwell sm_120)"),
    ("maya", "Project Maya (maya / maya-ik2)"),
    ("generic_custom", "Generic / Custom CLI"),
];

pub fn schema_display_name(schema_id: &str) -> &'static str {
    KNOWN_ENGINE_SCHEMAS
        .iter()
        .find(|(id, _)| *id == schema_id)
        .map(|(_, name)| *name)
        .unwrap_or("Generic / Custom CLI")
}

pub fn default_llama_schema_id() -> String {
    "llama_cpp".to_string()
}

pub fn infer_schema_id(label: &str, engine_kind: &str, exe_name: &str) -> String {
    let probe = format!("{} {}", label.to_lowercase(), exe_name.to_lowercase());
    if probe.contains("polystrata") || probe.contains("strata-poly") || probe.contains("poly_strata") {
        "polystrata".to_string()
    } else if probe.contains("rusting") {
        "rustingstrata".to_string()
    } else if probe.contains("basalt") {
        "basalt".to_string()
    } else if probe.contains("maya") || probe.contains("ik2") {
        "maya".to_string()
    } else if probe.contains("strata") {
        "strata".to_string()
    } else if probe.contains("ik_llama") || probe.contains("ik-llama") || probe.contains("ikllama") {
        "ik_llama".to_string()
    } else if engine_kind == "llama_cpp"
        || probe.contains("llama")
        || probe.contains("turboquant")
    {
        "llama_cpp".to_string()
    } else {
        "generic_custom".to_string()
    }
}

pub fn default_exe_for_schema(schema_id: &str) -> String {
    match schema_id {
        "llama_cpp" | "ik_llama" => crate::platform::default_exe_name("llama-server"),
        "rustingstrata" => crate::platform::default_exe_name("rustingstrata"),
        "polystrata" => crate::platform::default_exe_name("strata-poly"),
        "strata" => crate::platform::default_exe_name("strata"),
        "basalt" => crate::platform::default_exe_name("basalt"),
        "maya" => {
            if cfg!(windows) {
                "START-MAYA.bat".to_string()
            } else {
                "maya.sh".to_string()
            }
        }
        _ => crate::platform::default_exe_name("server"),
    }
}

pub fn default_args_for_schema(schema_id: &str) -> &'static str {
    match schema_id {
        "llama_cpp" => "",
        "ik_llama" => "-m {model} -c {ctx} --host {host} --port {port}",
        "rustingstrata" => "serve --model {model} --gpu --ctx {ctx} --addr {addr}",
        "polystrata" => "--engine strata-poly --model {model} --max-context {ctx} --port {port}",
        "strata" => "--engine strata --model {model} --max-context {ctx} --port {port}",
        "basalt" => "serve {model} --max-context {ctx} --port {port}",
        "maya" => "--model {model} --max-context {ctx} --host {host} --port {port}",
        _ => "serve --model {model} --ctx {ctx} --addr {addr}",
    }
}

pub fn schema_is_llama_cpp(schema_id: &str) -> bool {
    schema_id.trim().eq_ignore_ascii_case("llama_cpp")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineVersion {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub version_label: String,
    #[serde(default)]
    pub dir_path: String,
    #[serde(default = "default_llama_exe")]
    pub exe_name: String,
    #[serde(default)]
    pub default_args: String,
    #[serde(default)]
    pub color_rgb_override: Option<[u8; 3]>,
    #[serde(default)]
    pub env_vars: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub detected_version: String,
    #[serde(default)]
    pub probed_flags: Vec<String>,
}

impl Default for EngineVersion {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            version_label: "Default".to_string(),
            dir_path: String::new(),
            exe_name: default_llama_exe(),
            default_args: String::new(),
            color_rgb_override: None,
            env_vars: std::collections::BTreeMap::new(),
            detected_version: String::new(),
            probed_flags: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineFamily {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_llama_schema_id")]
    pub schema_id: String,
    #[serde(default)]
    pub color_rgb: Option<[u8; 3]>,
    #[serde(default)]
    pub default_env: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub versions: Vec<EngineVersion>,
}

impl EngineFamily {
    pub fn preset_label_for(&self, ver: &EngineVersion) -> String {
        let fam = self.name.trim();
        let vlbl = ver.version_label.trim();
        if vlbl.is_empty()
            || vlbl.eq_ignore_ascii_case("default")
            || vlbl.eq_ignore_ascii_case(fam)
        {
            fam.to_string()
        } else if fam.is_empty() || vlbl.to_lowercase().contains(&fam.to_lowercase()) {
            vlbl.to_string()
        } else {
            format!("{fam} ({vlbl})")
        }
    }

    pub fn effective_color_for(&self, ver: &EngineVersion) -> Option<[u8; 3]> {
        ver.color_rgb_override.or(self.color_rgb)
    }

    pub fn default_llama_cpp(llama_exe: &str) -> Self {
        Self {
            id: "llama-cpp".to_string(),
            name: "llama.cpp".to_string(),
            schema_id: "llama_cpp".to_string(),
            color_rgb: Some([59, 130, 246]),
            default_env: std::collections::BTreeMap::new(),
            versions: vec![EngineVersion {
                id: "llama-cpp-default".to_string(),
                version_label: "Default".to_string(),
                dir_path: String::new(),
                exe_name: llama_exe.to_string(),
                default_args: String::new(),
                color_rgb_override: None,
                env_vars: std::collections::BTreeMap::new(),
                detected_version: String::new(),
                probed_flags: Vec::new(),
            }],
        }
    }
}


impl StackConfig {
    pub fn ensure_engine_families_migrated(&mut self) {
        if self.engine_families.is_empty() {
            if self.saved_engines.is_empty() {
                let llama_exe = crate::platform::default_exe_name("llama-server");
                self.engine_families
                    .push(EngineFamily::default_llama_cpp(&llama_exe));
            } else {
                for (idx, preset) in self.saved_engines.iter().enumerate() {
                    let lbl = preset.label.trim();
                    let name = if lbl.is_empty() {
                        format!("Engine {}", idx + 1)
                    } else {
                        lbl.to_string()
                    };
                    let schema_id =
                        infer_schema_id(&name, &preset.engine_kind, &preset.exe_name);
                    let mut fam_id = slugify(&name);
                    if fam_id.is_empty() {
                        fam_id = format!("engine-{}", idx + 1);
                    }
                    let base_id = fam_id.clone();
                    let mut suffix = 2usize;
                    while self.engine_families.iter().any(|f| f.id == fam_id) {
                        fam_id = format!("{base_id}-{suffix}");
                        suffix += 1;
                    }
                    let ver_id = format!("{fam_id}-v1");
                    self.engine_families.push(EngineFamily {
                        id: fam_id,
                        name,
                        schema_id,
                        color_rgb: preset.color_rgb,
                        default_env: std::collections::BTreeMap::new(),
                        versions: vec![EngineVersion {
                            id: ver_id,
                            version_label: "Default".to_string(),
                            dir_path: preset.dir_path.clone(),
                            exe_name: preset.exe_name.clone(),
                            default_args: preset.default_args.clone(),
                            color_rgb_override: None,
                            env_vars: std::collections::BTreeMap::new(),
                            detected_version: String::new(),
                            probed_flags: Vec::new(),
                        }],
                    });
                }
            }
        }

        // Link unbound profiles to migrated (engine_family_id, engine_version_id)
        let lookup: Vec<(String, String, String, String, String)> = self
            .engine_families
            .iter()
            .flat_map(|f| {
                f.versions.iter().map(move |v| {
                    (
                        f.id.clone(),
                        v.id.clone(),
                        f.preset_label_for(v),
                        v.dir_path.clone(),
                        v.exe_name.clone(),
                    )
                })
            })
            .collect();

        for grp in &mut self.groups {
            for prof in &mut grp.profiles {
                if !prof.engine_family_id.trim().is_empty()
                    && !prof.engine_version_id.trim().is_empty()
                {
                    continue;
                }
                let plbl = prof.engine_label.trim();
                let found = lookup
                    .iter()
                    .find(|(_, _, lbl, _, _)| !plbl.is_empty() && lbl.eq_ignore_ascii_case(plbl))
                    .or_else(|| {
                        let pdir = prof.engine_dir_override.trim();
                        let pexe = prof.engine_exe_override.trim();
                        if pdir.is_empty() {
                            None
                        } else {
                            lookup.iter().find(|(_, _, _, dir, exe)| {
                                dir.eq_ignore_ascii_case(pdir)
                                    && (pexe.is_empty() || exe.eq_ignore_ascii_case(pexe))
                            })
                        }
                    });
                if let Some((fid, vid, _, _, _)) = found {
                    prof.engine_family_id = fid.clone();
                    prof.engine_version_id = vid.clone();
                }
            }
        }
    }

    pub fn sync_saved_engines_from_families(&mut self) {
        let mut rebuilt: Vec<EnginePreset> = Vec::new();
        for fam in &self.engine_families {
            let kind = if schema_is_llama_cpp(&fam.schema_id) {
                "llama_cpp".to_string()
            } else {
                "custom".to_string()
            };
            for ver in &fam.versions {
                let lbl = fam.preset_label_for(ver);
                rebuilt.push(EnginePreset {
                    label: lbl.clone(),
                    engine_kind: kind.clone(),
                    dir_path: ver.dir_path.clone(),
                    exe_name: ver.exe_name.clone(),
                    color_rgb: fam.effective_color_for(ver),
                    default_args: ver.default_args.clone(),
                });
                for grp in &mut self.groups {
                    for prof in &mut grp.profiles {
                        if prof.engine_family_id == fam.id && prof.engine_version_id == ver.id {
                            prof.engine_label = lbl.clone();
                            prof.engine_kind = kind.clone();
                            prof.engine_dir_override = ver.dir_path.clone();
                            prof.engine_exe_override = ver.exe_name.clone();
                        }
                    }
                }
            }
        }
        self.saved_engines = rebuilt;
    }

    pub fn find_engine_version(
        &self,
        family_id: &str,
        version_id: &str,
    ) -> Option<(&EngineFamily, &EngineVersion)> {
        let fam = self.engine_families.iter().find(|f| f.id == family_id)?;
        let ver = fam.versions.iter().find(|v| v.id == version_id)?;
        Some((fam, ver))
    }

    pub fn find_engine_version_mut(
        &mut self,
        family_id: &str,
        version_id: &str,
    ) -> Option<&mut EngineVersion> {
        self.engine_families
            .iter_mut()
            .find(|f| f.id == family_id)
            .and_then(|f| f.versions.iter_mut().find(|v| v.id == version_id))
    }

    pub fn resolve_profile_engine_schema_id(&self, prof: &ModelProfile) -> String {
        if !prof.engine_family_id.trim().is_empty()
            && let Some(fam) = self
                .engine_families
                .iter()
                .find(|f| f.id == prof.engine_family_id)
        {
            return fam.schema_id.clone();
        }
        let lbl = prof.engine_label.trim();
        if !lbl.is_empty() {
            for fam in &self.engine_families {
                if fam.name.eq_ignore_ascii_case(lbl)
                    || fam
                        .versions
                        .iter()
                        .any(|v| fam.preset_label_for(v).eq_ignore_ascii_case(lbl))
                {
                    return fam.schema_id.clone();
                }
            }
        }
        infer_schema_id(lbl, prof.effective_engine_kind(), &prof.engine_exe_override)
    }
}
