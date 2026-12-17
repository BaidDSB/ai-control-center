//! MODULE: src/ui/views/inspector.rs
//! OWNS: Profile Inspector with pinned Save/Revert/Export/Import + Simple/Advanced bar, two-way sync & schema footer.
//! DEPENDS_ON: app, config, eframe::egui, gguf, plan, platform, schema, ui::{kit, views::{inspector_core, inspector_schema}}
//! INVARIANTS: Simple Mode and Manual Flags stay continuously two-way synced; mode toggle stays pinned while scrolling.
//! TESTS: tests/arch_guards.rs

use super::inspector_core::{build_meta, compute_profile_vram, draw_core_section, draw_rpc_section};
use super::inspector_schema::{SchemaViewCtx, count_hidden_options, draw_declarative_sections};
use crate::app::{AppAction, AppState};
use crate::config::{ModelProfile, PortableProfileBundle};
use crate::gguf::{ModelCapabilities, ReasoningKind};
use crate::plan::{generate_manual_template, sync_simple_from_manual_flags};
use crate::platform::{open_file_in_editor, read_from_clipboard};
use crate::schema::ENGINE_SCHEMAS_FILENAME;
use crate::ui::kit::{
    Palette, contrast_text_on, matches_filter, pick_toml_file, pill_badge, recessed_card_frame, save_toml_file,
    search_input_box, section_disclosure, segmented_control, semibold_family, strip_button,
    vram_budget_bar,
};
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Ui, Vec2};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Default)]
struct ManualActions {
    pull: bool,
    paste: bool,
    clear: bool,
    edited: bool,
}

