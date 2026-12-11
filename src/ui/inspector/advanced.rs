use super::aux_pickers::hint_tag_colors;
use crate::ui::theme::{file_dialog_in, pasteable_singleline, pill_switch, plain_help_row, UiPalette};
use crate::ui::widgets::capsule_toggle_labeled;
use crate::config::{probe_gguf_header, scan_gguf_models, EngineSchema, GgufInfo, ModelDirs, ModelProfile};
use crate::runtime;
use eframe::egui;
use std::collections::HashMap;

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_advanced_inspector(
    ui: &mut egui::Ui,
    prof: &mut ModelProfile,
    schema: &EngineSchema,
    probed_flags: &[String],
    edit_mode: bool,
    show_hints: bool,
    is_light: bool,
    pal: UiPalette,
    models_dir: &str,
    mmproj_dir: &str,
    mtp_dir: &str,
    sec_rpc_ep: Option<&str>,
    scanned_models: &mut Vec<String>,
    gguf_cache: &mut HashMap<String, GgufInfo>,
    trigger_save_msg: &mut Option<String>,
) {
    let mdirs = ModelDirs {
        models: models_dir,
        mmproj: mmproj_dir,
        mtp: mtp_dir,
    };
    let (c_vram, _c_speed, c_qual, _c_ram) = hint_tag_colors(is_light);
    let prev_top = (
        prof.single.model_rel_path.clone(),
        prof.single.use_alias,
        prof.single.alias.clone(),
        prof.single.ctx_size,
        prof.port,
    );

    if edit_mode {
        ui.horizontal_wrapped(|ui| {
            ui.label("GGUF File:");
            let prev = prof.single.model_rel_path.clone();
            egui::ComboBox::from_id_salt("adv_gguf_combo")
                .width(265.0)
                .selected_text(&prof.single.model_rel_path)
                .show_ui(ui, |ui| {
                    for m in scanned_models.iter() {
                        ui.selectable_value(&mut prof.single.model_rel_path, m.clone(), m);
                    }
                });
            if prof.single.model_rel_path != prev {
                *trigger_save_msg = Some(format!("Updated GGUF file to '{}'.", prof.single.model_rel_path));
            }
            if ui.button("Rescan").clicked() {
                *scanned_models = scan_gguf_models(models_dir);
                gguf_cache.clear();
            }
            if ui.button("Pick...").clicked()
                && let Some(p) = file_dialog_in(models_dir)
                    .add_filter("GGUF", &["gguf", "GGUF"])
                    .pick_file()
                {
                    prof.single.model_rel_path = p
                        .strip_prefix(models_dir)
                        .map(|r| r.to_string_lossy().to_string())
                        .unwrap_or_else(|_| p.to_string_lossy().to_string());
                    gguf_cache.remove(&format!("{models_dir}::{}", prof.single.model_rel_path));
                    *trigger_save_msg = Some(format!("Linked GGUF '{}'.", prof.single.model_rel_path));
                }
        });
        ui.horizontal_wrapped(|ui| {
            capsule_toggle_labeled(ui, pal, &mut prof.single.use_alias, "OWU Alias");
            pasteable_singleline(ui, &mut prof.single.alias, 180.0, "");
            ui.label("Context ({ctx}):");
            ui.add(
                egui::DragValue::new(&mut prof.single.ctx_size)
                    .range(2048..=1_048_576)
                    .speed(1024)
                    .suffix(" tok"),
            );
            ui.label("Direct Port:");
            ui.add(egui::DragValue::new(&mut prof.port).range(1024..=65535));
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("GGUF: {}", prof.single.model_rel_path)).strong());
            ui.separator();
            ui.label("Ctx ({ctx}):");
            ui.add(
                egui::DragValue::new(&mut prof.single.ctx_size)
                    .range(2048..=1_048_576)
                    .speed(1024)
                    .suffix(" tok"),
            );
        });
    }

    let top_changed = prof.single.model_rel_path != prev_top.0
        || prof.single.use_alias != prev_top.1
        || prof.single.alias != prev_top.2
        || prof.single.ctx_size != prev_top.3
        || prof.port != prev_top.4;
    if top_changed && schema.schema_id != "generic_custom" {
        let new_model = prof.single.model_rel_path.clone();
        let new_use_alias = prof.single.use_alias;
        let new_alias = prof.single.alias.clone();
        let new_ctx = prof.single.ctx_size;
        let new_port = prof.port;
        if !prof.manual_flags.trim().is_empty() {
            prof.sync_simple_from_manual_flags_for_schema(schema, mdirs);
        }
        prof.single.model_rel_path = new_model;
        prof.single.use_alias = new_use_alias;
        prof.single.alias = new_alias;
        prof.single.ctx_size = new_ctx;
        prof.port = new_port;
        let eff_rpc = if schema.supports_rpc && prof.single.use_rpc {
            sec_rpc_ep.or_else(|| prof.single.legacy_rpc_opt())
        } else {
            None
        };
        prof.manual_flags =
            prof.generate_manual_template_for_schema(schema, mdirs, eff_rpc, probed_flags);
    }

    let cache_key = format!("{models_dir}::{}", prof.single.model_rel_path);
    let ginfo = gguf_cache
        .entry(cache_key)
        .or_insert_with(|| probe_gguf_header(models_dir, &prof.single.model_rel_path))
        .clone();
    if ginfo.valid {
        let layers_txt = ginfo.block_count.map(|b| format!("{b} layers")).unwrap_or_default();
        let ctx_txt = ginfo.context_length.map(|c| format!("native {c}")).unwrap_or_default();
        let exp_txt = ginfo.expert_count.map(|e| format!(" | {e} MoE experts")).unwrap_or_default();
        let hdr_col = if edit_mode { pal.edit_hl } else { pal.accent };
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "GGUF Info (Cached): {:.1} GB | Arch: {} | {} | {}{}",
                    ginfo.file_size_gb, ginfo.arch, layers_txt, ctx_txt, exp_txt
                ))
                .size(11.0)
                .color(hdr_col),
            )
            .selectable(false),
        );
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Manual CLI Flags (Raw Override):").strong().color(pal.text));
        if ui
            .button("Pull From Simple")
            .on_hover_text("Re-format box with flags generated from Simple Mode controls and Extra Args.")
            .clicked()
        {
            let eff_rpc = if prof.single.use_rpc {
                sec_rpc_ep.or_else(|| prof.single.legacy_rpc_opt())
            } else {
                None
            };
            prof.manual_flags = prof.generate_manual_template_with_dirs(mdirs, eff_rpc);
        }
        if ui.button("Paste").on_hover_text("Paste flags from clipboard and sync into Simple Mode.").clicked()
            && let Some(clip) = runtime::read_from_clipboard()
        {
            let cleaned = clip.replace(['\r', '\n'], " ");
            let trimmed = cleaned.trim();
            if !trimmed.is_empty() {
                if !prof.manual_flags.trim().is_empty() && !prof.manual_flags.ends_with(' ') {
                    prof.manual_flags.push(' ');
                }
                prof.manual_flags.push_str(trimmed);
                prof.sync_simple_from_manual_flags_for_schema(schema, mdirs);
            }
        }
        if !prof.manual_flags.is_empty() && ui.button("Clear").clicked() {
            prof.manual_flags.clear();
            prof.single.extra_args.clear();
        }
        pill_switch(
            ui,
            &mut prof.single.disable_cuda_pinned,
            "No CUDA Pinned: ON",
            "No CUDA Pinned: OFF",
            edit_mode,
            pal,
            "Sets GGML_CUDA_NO_PINNED=1 for this run.",
        );
    });

    plain_help_row(
        ui,
        show_hints,
        pal,
        &[("Placeholders", c_vram)],
        "Use {model}, {ctx}, {host}, {port}, {addr}. Use {port} or {addr} so llama-swap Routing Sets work without port conflicts. Unsaved edits run as temporary tests until you click Save Changes.",
    );

    ui.add_space(4.0);
    egui::Frame::new()
        .fill(pal.code_bg)
        .stroke(egui::Stroke::new(
            1.0,
            if edit_mode { pal.edit_hl } else { pal.card_border },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            let te_resp = ui.add(
                egui::TextEdit::multiline(&mut prof.manual_flags)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Type any CLI flags here... e.g. -m {model} -c {ctx} -ngl 99 -fa on --host {host} --port {port}")
                    .desired_width(f32::INFINITY)
                    .desired_rows(9),
            );
            if te_resp.changed() || te_resp.lost_focus() {
                if prof.manual_flags.trim().is_empty() {
                    prof.single.extra_args.clear();
                } else {
                    prof.sync_simple_from_manual_flags_for_schema(schema, mdirs);
                }
            }
        });

    if !schema.uses_llama_cpp_inspector {
        return;
    }

    ui.add_space(8.0);
    let prev_samp = (
        prof.single.use_custom_sampling,
        prof.single.temp.to_bits(),
        prof.single.min_p.to_bits(),
        prof.single.top_p.to_bits(),
        prof.single.top_k,
        prof.single.presence_penalty.to_bits(),
        prof.single.repeat_penalty.to_bits(),
        prof.single.dry_multiplier.to_bits(),
        prof.single.dry_base.to_bits(),
        prof.single.dry_allowed_length,
    );
    egui::CollapsingHeader::new("Temperature, Samplers & DRY (Synced with flags above)")
        .default_open(true)
        .show(ui, |ui| {
            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("Samplers", c_qual)],
                "If Samplers is ON and you did not manually type --temp above, these values are appended automatically.",
            );
            ui.horizontal_wrapped(|ui| {
                pill_switch(
                    ui,
                    &mut prof.single.use_custom_sampling,
                    "Samplers: ON",
                    "Samplers: Default",
                    edit_mode,
                    pal,
                    "ON appends sampler flags below; OFF uses engine/OWU defaults or whatever you typed manually.",
                );
                if prof.single.use_custom_sampling {
                    ui.label("Temp:");
                    ui.add(egui::DragValue::new(&mut prof.single.temp).speed(0.05).range(0.0..=2.0));
                    ui.label("Min-P:");
                    ui.add(egui::DragValue::new(&mut prof.single.min_p).speed(0.01).range(0.0..=1.0));
                    ui.label("Top-P:");
                    ui.add(egui::DragValue::new(&mut prof.single.top_p).speed(0.01).range(0.0..=1.0));
                    ui.label("Top-K:");
                    ui.add(egui::DragValue::new(&mut prof.single.top_k).range(0..=200));
                }
            });
            if prof.single.use_custom_sampling {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Pres Pen:");
                    ui.add(egui::DragValue::new(&mut prof.single.presence_penalty).speed(0.1).range(0.0..=2.0));
                    ui.label("Rep Pen:");
                    ui.add(egui::DragValue::new(&mut prof.single.repeat_penalty).speed(0.05).range(0.5..=2.0));
                    ui.label("DRY Mult:");
                    ui.add(egui::DragValue::new(&mut prof.single.dry_multiplier).speed(0.05).range(0.0..=3.0));
                    ui.label("DRY Base:");
                    ui.add(egui::DragValue::new(&mut prof.single.dry_base).speed(0.05).range(1.0..=4.0));
                    ui.label("DRY Len:");
                    ui.add(egui::DragValue::new(&mut prof.single.dry_allowed_length).range(1..=10));
                });
            }
        });

    let cur_samp = (
        prof.single.use_custom_sampling,
        prof.single.temp.to_bits(),
        prof.single.min_p.to_bits(),
        prof.single.top_p.to_bits(),
        prof.single.top_k,
        prof.single.presence_penalty.to_bits(),
        prof.single.repeat_penalty.to_bits(),
        prof.single.dry_multiplier.to_bits(),
        prof.single.dry_base.to_bits(),
        prof.single.dry_allowed_length,
    );
    if cur_samp != prev_samp && prof.effective_engine_kind() != "custom" {
        let saved_use = prof.single.use_custom_sampling;
        let saved_temp = prof.single.temp;
        let saved_min_p = prof.single.min_p;
        let saved_top_p = prof.single.top_p;
        let saved_top_k = prof.single.top_k;
        let saved_pres = prof.single.presence_penalty;
        let saved_rep = prof.single.repeat_penalty;
        let saved_dry_m = prof.single.dry_multiplier;
        let saved_dry_b = prof.single.dry_base;
        let saved_dry_l = prof.single.dry_allowed_length;
        if !prof.manual_flags.trim().is_empty() {
            prof.sync_simple_from_manual_flags_with_dirs(mdirs);
        }
        prof.single.use_custom_sampling = saved_use;
        prof.single.temp = saved_temp;
        prof.single.min_p = saved_min_p;
        prof.single.top_p = saved_top_p;
        prof.single.top_k = saved_top_k;
        prof.single.presence_penalty = saved_pres;
        prof.single.repeat_penalty = saved_rep;
        prof.single.dry_multiplier = saved_dry_m;
        prof.single.dry_base = saved_dry_b;
        prof.single.dry_allowed_length = saved_dry_l;
        let eff_rpc = if prof.single.use_rpc {
            sec_rpc_ep.or_else(|| prof.single.legacy_rpc_opt())
        } else {
            None
        };
        prof.manual_flags = prof.generate_manual_template_with_dirs(mdirs, eff_rpc);
    }
}
