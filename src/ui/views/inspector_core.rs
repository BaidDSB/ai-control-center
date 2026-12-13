//! MODULE: src/ui/views/inspector_core.rs
//! OWNS: Core Model/Engine/Aux section, Centralized RPC section, metadata snapshot & VRAM calculation.
//! DEPENDS_ON: app::AppState, config, eframe::egui, gguf, schema::EngineSchema, ui::kit
//! INVARIANTS: Stays <= 350 lines; uses pure cached scans and `gguf::estimate_vram` with zero disk polling.
//! TESTS: tests/arch_guards.rs

use crate::app::AppState;
use crate::config::{ModelProfile, ProfileRpcPolicy, strip_aux_prefix, suggest_matching_aux_gguf};
use crate::gguf::{GgufInfo, VramEstimate, VramInput, estimate_vram};
use crate::schema::EngineSchema;
use crate::ui::kit::{
    Palette, capsule_switch, pick_model_file, property_row, section_disclosure, segmented_control,
};
use eframe::egui::{self, RichText, Ui};
use std::collections::HashSet;

pub(super) struct InspectorMeta {
    pub models_dir: String,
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

pub(super) fn build_meta(
    state: &AppState,
    prof: &ModelProfile,
    probed_flags: HashSet<String>,
) -> InspectorMeta {
    let families = state
        .cfg
        .engines
        .iter()
        .map(|f| (f.id.clone(), f.name.clone()))
        .collect();
    let versions = state
        .cfg
        .find_engine_family(&prof.engine_family_id)
        .map(|f| {
            f.versions
                .iter()
                .map(|v| (v.id.clone(), v.label.clone()))
                .collect()
        })
        .unwrap_or_default();
    let local_twins = state
        .cfg
        .groups
        .iter()
        .flat_map(|g| g.profiles.iter())
        .filter(|p| p.id != prof.id && !state.cfg.profile_needs_rpc(p))
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let scanned_models = state.scanned_models.get("gguf").cloned().unwrap_or_default();

    InspectorMeta {
        models_dir: state.cfg.paths.models_dir.clone(),
        families,
        versions,
        local_twins,
        scanned_models,
        scanned_mmproj: state.scanned_mmproj.clone(),
        scanned_mtp: state.scanned_mtp.clone(),
        probed_flags,
        gpu_total_gb: state.gpu.total_gb(),
        rpc_configured: state.cfg.secondary.rpc_endpoint().is_some(),
    }
}

pub(super) fn compute_profile_vram(prof: &ModelProfile, info: &GgufInfo) -> Option<VramEstimate> {
    let ngl = prof.opt_str("ngl", "-1").parse::<i32>().unwrap_or(-1);
    let all_moe_cpu = prof
        .opt_str("all_moe_cpu", "false")
        .eq_ignore_ascii_case("true");
    let n_cpu_moe = prof.opt_str("n_cpu_moe", "0").parse::<u32>().unwrap_or(0);
    let moe_cache_mib = prof
        .opt_str("moe_cache_mib", "0")
        .parse::<u32>()
        .unwrap_or(0);
    let n_cpu_ffn = prof.opt_str("n_cpu_ffn", "0").parse::<u32>().unwrap_or(0);
    let no_kv_offload = prof
        .opt_str("no_kv_offload", "false")
        .eq_ignore_ascii_case("true");
    let kv_k = prof.opt_str("cache_type_k", prof.opt_str("kv_k", prof.opt_str("kv", "f16")));
    let kv_v = prof.opt_str("cache_type_v", prof.opt_str("kv_v", prof.opt_str("kv", "f16")));

    estimate_vram(
        info,
        &VramInput {
            ctx_size: prof.ctx_size,
            parallel_slots: prof.parallel_slots,
            ngl,
            all_moe_cpu,
            n_cpu_moe,
            moe_cache_mib,
            n_cpu_ffn,
            no_kv_offload,
            kv_k,
            kv_v,
        },
    )
}

pub(super) fn draw_core_section(
    ui: &mut Ui,
    pal: &Palette,
    prof: &mut ModelProfile,
    schema: &EngineSchema,
    meta: &InspectorMeta,
    edit_mode: bool,
) {
    section_disclosure(ui, pal, "core_model_sec", "Model, Engine & Context", None, true, |ui| {
        if edit_mode {
            property_row(ui, pal, "Profile Name", "", "", |ui| {
                ui.add(egui::TextEdit::singleline(&mut prof.name).desired_width(220.0));
            });
            property_row(ui, pal, "Model Alias", "API model ID in llama-swap & OpenCode.", "", |ui| {
                ui.add(egui::TextEdit::singleline(&mut prof.alias).desired_width(220.0));
            });
        }

        property_row(ui, pal, "Engine Family", "Inference backend schema.", "", |ui| {
            let cur_name = meta
                .families
                .iter()
                .find(|(id, _)| id == &prof.engine_family_id)
                .map(|(_, n)| n.as_str())
                .unwrap_or(&prof.engine_family_id);
            egui::ComboBox::from_id_salt("prof_eng_fam")
                .selected_text(cur_name)
                .show_ui(ui, |ui| {
                    for (id, name) in &meta.families {
                        ui.selectable_value(&mut prof.engine_family_id, id.clone(), name);
                    }
                });
        });

        if !meta.versions.is_empty() {
            property_row(ui, pal, "Engine Version", "Installed build inside this family.", "", |ui| {
                let cur_ver = meta
                    .versions
                    .iter()
                    .find(|(id, _)| id == &prof.engine_version_id)
                    .map(|(_, l)| l.as_str())
                    .unwrap_or(&prof.engine_version_id);
                egui::ComboBox::from_id_salt("prof_eng_ver")
                    .selected_text(cur_ver)
                    .show_ui(ui, |ui| {
                        for (id, lbl) in &meta.versions {
                            ui.selectable_value(&mut prof.engine_version_id, id.clone(), lbl);
                        }
                    });
            });
        }

        property_row(ui, pal, "Model File", "Relative to Models Dir or absolute path.", "", |ui| {
            if ui.button("Pick...").clicked()
                && let Some(p) = pick_model_file("Select Model File", Some(&meta.models_dir))
            {
                prof.model_rel_path =
                    strip_aux_prefix(&p.to_string_lossy(), &meta.models_dir, &meta.models_dir);
            }
            if !meta.scanned_models.is_empty() {
                egui::ComboBox::from_id_salt("prof_model_scan")
                    .selected_text("List")
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for cand in &meta.scanned_models {
                            ui.selectable_value(&mut prof.model_rel_path, cand.clone(), cand);
                        }
                    });
            }
            ui.add(egui::TextEdit::singleline(&mut prof.model_rel_path).desired_width(180.0));
        });

        property_row(ui, pal, "Context Size", "Token context window (-c).", "[VRAM]", |ui| {
            ui.add(
                egui::DragValue::new(&mut prof.ctx_size)
                    .range(512..=1_048_576)
                    .speed(512),
            );
        });

        if schema.parallel_flag.is_some() {
            property_row(ui, pal, "Parallel Slots", "Concurrent decoding slots.", "[VRAM]", |ui| {
                ui.add(egui::DragValue::new(&mut prof.parallel_slots).range(1..=16));
            });
        }

        if schema.mmproj_flag.is_some() {
            property_row(ui, pal, "Vision (mmproj)", "Multimodal projector GGUF.", "[VRAM]", |ui| {
                capsule_switch(ui, pal, &mut prof.use_mmproj);
                if prof.use_mmproj {
                    if ui.button("Auto").clicked()
                        && let Some(m) = suggest_matching_aux_gguf(
                            &prof.model_rel_path,
                            &meta.scanned_mmproj,
                            true,
                        )
                    {
                        prof.mmproj_rel_path = m;
                    }
                    ui.add(egui::TextEdit::singleline(&mut prof.mmproj_rel_path).desired_width(155.0));
                }
            });
        }

        if schema.mtp_flag.is_some() {
            property_row(ui, pal, "MTP / Draft", "External draft or MTP GGUF.", "[Speed]", |ui| {
                capsule_switch(ui, pal, &mut prof.use_mtp_draft);
                if prof.use_mtp_draft {
                    if ui.button("Auto").clicked()
                        && let Some(m) = suggest_matching_aux_gguf(
                            &prof.model_rel_path,
                            &meta.scanned_mtp,
                            false,
                        )
                    {
                        prof.mtp_draft_rel_path = m;
                    }
                    ui.add(egui::TextEdit::singleline(&mut prof.mtp_draft_rel_path).desired_width(155.0));
                }
            });
        }

        property_row(ui, pal, "Direct Port", "Port used when launched directly (outside swap).", "", |ui| {
            ui.add(egui::DragValue::new(&mut prof.port).range(1..=65535));
        });

        property_row(
            ui,
            pal,
            "Disable CUDA Pinned",
            "Sets GGML_CUDA_NO_PINNED=1 to avoid WDDM Shared GPU bloat on Windows.",
            "[VRAM]",
            |ui| {
                capsule_switch(ui, pal, &mut prof.disable_cuda_pinned);
            },
        );
    });
}