pub fn draw_inspector(ui: &mut Ui, state: &mut AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let Some(prof_before) = state.selected_profile().cloned() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Select a Model Profile from the left sidebar.").color(pal.text_muted));
        });
        return;
    };

    if !prof_before.model_rel_path.trim().is_empty() {
        state.ensure_gguf_probed(&prof_before.model_rel_path);
    }

    let (_, ver_opt, schema) = state.cfg.resolve_profile_engine(&prof_before);
    let probed_flags: HashSet<String> = ver_opt.map(|v| v.probed_flags.iter().cloned().collect()).unwrap_or_default();
    let gguf_entry = state.gguf_cache.get(prof_before.model_rel_path.trim()).cloned();
    let gguf_info = gguf_entry.as_ref().and_then(|(i, _)| i.clone());
    let caps = gguf_entry.map(|(_, c)| c).unwrap_or_else(ModelCapabilities::unknown);
    let meta = build_meta(state, &prof_before, probed_flags);
    let has_unsaved = state.has_unsaved_changes();
    let (show_all, edit_mode, config_dir) = (state.show_all_options, state.edit_mode, state.config_dir.clone());

    let grp_title = state.cfg.groups.get(state.cfg.selected_group_idx).map(|g| g.title.as_str()).unwrap_or("Profile");
    let prof_name = if prof_before.name.trim().is_empty() { prof_before.id.as_str() } else { prof_before.name.as_str() };
    let header_title = format!("{grp_title} - {prof_name}");
    let (do_save, do_revert, do_export, do_import) =
        draw_top_action_bar(ui, pal, &header_title, &schema.display_name, has_unsaved, edit_mode);
    if do_save { actions.push(AppAction::SaveConfig); }

    // Pinned Simple Mode / Advanced (Manual Flags) bar + GGUF pills + Show All (never scrolls away)
    let (mut switched_to_manual, mut switched_to_simple) = (false, false);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let mut is_manual = state.selected_profile().is_some_and(|p| p.use_manual_flags);
        if segmented_control(ui, pal, &mut is_manual, &[(false, "Simple Mode"), (true, "Advanced (Manual Flags)")])
            && let Some(p) = state.selected_profile_mut()
        {
            p.use_manual_flags = is_manual;
            if is_manual { switched_to_manual = true; } else { switched_to_simple = true; }
        }
        if is_manual {
            ui.label(RichText::new("Two-way synced with Simple Mode").size(10.5).color(pal.text_muted));
        }
        let hidden_n = count_hidden_options(&prof_before, &SchemaViewCtx {
            schema: &schema, caps: &caps, probed_flags: &meta.probed_flags, filter_q: "", show_all: false,
        });
        if caps.known {
            pill_badge(ui, pal, if caps.is_moe { "MoE" } else { "Dense" }, pal.info);
            if caps.has_baked_mtp { pill_badge(ui, pal, "Baked MTP", pal.success); }
            if caps.has_swa { pill_badge(ui, pal, "SWA", pal.accent); }
            if caps.is_recurrent { pill_badge(ui, pal, "Recurrent/SSM", pal.warning); }
            let r_lbl = match &caps.reasoning {
                ReasoningKind::None => "Pure Instruct", ReasoningKind::Binary => "Thinking",
                ReasoningKind::EffortDiscrete(_) => "Effort", ReasoningKind::EffortNumeric => "Effort 0..1",
            };
            pill_badge(ui, pal, r_lbl, pal.text_muted);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let sa_lbl = if show_all { "Show All (ON)".to_string() } else if hidden_n > 0 { format!("Show All ({hidden_n} hidden)") } else { "Show All".to_string() };
            if strip_button(ui, pal, &sa_lbl, show_all).on_hover_text("Show all engine options regardless of GGUF & probe filters").clicked() {
                actions.push(AppAction::ToggleShowAllOptions);
            }
        });
    });

    if !state.selected_profile().is_some_and(|p| p.use_manual_flags) {
        ui.add_space(4.0);
        search_input_box(ui, pal, &mut state.inspector_search, "Search settings or --flags (e.g. --kv, --ctx, vision)...");
    }
    ui.add_space(5.0);
    ui.separator();

    let filter_q = state.inspector_search.clone();
    let mut manual_act = ManualActions::default();

    egui::ScrollArea::vertical().id_salt("profile_inspector_scroll").auto_shrink([false, false]).show(ui, |ui| {
        if let Some(info) = gguf_info.as_ref() {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(format!("GGUF: {} | {} layers | {:.2} GiB | train ctx {}", info.arch, info.block_count, info.file_size_gb, info.context_length)).size(10.0).monospace().color(pal.text_muted)).selectable(false));
            if let Some(est) = compute_profile_vram(&prof_before, info) { ui.add_space(3.0); vram_budget_bar(ui, pal, &est, meta.gpu_total_gb); }
        }
        ui.add_space(4.0);

        let Some(prof) = state.selected_profile_mut() else { return; };
        let core_filter = if prof.use_manual_flags { "" } else { filter_q.as_str() };
        draw_core_section(ui, pal, prof, &schema, &meta, edit_mode, core_filter);
        ui.add_space(4.0);
        if schema.supports_rpc {
            draw_rpc_section(ui, pal, prof, &meta, caps.known && caps.is_recurrent, core_filter);
            ui.add_space(4.0);
        }

        if prof.use_manual_flags {
            draw_manual_section(ui, pal, prof, &mut manual_act);
        } else {
            let sctx = SchemaViewCtx {
                schema: &schema, caps: &caps, probed_flags: &meta.probed_flags, filter_q: &filter_q, show_all,
            };
            draw_declarative_sections(ui, pal, prof, &sctx);
            if matches_filter(&filter_q, &["Extra / Custom CLI Flags", "extra_args", "custom", "raw", "flags"]) {
                section_disclosure(ui, pal, "extra_args_sec", "Extra / Custom CLI Flags", None, !filter_q.trim().is_empty(), |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut prof.extra_args)
                            .hint_text("Additional raw CLI flags appended at launch...")
                            .desired_width(ui.available_width())
                            .font(egui::TextStyle::Monospace),
                    );
                });
            }
        }

        draw_schema_footer(ui, pal, &config_dir, actions);
    });

    if do_revert {
        state.cfg = state.saved_cfg.clone();
        state.sync_worker_targets();
        actions.push(AppAction::SetStatus("Reverted all unsaved changes.".into()));
        return;
    }
    if do_export || do_import {
        handle_export_import(state, &prof_before, do_export, do_import, actions);
        if do_import { return; }
    }

    let simple_changed = state.selected_profile().is_some_and(|after| non_manual_fields_changed(&prof_before, after));
    if manual_act.pull || switched_to_manual {
        let cfg_snap = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() { p.manual_flags = generate_manual_template(&cfg_snap, p); }
        if manual_act.pull { actions.push(AppAction::SetStatus("Refreshed Manual Flags from Simple Mode.".into())); }
    } else if switched_to_simple {
        let cfg_snap = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() && !p.manual_flags.trim().is_empty() {
            sync_simple_from_manual_flags(&cfg_snap, p);
        }
    } else if manual_act.paste && let Some(clip) = read_from_clipboard() {
        let cleaned = clip.replace(['\r', '\n'], " ");
        let trimmed = cleaned.trim();
        if !trimmed.is_empty() {
            let cfg_snap = state.cfg.clone();
            if let Some(p) = state.selected_profile_mut() {
                if !p.manual_flags.trim().is_empty() && !p.manual_flags.ends_with(' ') { p.manual_flags.push(' '); }
                p.manual_flags.push_str(trimmed);
                sync_simple_from_manual_flags(&cfg_snap, p);
            }
        }
    } else if manual_act.clear {
        let cfg_snap = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() {
            p.manual_flags.clear();
            p.extra_args.clear();
            sync_simple_from_manual_flags(&cfg_snap, p);
        }
    } else if manual_act.edited {
        let cfg_snap = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() {
            if p.manual_flags.trim().is_empty() { p.extra_args.clear(); }
            else { sync_simple_from_manual_flags(&cfg_snap, p); }
        }
    } else if simple_changed {
        let cfg_snap = state.cfg.clone();
        if let Some(p) = state.selected_profile_mut() { p.manual_flags = generate_manual_template(&cfg_snap, p); }
    }
}

