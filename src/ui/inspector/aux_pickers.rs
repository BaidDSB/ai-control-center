use crate::ui::theme::UiPalette;
use crate::ui::widgets::recessed_subcard;
use crate::config::{scan_models_for_extensions, EngineModelFormat};
use eframe::egui;

pub(super) fn hint_tag_colors(is_light: bool) -> (egui::Color32, egui::Color32, egui::Color32, egui::Color32) {
    if is_light {
        (
            egui::Color32::from_rgb(37, 99, 200),
            egui::Color32::from_rgb(14, 124, 78),
            egui::Color32::from_rgb(168, 98, 8),
            egui::Color32::from_rgb(126, 58, 198),
        )
    } else {
        (
            egui::Color32::from_rgb(96, 165, 250),
            egui::Color32::from_rgb(52, 211, 153),
            egui::Color32::from_rgb(251, 191, 36),
            egui::Color32::from_rgb(192, 132, 252),
        )
    }
}


pub(super) fn render_engine_schemas_footer(ui: &mut egui::Ui, pal: UiPalette) {
    ui.add_space(4.0);
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button("Edit engine_schemas.toml")
                .on_hover_text(format!(
                    "Open {} to edit/add any flag or dropdown option without recompiling.",
                    crate::config::default_engine_schemas_path().display()
                ))
                .clicked()
            {
                crate::config::open_engine_schemas_in_editor();
            }
            if ui
                .small_button("Reload Schemas")
                .on_hover_text("Re-read engine_schemas.toml live (no restart needed).")
                .clicked()
            {
                crate::config::reload_default_engine_schemas();
            }
            if ui
                .small_button("Reset Defaults")
                .on_hover_text(
                    "Regenerate engine_schemas.toml from built-in defaults (backs up current file to .toml.bak).",
                )
                .clicked()
            {
                crate::config::reset_default_engine_schemas();
            }
            let st = crate::config::last_engine_schemas_status();
            if !st.is_empty() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(st)
                            .size(10.0)
                            .monospace()
                            .color(pal.muted),
                    )
                    .selectable(false),
                );
            }
        });
    });
}

pub(super) fn cached_models_for_format(
    ui: &egui::Ui,
    models_dir: &str,
    format: EngineModelFormat,
    scanned_gguf: &[String],
    force_rescan: bool,
) -> Vec<String> {
    if format == EngineModelFormat::Gguf {
        return scanned_gguf.to_vec();
    }
    let cache_id = ui.make_persistent_id(("cc_fmt_scan_cache", models_dir, format.label()));
    if !force_rescan
        && let Some(cached) = ui.ctx().data(|d| d.get_temp::<Vec<String>>(cache_id))
    {
        return cached;
    }
    let scanned = scan_models_for_extensions(models_dir, format.extensions());
    ui.ctx()
        .data_mut(|d| d.insert_temp(cache_id, scanned.clone()));
    scanned
}


fn format_ctx_preset_label(val: u32) -> String {
    if val >= 1024 && val.is_multiple_of(1024) {
        format!("{}k ({val})", val / 1024)
    } else {
        val.to_string()
    }
}

fn parse_custom_ctx_input(raw: &str) -> Option<u32> {
    let trimmed = raw.trim().to_ascii_lowercase().replace([',', '_', ' '], "");
    if trimmed.is_empty() {
        return None;
    }
    let val = if let Some(num) = trimmed.strip_suffix('k') {
        num.parse::<u32>().ok()?.checked_mul(1024)?
    } else {
        trimmed.parse::<u32>().ok()?
    };
    Some(val.clamp(512, 1_048_576))
}