pub(super) fn draw_rpc_section(
    ui: &mut Ui,
    pal: &Palette,
    prof: &mut ModelProfile,
    meta: &InspectorMeta,
) {
    let badge = prof.use_rpc.then_some("ON");
    section_disclosure(ui, pal, "rpc_pool_sec", "LAN RPC GPU Pooling", badge, prof.use_rpc, |ui| {
        property_row(
            ui,
            pal,
            "Use Secondary RPC",
            "Pools VRAM with the configured Secondary LAN machine (llama.cpp / ik_llama only).",
            "[VRAM]",
            |ui| {
                capsule_switch(ui, pal, &mut prof.use_rpc);
            },
        );
        if prof.use_rpc {
            if !meta.rpc_configured {
                ui.label(
                    RichText::new("Configure Secondary host in Setup -> LAN & Nodes to activate RPC.")
                        .size(11.0)
                        .color(pal.warning),
                );
            }
            property_row(ui, pal, "Offline Policy", "Behavior if Secondary RPC is unreachable.", "", |ui| {
                let mut pol = prof.rpc_policy.unwrap_or(ProfileRpcPolicy::Auto);
                if segmented_control(
                    ui,
                    pal,
                    &mut pol,
                    &[
                        (ProfileRpcPolicy::Auto, "Auto"),
                        (ProfileRpcPolicy::Strict, "Strict"),
                        (ProfileRpcPolicy::PairedFallback, "Paired"),
                    ],
                ) {
                    prof.rpc_policy = Some(pol);
                }
            });
            if prof.rpc_policy == Some(ProfileRpcPolicy::PairedFallback) {
                property_row(
                    ui,
                    pal,
                    "Local Twin Profile",
                    "Fallback profile used when Secondary is offline.",
                    "",
                    |ui| {
                        let cur = meta
                            .local_twins
                            .iter()
                            .find(|(id, _)| id == &prof.paired_local_profile_id)
                            .map(|(_, n)| n.as_str())
                            .unwrap_or("None");
                        egui::ComboBox::from_id_salt("paired_twin_combo")
                            .selected_text(cur)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut prof.paired_local_profile_id,
                                    String::new(),
                                    "None",
                                );
                                for (id, name) in &meta.local_twins {
                                    ui.selectable_value(
                                        &mut prof.paired_local_profile_id,
                                        id.clone(),
                                        name,
                                    );
                                }
                            });
                    },
                );
            }
        }
    });
}