fn draw_top_action_bar(
    ui: &mut Ui, pal: &Palette, title: &str, schema_name: &str, has_unsaved: bool, edit_mode: bool,
) -> (bool, bool, bool, bool) {
    let (mut save, mut revert, mut export, mut import) = (false, false, false, false);
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::Label::new(RichText::new(title).size(12.5).family(semibold_family()).color(pal.text_primary)).selectable(false));
        pill_badge(ui, pal, schema_name, pal.accent);
        if has_unsaved { pill_badge(ui, pal, "Unsaved", pal.warning); }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(egui::Button::new("Import").min_size(Vec2::new(54.0, 22.0))).on_hover_text("Import portable profile (.toml)").clicked() { import = true; }
            if ui.add(egui::Button::new("Export").min_size(Vec2::new(54.0, 22.0))).on_hover_text("Export path-stripped portable .toml").clicked() { export = true; }
            if ui.add_enabled(has_unsaved, egui::Button::new("Revert").min_size(Vec2::new(54.0, 22.0))).on_hover_text("Discard unsaved edits").clicked() { revert = true; }

            let save_accent = if edit_mode { pal.edit_hl } else { Color32::from_rgb(16, 185, 129) };
            let save_lbl = if has_unsaved { "\u{2022} Save Changes" } else { "Save Changes" };
            let save_btn = if !has_unsaved {
                egui::Button::new(RichText::new(save_lbl).family(semibold_family()).color(pal.text_muted))
                    .fill(if pal.is_oled { Color32::BLACK } else { pal.btn_idle })
                    .stroke(Stroke::new(1.0, pal.item_border))
            } else if pal.is_oled {
                egui::Button::new(RichText::new(save_lbl).family(semibold_family()).color(save_accent))
                    .fill(Color32::BLACK).stroke(Stroke::new(1.35, save_accent))
            } else {
                let fill = if edit_mode { pal.edit_hl } else { Color32::from_rgb(16, 125, 78) };
                egui::Button::new(RichText::new(save_lbl).family(semibold_family()).color(contrast_text_on(fill))).fill(fill)
            };
            if ui.add_sized([102.0, 22.0], save_btn).on_hover_text("Save config & sync live llama-swap.yaml (Ctrl+S)").clicked() {
                save = true;
            }
        });
    });
    (save, revert, export, import)
}

