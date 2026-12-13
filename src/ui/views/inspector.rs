//! MODULE: src/ui/views/inspector.rs
//! OWNS: Center Model Profile Inspector shell (header card, VRAM bar, Simple/Manual mode, scroll host).
//! DEPENDS_ON: app, config, eframe::egui, gguf, plan, ui::{kit, views::{inspector_core, inspector_schema}}
//! INVARIANTS: Never runs disk I/O inside render; triggers async GGUF probes via `AppState::ensure_gguf_probed`.
//! TESTS: tests/arch_guards.rs

use super::inspector_core::{
    build_meta, compute_profile_vram, draw_core_section, draw_rpc_section,
};
use super::inspector_schema::{SchemaViewCtx, draw_declarative_sections};
use crate::app::{AppAction, AppState};
use crate::config::ModelProfile;
use crate::gguf::ModelCapabilities;
use crate::plan::{generate_manual_template, sync_simple_from_manual_flags};
use crate::ui::kit::{
    Palette, elevated_card_frame, hero_button, pill_badge, search_input_box, section_disclosure,
    segmented_control, strip_button, vram_budget_bar,
};
use eframe::egui::{self, RichText, Ui};
use std::collections::HashSet;

/// Renders the scrollable Model Profile Inspector for the currently selected profile.
pub fn draw_inspector(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let Some(prof_snap) = state.selected_profile().cloned() else {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new("Select a Model Profile from the left sidebar.")
                    .color(pal.text_muted),
            );
        });
        return;
    };

    if !prof_snap.model_rel_path.trim().is_empty() {
        state.ensure_gguf_probed(&prof_snap.model_rel_path);
    }

    let (_, ver_opt, schema) = state.cfg.resolve_profile_engine(&prof_snap);
    let probed_flags: HashSet<String> = ver_opt
        .map(|v| v.probed_flags.iter().cloned().collect())
        .unwrap_or_default();
    let gguf_entry = state.gguf_cache.get(prof_snap.model_rel_path.trim()).cloned();
    let gguf_info = gguf_entry.as_ref().and_then(|(i, _)| i.clone());
    let caps = gguf_entry
        .map(|(_, c)| c)
        .unwrap_or_else(ModelCapabilities::unknown);

    let meta = build_meta(state, &prof_snap, probed_flags);
    let mut regenerate_manual = false;
    let mut reverse_sync_manual = false;

    // Top Inspector Header Card
    elevated_card_frame(pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let title = if prof_snap.name.trim().is_empty() {
                prof_snap.id.as_str()
            } else {
                prof_snap.name.as_str()
            };
            ui.label(RichText::new(title).size(15.0).strong().color(pal.text_primary));
            pill_badge(ui, pal, &schema.display_name, pal.accent);
            if caps.known {
                if caps.is_moe {
                    pill_badge(ui, pal, "MoE", pal.info);
                }
                if caps.has_baked_mtp {
                    pill_badge(ui, pal, "MTP", pal.success);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if hero_button(ui, "Launch Profile", pal.accent, 108.0).clicked() {
                    actions.push(AppAction::LaunchSelectedProfile);
                }
                if strip_button(ui, pal, "Show All", state.show_all_options)
                    .on_hover_text("Bypass GGUF capability & binary flag filtering")
                    .clicked()
                {
                    actions.push(AppAction::ToggleShowAllOptions);
                }
            });
        });

        if let Some(info) = gguf_info.as_ref()
            && let Some(est) = compute_profile_vram(&prof_snap, info)
        {
            ui.add_space(4.0);
            vram_budget_bar(ui, pal, &est, meta.gpu_total_gb);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let mut is_manual = state
                .selected_profile()
                .is_some_and(|p| p.use_manual_flags);
            if segmented_control(ui, pal, &mut is_manual, &[(false, "Simple"), (true, "Manual Flags")])
                && let Some(p) = state.selected_profile_mut()
            {
                p.use_manual_flags = is_manual;
                if is_manual && p.manual_flags.trim().is_empty() {
                    regenerate_manual = true;
                }
            }
            ui.add_space(8.0);
            search_input_box(ui, pal, &mut state.inspector_search, "Filter inspector flags...");
        });
    });

    ui.add_space(6.0);

    let filter_q = state.inspector_search.clone();
    let show_all = state.show_all_options;
    let edit_mode = state.edit_mode;

    egui::ScrollArea::vertical()
        .id_salt("profile_inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let Some(prof) = state.selected_profile_mut() else {
                return;
            };

            draw_core_section(ui, pal, prof, &schema, &meta, edit_mode);
            ui.add_space(4.0);

            if schema.supports_rpc {
                draw_rpc_section(ui, pal, prof, &meta);
                ui.add_space(4.0);
            }

            if prof.use_manual_flags {
                draw_manual_section(
                    ui,
                    pal,
                    prof,
                    &mut regenerate_manual,
                    &mut reverse_sync_manual,
                );
            } else {
                let sctx = SchemaViewCtx {
                    schema: &schema,
                    caps: &caps,
                    probed_flags: &meta.probed_flags,
                    filter_q: &filter_q,
                    show_all,
                };
                draw_declarative_sections(ui, pal, prof, &sctx);

                section_disclosure(ui, pal, "extra_args_sec", "Extra CLI Arguments", None, false, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut prof.extra_args)
                            .hint_text("Additional raw CLI flags appended at launch...")
                            .desired_width(ui.available_width())
                            .font(egui::TextStyle::Monospace),
                    );
                });
            }
        });

    if regenerate_manual {
        let cfg_clone = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() {
            p.manual_flags = generate_manual_template(&cfg_clone, p);
        }
        actions.push(AppAction::SetStatus("Generated Manual Flags from Simple Mode.".into()));
    }
    if reverse_sync_manual {
        let cfg_clone = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() {
            sync_simple_from_manual_flags(&cfg_clone, p);
        }
        actions.push(AppAction::SetStatus("Synced Simple Mode controls from Manual Flags.".into()));
    }
}

fn draw_manual_section(
    ui: &mut Ui,
    pal: &Palette,
    prof: &mut ModelProfile,
    regen: &mut bool,
    sync_back: &mut bool,
) {
    section_disclosure(ui, pal, "manual_flags_sec", "Manual CLI Flags", Some("RAW"), true, |ui| {
        ui.horizontal(|ui| {
            if strip_button(ui, pal, "Reset from Simple", false).clicked() {
                *regen = true;
            }
            if strip_button(ui, pal, "Sync -> Simple", false).clicked() {
                *sync_back = true;
            }
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(&mut prof.manual_flags)
                .desired_rows(7)
                .desired_width(ui.available_width())
                .font(egui::TextStyle::Monospace),
        );
    });
}