/// Right-aligned Context Size dropdown with "Custom..." at the end that reveals a typeable input box to its left.
pub(super) fn render_context_size_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    ctx_size: &mut u32,
    presets: &[u32],
    tooltip: &str,
) {
    let custom_id = ui.make_persistent_id((id_salt, "ctx_custom_mode"));
    let buf_id = ui.make_persistent_id((id_salt, "ctx_custom_buf"));
    let last_id = ui.make_persistent_id((id_salt, "ctx_custom_last"));

    let mut custom_mode = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(custom_id).unwrap_or(false));
    let mut buf = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(buf_id).unwrap_or_else(|| ctx_size.to_string()));
    let last_val = ui.ctx().data_mut(|d| d.get_temp::<u32>(last_id));

    if last_val != Some(*ctx_size) {
        buf = ctx_size.to_string();
        if presets.contains(ctx_size) {
            custom_mode = false;
        }
    }

    let is_custom = custom_mode || !presets.contains(ctx_size);
    let sel_text = if is_custom {
        "Custom".to_string()
    } else {
        format_ctx_preset_label(*ctx_size)
    };

    // Rendered FIRST inside right_to_left so the dropdown stays pinned on the right edge
    egui::ComboBox::from_id_salt((id_salt, "ctx_dropdown"))
        .width(136.0)
        .selected_text(sel_text)
        .show_ui(ui, |ui| {
            for &p in presets {
                if ui
                    .selectable_label(!is_custom && *ctx_size == p, format_ctx_preset_label(p))
                    .clicked()
                {
                    *ctx_size = p;
                    custom_mode = false;
                    buf = p.to_string();
                }
            }
            ui.separator();
            if ui.selectable_label(is_custom, "Custom...").clicked() {
                custom_mode = true;
                buf = ctx_size.to_string();
            }
        });

    // Appears cleanly to the LEFT of the dropdown when Custom is active
    if is_custom {
        let mut resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .desired_width(92.0)
                .hint_text("e.g. 49152 or 48k"),
        );
        if !tooltip.is_empty() {
            resp = resp.on_hover_text(tooltip);
        }
        if resp.changed()
            && let Some(parsed) = parse_custom_ctx_input(&buf)
        {
            *ctx_size = parsed;
        }
        if resp.lost_focus() {
            if let Some(parsed) = parse_custom_ctx_input(&buf) {
                *ctx_size = parsed;
            }
            buf = ctx_size.to_string();
        }
    }

    ui.ctx().data_mut(|d| {
        d.insert_temp(custom_id, custom_mode);
        d.insert_temp(buf_id, buf);
        d.insert_temp(last_id, *ctx_size);
    });
}

/// Reads and renders the per-inspector "Show All Options" override together with detected
/// GGUF capability badges. Returns the active `show_all` flag for the current frame.
pub(super) fn render_model_capability_bar(
    ui: &mut egui::Ui,
    pal: UiPalette,
    id_salt: &str,
    caps: &crate::config::ModelCapabilities,
    hidden_count: usize,
    is_light: bool,
) -> bool {
    let toggle_id = ui.make_persistent_id((id_salt, "inspector_show_all_caps"));
    let mut show_all = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(toggle_id))
        .unwrap_or(false);

    if !caps.probed && !show_all {
        return false;
    }

    let (c_vram, c_speed, c_qual, c_ram) = hint_tag_colors(is_light);
    ui.horizontal_wrapped(|ui| {
        if caps.probed {
            if caps.is_moe {
                crate::ui::widgets::ghost_badge(ui, pal, c_vram, "MoE");
            } else {
                crate::ui::widgets::ghost_badge(ui, pal, pal.muted, "Dense");
            }
            match &caps.reasoning {
                crate::config::ReasoningKind::None => {
                    crate::ui::widgets::ghost_badge(ui, pal, pal.muted, "Pure Instruct");
                }
                crate::config::ReasoningKind::Binary => {
                    crate::ui::widgets::ghost_badge(ui, pal, c_qual, "Reasoning: Binary");
                }
                crate::config::ReasoningKind::EffortDiscrete(levels) => {
                    let lbl = format!("Reasoning: {}", levels.join("/"));
                    crate::ui::widgets::ghost_badge(ui, pal, c_qual, &lbl);
                }
                crate::config::ReasoningKind::EffortNumeric => {
                    crate::ui::widgets::ghost_badge(ui, pal, c_qual, "Reasoning: 0.0-1.0");
                }
                crate::config::ReasoningKind::Unknown => {}
            }
            if caps.has_baked_mtp {
                crate::ui::widgets::ghost_badge(ui, pal, c_speed, "Baked MTP");
            }
            if caps.has_swa {
                crate::ui::widgets::ghost_badge(ui, pal, c_ram, "SWA");
            }
            if caps.is_recurrent {
                crate::ui::widgets::ghost_badge(ui, pal, c_ram, "Recurrent/SSM");
            }
        }

        if hidden_count > 0 || show_all {
            let toggle_lbl = if show_all {
                "Show All".to_string()
            } else {
                format!("Show All ({hidden_count} hidden)")
            };
            if crate::ui::widgets::capsule_toggle_labeled(ui, pal, &mut show_all, &toggle_lbl)
                .on_hover_text(
                    "Show every engine option regardless of probed GGUF capabilities (useful for custom fine-tunes with non-standard metadata).",
                )
                .changed()
            {
                ui.ctx().data_mut(|d| d.insert_temp(toggle_id, show_all));
            }
        }
    });

    show_all
}