fn draw_manual_section(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, act: &mut ManualActions) {
    section_disclosure(ui, pal, "manual_flags_sec", "Manual CLI Flags (Raw Override)", Some("SYNCED"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            if strip_button(ui, pal, "Pull From Simple", false).on_hover_text("Regenerate Manual Flags from Simple Mode controls").clicked() { act.pull = true; }
            if strip_button(ui, pal, "Paste", false).on_hover_text("Paste CLI flags from clipboard and sync into Simple Mode").clicked() { act.paste = true; }
            if !prof.manual_flags.is_empty() && strip_button(ui, pal, "Clear", false).clicked() { act.clear = true; }
        });
        ui.add_space(4.0);
        let resp = ui.add(
            egui::TextEdit::multiline(&mut prof.manual_flags)
                .desired_rows(9).desired_width(ui.available_width()).font(egui::TextStyle::Monospace),
        );
        if resp.changed() || resp.lost_focus() { act.edited = true; }
    });
}

fn draw_schema_footer(ui: &mut Ui, pal: &Palette, config_dir: &Path, actions: &mut Vec<AppAction>) {
    ui.add_space(4.0);
    recessed_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Edit engine_schemas.toml").on_hover_text("Open engine_schemas.toml in editor").clicked() {
                open_file_in_editor(&config_dir.join(ENGINE_SCHEMAS_FILENAME));
            }
            if ui.small_button("Reload Schemas").on_hover_text("Hot-reload engine_schemas.toml from disk").clicked() {
                actions.push(AppAction::ReloadSchemas);
            }
            if ui.small_button("Reset Defaults").on_hover_text("Backup to .bak and restore built-in defaults").clicked() {
                actions.push(AppAction::ResetSchemas);
            }
        });
    });
}

fn handle_export_import(
    state: &mut AppState, prof_before: &ModelProfile, do_export: bool, do_import: bool, actions: &mut Vec<AppAction>,
) {
    if do_export
        && let Ok(toml_str) = PortableProfileBundle::to_portable_toml(prof_before)
        && let Some(dest) = save_toml_file("Export Portable Profile", &format!("{}.toml", prof_before.id), None)
    {
        match fs::write(&dest, toml_str) {
            Ok(()) => actions.push(AppAction::SetStatus(format!("Exported profile to {}", dest.display()))),
            Err(e) => actions.push(AppAction::SetStatus(format!("Export failed: {e}"))),
        }
    }
    if do_import && let Some(src) = pick_toml_file("Import Portable Profile", None) {
        let ids: Vec<String> = state.cfg.groups.iter().flat_map(|g| g.profiles.iter().map(|p| p.id.clone())).collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let scanned = state.scanned_models.get("gguf").cloned().unwrap_or_default();
        match fs::read_to_string(&src).and_then(|raw| {
            PortableProfileBundle::from_portable_toml(&raw, &scanned, refs)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(imported) => {
                let g_idx = state.cfg.selected_group_idx;
                let imp_name = imported.name.clone();
                if let Some(grp) = state.cfg.groups.get_mut(g_idx) {
                    grp.profiles.push(imported);
                    state.cfg.selected_profile_idx = grp.profiles.len() - 1;
                    actions.push(AppAction::SetStatus(format!("Imported profile '{imp_name}'.")));
                    actions.push(AppAction::SaveConfig);
                }
            }
            Err(e) => actions.push(AppAction::SetStatus(format!("Import failed: {e}"))),
        }
    }
}

fn non_manual_fields_changed(a: &ModelProfile, b: &ModelProfile) -> bool {
    let (mut ac, mut bc) = (a.clone(), b.clone());
    ac.manual_flags.clear();
    bc.manual_flags.clear();
    ac.use_manual_flags = false;
    bc.use_manual_flags = false;
    ac != bc
}