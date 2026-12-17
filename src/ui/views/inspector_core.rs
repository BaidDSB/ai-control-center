//! MODULE: src/ui/views/inspector_core.rs
//! OWNS: Core Model/Engine/Context/Vision section, Centralized RPC section, metadata snapshot & VRAM calculation.
//! DEPENDS_ON: app::AppState, config, eframe::egui, gguf, schema::EngineSchema, ui::kit
//! INVARIANTS: Stays <= 350 lines; uses pure cached scans and `gguf::estimate_vram` with zero disk polling.
//! TESTS: tests/arch_guards.rs

use crate::app::AppState;
use crate::config::{ModelProfile, ProfileRpcPolicy, strip_aux_prefix, suggest_matching_aux_gguf};
use crate::gguf::{GgufInfo, VramEstimate, VramInput, estimate_vram};
use crate::schema::EngineSchema;
use crate::ui::kit::{
    Palette, capsule_switch, capsule_toggle_labeled, format_label_with_flag, matches_filter,
    pick_model_file, property_row, section_disclosure, segmented_control,
};
use eframe::egui::{self, RichText, Ui};
use std::collections::HashSet;

pub(super) struct InspectorMeta {
    pub models_dir: String,
    pub mmproj_dir: String,
    pub mtp_dir: String,
    pub families: Vec<(String, String)>,
    pub versions: Vec<(String, String)>,
    pub local_twins: Vec<(String, String)>,
    pub scanned_models: Vec<String>,
    pub scanned_mmproj: Vec<String>,
    pub scanned_mtp: Vec<String>,
    pub probed_flags: HashSet<String>,
    pub gpu_total_gb: f64,
    pub rpc_configured: bool,
}

pub(super) fn build_meta(state: &AppState, prof: &ModelProfile, probed_flags: HashSet<String>) -> InspectorMeta {
    let families = state.cfg.engines.iter().map(|f| (f.id.clone(), f.name.clone())).collect();
    let versions = state
        .cfg
        .find_engine_family(&prof.engine_family_id)
        .map(|f| f.versions.iter().map(|v| (v.id.clone(), v.label.clone())).collect())
        .unwrap_or_default();
    let local_twins = state
        .cfg
        .groups
        .iter()
        .flat_map(|g| g.profiles.iter())
        .filter(|p| p.id != prof.id && !state.cfg.profile_needs_rpc(p))
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();

    InspectorMeta {
        models_dir: state.cfg.paths.models_dir.clone(),
        mmproj_dir: state.cfg.paths.mmproj_dir.clone(),
        mtp_dir: state.cfg.paths.mtp_dir.clone(),
        families,
        versions,
        local_twins,
        scanned_models: state.scanned_models.get("gguf").cloned().unwrap_or_default(),
        scanned_mmproj: state.scanned_mmproj.clone(),
        scanned_mtp: state.scanned_mtp.clone(),
        probed_flags,
        gpu_total_gb: state.gpu.pooled_total_mib() as f64 / 1024.0,
        rpc_configured: state.cfg.secondary.rpc_endpoint().is_some(),
    }
}

pub(super) fn compute_profile_vram(prof: &ModelProfile, info: &GgufInfo) -> Option<VramEstimate> {
    let kv_k = prof.opt_str("cache_type_k", prof.opt_str("kv_k", prof.opt_str("kv", "f16")));
    let kv_v = prof.opt_str("cache_type_v", prof.opt_str("kv_v", prof.opt_str("kv", "f16")));
    estimate_vram(
        info,
        &VramInput {
            ctx_size: prof.ctx_size,
            parallel_slots: prof.parallel_slots,
            ngl: prof.opt_str("ngl", "-1").parse::<i32>().unwrap_or(-1),
            all_moe_cpu: prof.opt_str("all_moe_cpu", "false").eq_ignore_ascii_case("true"),
            n_cpu_moe: prof.opt_str("n_cpu_moe", "0").parse::<u32>().unwrap_or(0),
            moe_cache_mib: prof.opt_str("moe_cache_mib", "0").parse::<u32>().unwrap_or(0),
            n_cpu_ffn: prof.opt_str("n_cpu_ffn", "0").parse::<u32>().unwrap_or(0),
            no_kv_offload: prof.opt_str("no_kv_offload", "false").eq_ignore_ascii_case("true"),
            kv_k,
            kv_v,
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_core_section(
    ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, schema: &EngineSchema,
    meta: &InspectorMeta, edit_mode: bool, filter_q: &str,
) {
    let is_strata = matches!(schema.schema_id.as_str(), "polystrata" | "strata");
    let is_llama = matches!(schema.schema_id.as_str(), "llama_cpp" | "ik_llama");
    let model_flag = if schema.positional_model { "" } else { schema.model_flag.as_str() };
    let par_flag = schema.parallel_flag.as_deref().unwrap_or("");
    let mm_flag = schema.mmproj_flag.as_deref().unwrap_or("");
    let mtp_flag = schema.mtp_flag.as_deref().unwrap_or("");
    let sec = "Model, Engine & Context";

    let show_name = edit_mode && matches_filter(filter_q, &[sec, "Profile Name", "Role"]);
    let show_alias = edit_mode && matches_filter(filter_q, &[sec, "Alias", "Health", "--alias", "checkEndpoint"]);
    let show_help = edit_mode && matches_filter(filter_q, &[sec, "Help Key", "Variant"]);
    let show_fam = edit_mode && matches_filter(filter_q, &[sec, "Engine Family"]);
    let show_ver = edit_mode && !meta.versions.is_empty() && matches_filter(filter_q, &[sec, "Engine Version"]);
    let show_model = matches_filter(filter_q, &[sec, "Model File", model_flag, "-m", "--model"]);
    let show_port = edit_mode && matches_filter(filter_q, &[sec, "Direct Port", "Note", "--port", "--addr"]);
    let show_ctx = matches_filter(filter_q, &[sec, "Context Size", &schema.ctx_flag, "-c", "--ctx", "--ctx-size", "context"]);
    let show_par = schema.parallel_flag.is_some() && matches_filter(filter_q, &[sec, "Parallel Slots", par_flag, "--parallel", "-np"]);
    let show_mm = (schema.mmproj_flag.is_some() || is_strata) && matches_filter(filter_q, &[sec, "Vision", "mmproj", mm_flag, "vision_device", "vision_max_tokens"]);
    let show_mtp = schema.mtp_flag.is_some() && matches_filter(filter_q, &[sec, "MTP", "Draft", mtp_flag]);
    let show_pin = is_llama && matches_filter(filter_q, &[sec, "Disable CUDA Pinned", "GGML_CUDA_NO_PINNED", "pinned", "wddm", "shared"]);

    if !(show_name || show_alias || show_help || show_fam || show_ver || show_model || show_port || show_ctx || show_par || show_mm || show_mtp || show_pin) {
        return;
    }

    let model_lbl = format_label_with_flag("Model File", model_flag);
    section_disclosure(ui, pal, "core_model_sec", sec, None, true, |ui| {
        if show_name {
            property_row(ui, pal, "Profile Name / Role", "Display title and compact sidebar role badge.", "", |ui| {
                ui.add(egui::TextEdit::singleline(&mut prof.role_tag).hint_text("Role tag").desired_width(95.0));
                ui.add(egui::TextEdit::singleline(&mut prof.name).hint_text("Profile name").desired_width(160.0));
            });
        }
        if show_alias {
            property_row(ui, pal, "Alias / Health (--alias)", "API model ID & optional llama-swap checkEndpoint.", "", |ui| {
                ui.add(egui::TextEdit::singleline(&mut prof.check_endpoint).hint_text("/health or none").desired_width(95.0));
                ui.add(egui::TextEdit::singleline(&mut prof.alias).hint_text("Model alias").desired_width(160.0));
            });
        }
        if show_help {
            property_row(ui, pal, "Help Key / Variant", "Matches <!-- @model | @variant --> in help.md.", "", |ui| {
                ui.add(egui::TextEdit::singleline(&mut prof.help_variant).hint_text("variant").desired_width(95.0));
                ui.add(egui::TextEdit::singleline(&mut prof.help_key).hint_text("help key").desired_width(160.0));
            });
        }
        if show_fam {
            property_row(ui, pal, "Engine Family", "Inference backend schema.", "", |ui| {
                let cur_name = meta.families.iter().find(|(id, _)| id == &prof.engine_family_id).map(|(_, n)| n.as_str()).unwrap_or(&prof.engine_family_id);
                egui::ComboBox::from_id_salt("prof_eng_fam").selected_text(cur_name).show_ui(ui, |ui| {
                    for (id, name) in &meta.families { ui.selectable_value(&mut prof.engine_family_id, id.clone(), name); }
                });
            });
        }
        if show_ver {
            property_row(ui, pal, "Engine Version", "Installed build inside this family.", "", |ui| {
                let cur_ver = meta.versions.iter().find(|(id, _)| id == &prof.engine_version_id).map(|(_, l)| l.as_str()).unwrap_or(&prof.engine_version_id);
                egui::ComboBox::from_id_salt("prof_eng_ver").selected_text(cur_ver).show_ui(ui, |ui| {
                    for (id, lbl) in &meta.versions { ui.selectable_value(&mut prof.engine_version_id, id.clone(), lbl); }
                });
            });
        }
        if show_model {
            if edit_mode {
                property_row(ui, pal, &model_lbl, "Relative to Models Dir or absolute path.", "", |ui| {
                    if ui.button("Pick...").clicked()
                        && let Some(p) = pick_model_file("Select Model File", Some(&meta.models_dir))
                    {
                        prof.model_rel_path = strip_aux_prefix(&p.to_string_lossy(), &meta.models_dir, &meta.models_dir);
                    }
                    if !meta.scanned_models.is_empty() {
                        egui::ComboBox::from_id_salt("prof_model_scan").selected_text("List").width(64.0).show_ui(ui, |ui| {
                            for cand in &meta.scanned_models { ui.selectable_value(&mut prof.model_rel_path, cand.clone(), cand); }
                        });
                    }
                    ui.add(egui::TextEdit::singleline(&mut prof.model_rel_path).desired_width(180.0));
                });
            } else {
                property_row(ui, pal, &model_lbl, "Unlock Edit Mode to change the bound model file.", "", |ui| {
                    ui.add(egui::Label::new(RichText::new(&prof.model_rel_path).size(11.5).monospace().color(pal.text_primary)).truncate().selectable(false));
                });
            }
        }
        if show_port {
            property_row(ui, pal, "Direct Port / Note (--port)", "Direct launch port & optional profile note.", "", |ui| {
                ui.add(egui::DragValue::new(&mut prof.port).range(1..=65535));
                ui.add(egui::TextEdit::singleline(&mut prof.description).hint_text("Short description...").desired_width(175.0));
            });
        }
        if show_ctx {
            draw_context_size_row(ui, pal, prof, &schema.ctx_flag);
        }
        if show_par {
            let lbl = format_label_with_flag("Parallel Slots", par_flag);
            property_row(ui, pal, &lbl, "Concurrent decoding slots.", "[VRAM]", |ui| {
                ui.add(egui::DragValue::new(&mut prof.parallel_slots).range(1..=16));
            });
        }
        if show_mm {
            draw_aux_picker_row(ui, pal, prof, meta, true, mm_flag);
            if is_strata && prof.use_mmproj { draw_strata_vision_controls(ui, pal, prof); }
        }
        if show_mtp { draw_aux_picker_row(ui, pal, prof, meta, false, mtp_flag); }
        if show_pin {
            property_row(ui, pal, "Disable CUDA Pinned", "Sets GGML_CUDA_NO_PINNED=1 to avoid WDDM Shared GPU bloat.", "[VRAM]", |ui| {
                capsule_switch(ui, pal, &mut prof.disable_cuda_pinned);
            });
        }
    });
}

fn draw_context_size_row(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, ctx_flag: &str) {
    const PRESETS: [u32; 6] = [8192, 16384, 32768, 65536, 131072, 262144];
    let custom_id = ui.make_persistent_id(("prof_ctx_custom", &prof.id));
    let draft_id = ui.make_persistent_id(("prof_ctx_draft", &prof.id));
    let mut custom_open = ui.data_mut(|d| d.get_temp::<bool>(custom_id).unwrap_or(!PRESETS.contains(&prof.ctx_size)));
    let mut draft = ui.data_mut(|d| d.get_temp::<String>(draft_id).unwrap_or_else(|| prof.ctx_size.to_string()));
    let lbl = format_label_with_flag("Context Size", ctx_flag);

    property_row(ui, pal, &lbl, "Token context window (presets or shorthand like 48k).", "[VRAM]", |ui| {
        let sel = if !custom_open && PRESETS.contains(&prof.ctx_size) {
            format!("{}k ({})", prof.ctx_size / 1024, prof.ctx_size)
        } else {
            "Custom...".to_string()
        };
        egui::ComboBox::from_id_salt("prof_ctx_combo").width(124.0).selected_text(sel).show_ui(ui, |ui| {
            for p in PRESETS {
                if ui.selectable_label(!custom_open && prof.ctx_size == p, format!("{}k ({p})", p / 1024)).clicked() {
                    prof.ctx_size = p;
                    custom_open = false;
                    draft = p.to_string();
                }
            }
            if ui.selectable_label(custom_open, "Custom...").clicked() {
                custom_open = true;
                draft = prof.ctx_size.to_string();
            }
        });
        if custom_open {
            let r = ui.add(egui::TextEdit::singleline(&mut draft).hint_text("48k or 49152").desired_width(88.0));
            if (r.changed() || r.lost_focus()) && let Some(v) = parse_ctx_shorthand(&draft) {
                prof.ctx_size = v;
            }
        }
    });
    ui.data_mut(|d| { d.insert_temp(custom_id, custom_open); d.insert_temp(draft_id, draft); });
}

fn parse_ctx_shorthand(raw: &str) -> Option<u32> {
    let t = raw.trim().to_ascii_lowercase();
    let val = if let Some(k) = t.strip_suffix('k') {
        k.trim().parse::<u32>().ok()?.saturating_mul(1024)
    } else {
        t.parse::<u32>().ok()?
    };
    (512..=1_048_576).contains(&val).then_some(val)
}

fn draw_strata_vision_controls(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile) {
    property_row(ui, pal, "Vision Encoder Device", "Run strata-vision on GPU (~700 MiB VRAM) or CPU (0 MiB VRAM).", "[VRAM]", |ui| {
        let mut is_cpu = prof.opt_str("vision_device", "gpu").eq_ignore_ascii_case("cpu");
        if segmented_control(ui, pal, &mut is_cpu, &[(false, "GPU"), (true, "CPU")]) {
            if is_cpu { prof.engine_opts.insert("vision_device".to_string(), "cpu".to_string()); }
            else { prof.engine_opts.remove("vision_device"); }
        }
    });
    property_row(ui, pal, "Max Image Tokens", "Max vision tokens per image passed to strata-vision (default 1024).", "[VRAM]", |ui| {
        let mut tok = prof.opt_str("vision_max_tokens", "1024").parse::<u32>().unwrap_or(1024);
        if ui.add(egui::DragValue::new(&mut tok).range(128..=8192).speed(64).suffix(" tok")).changed() {
            if tok == 1024 { prof.engine_opts.remove("vision_max_tokens"); }
            else { prof.engine_opts.insert("vision_max_tokens".to_string(), tok.to_string()); }
        }
    });
}

fn draw_aux_picker_row(
    ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, meta: &InspectorMeta, is_mmproj: bool, cli_flag: &str,
) {
    let model_rel = prof.model_rel_path.as_str();
    let (enabled, rel_path) = if is_mmproj { (&mut prof.use_mmproj, &mut prof.mmproj_rel_path) } else { (&mut prof.use_mtp_draft, &mut prof.mtp_draft_rel_path) };
    let (id_salt, base_lbl, tooltip, hint_tag, title, aux_dir, scanned) = if is_mmproj {
        ("prof_mmproj_scan", "Vision (mmproj)", "Multimodal projector .gguf file.", "[VRAM]", "Select mmproj GGUF", meta.mmproj_dir.as_str(), meta.scanned_mmproj.as_slice())
    } else {
        ("prof_mtp_scan", "MTP / Draft", "External draft or MTP .gguf file.", "[Speed]", "Select MTP / Draft GGUF", meta.mtp_dir.as_str(), meta.scanned_mtp.as_slice())
    };
    let label = format_label_with_flag(base_lbl, cli_flag);
    let start_dir = if aux_dir.trim().is_empty() { meta.models_dir.as_str() } else { aux_dir };

    property_row(ui, pal, &label, tooltip, hint_tag, |ui| {
        if capsule_toggle_labeled(ui, pal, enabled, "Enable").changed()
            && *enabled && rel_path.trim().is_empty()
            && let Some(m) = suggest_matching_aux_gguf(model_rel, scanned, is_mmproj)
        {
            *rel_path = m;
        }
        if ui.button("Pick...").on_hover_text("Pick .gguf file from disk (auto-enables)").clicked()
            && let Some(p) = pick_model_file(title, Some(start_dir))
        {
            *rel_path = strip_aux_prefix(&p.to_string_lossy(), aux_dir, &meta.models_dir);
            *enabled = true;
        }
        if *enabled {
            if !scanned.is_empty() {
                if ui.button("Auto").on_hover_text("Auto-match closest .gguf").clicked()
                    && let Some(m) = suggest_matching_aux_gguf(model_rel, scanned, is_mmproj)
                {
                    *rel_path = m;
                }
                let sel_txt = if rel_path.trim().is_empty() { "(Select .gguf...)" } else { rel_path.as_str() };
                egui::ComboBox::from_id_salt(id_salt).width(175.0).selected_text(sel_txt).show_ui(ui, |ui| {
                    ui.selectable_value(rel_path, String::new(), "(None)");
                    for cand in scanned { ui.selectable_value(rel_path, cand.clone(), cand); }
                });
            } else {
                ui.add(egui::TextEdit::singleline(rel_path).hint_text("mmproj-*.gguf").desired_width(175.0));
            }
        }
    });
}

pub(super) fn draw_rpc_section(
    ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, meta: &InspectorMeta, is_recurrent: bool, filter_q: &str,
) {
    if !matches_filter(filter_q, &["LAN RPC GPU Pooling", "Use Secondary RPC", "--rpc", "rpc", "Offline Policy", "Local Twin Profile", "fallback"]) {
        return;
    }
    let badge = prof.use_rpc.then_some("ON");
    let open = prof.use_rpc || !filter_q.trim().is_empty();
    section_disclosure(ui, pal, "rpc_pool_sec", "LAN RPC GPU Pooling", badge, open, |ui| {
        property_row(ui, pal, "Use Secondary RPC (--rpc)", "Pools VRAM with Secondary LAN machine (llama.cpp / ik_llama / RustingStrata).", "[VRAM]", |ui| {
            capsule_switch(ui, pal, &mut prof.use_rpc);
        });
        if prof.use_rpc {
            if !meta.rpc_configured {
                ui.label(RichText::new("Configure Secondary host in Setup -> LAN & Nodes to activate RPC.").size(11.0).color(pal.warning));
            }
            if is_recurrent {
                ui.label(RichText::new("Recurrent/SSM LAN RPC tip: keep -nkvo OFF and --ctx-checkpoints 0 to avoid graph splits & Wi-Fi turn stalls.").size(10.5).color(pal.warning));
            }
            property_row(ui, pal, "Offline Policy", "Behavior if Secondary RPC is unreachable.", "", |ui| {
                let mut pol = prof.rpc_policy.unwrap_or(ProfileRpcPolicy::Auto);
                if segmented_control(ui, pal, &mut pol, &[(ProfileRpcPolicy::Auto, "Auto"), (ProfileRpcPolicy::Strict, "Strict"), (ProfileRpcPolicy::PairedFallback, "Paired")]) {
                    prof.rpc_policy = Some(pol);
                }
            });
            if prof.rpc_policy == Some(ProfileRpcPolicy::PairedFallback) {
                property_row(ui, pal, "Local Twin Profile", "Fallback profile used when Secondary is offline.", "", |ui| {
                    let cur = meta.local_twins.iter().find(|(id, _)| id == &prof.paired_local_profile_id).map(|(_, n)| n.as_str()).unwrap_or("None");
                    egui::ComboBox::from_id_salt("paired_twin_combo").selected_text(cur).show_ui(ui, |ui| {
                        ui.selectable_value(&mut prof.paired_local_profile_id, String::new(), "None");
                        for (id, name) in &meta.local_twins { ui.selectable_value(&mut prof.paired_local_profile_id, id.clone(), name); }
                    });
                });
            }
        }
    });
}