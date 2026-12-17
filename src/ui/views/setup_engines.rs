//! MODULE: src/ui/views/setup_engines.rs
//! OWNS: Setup page for Engine Families, installed Versions, flag probing & `engine_schemas.toml`.
//! DEPENDS_ON: app::{AppAction, AppState}, config, eframe::egui, platform, schema, ui::kit
//! INVARIANTS: Preserves at least one EngineFamily and one EngineVersion per family; zero sync probing.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState};
use crate::config::{
    ENGINE_COLOR_PALETTE, EngineFamily, EngineVersion, default_engine_rgb,
    detect_schema_id_for_exe, make_unique_id,
};
use crate::platform::open_file_in_editor;
use crate::schema::{BUILTIN_SCHEMA_IDS, ENGINE_SCHEMAS_FILENAME};
use crate::ui::kit::{
    MiniIcon, Palette, elevated_card_frame, mini_icon_button, pick_exe_file, pick_folder,
    pill_badge, property_row, rgb_to_color32, section_disclosure, strip_button,
};
use eframe::egui::{self, CornerRadius, RichText, Stroke, Ui, Vec2};

/// Renders the `Setup: Engines & Schemas` workspace page.
pub fn draw_setup_engines(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal_wrapped(|ui| {
        if strip_button(ui, pal, "<- Back to Main", false).clicked() {
            actions.push(AppAction::SetPage(AppPage::Dashboard));
        }
        ui.label(RichText::new("Setup: Engines & Schemas").size(16.0).strong().color(pal.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if state.has_unsaved_changes() && strip_button(ui, pal, "\u{2022} Save Changes", true).clicked() {
                actions.push(AppAction::SaveConfig);
            }
            if strip_button(ui, pal, "Reset Schemas", false)
                .on_hover_text("Back up and reset engine_schemas.toml to built-in defaults")
                .clicked()
            {
                actions.push(AppAction::ResetSchemas);
            }
            if strip_button(ui, pal, "Reload Schemas", false).clicked() {
                actions.push(AppAction::ReloadSchemas);
            }
            if strip_button(ui, pal, "Edit engine_schemas.toml", false).clicked() {
                open_file_in_editor(&state.config_dir.join(ENGINE_SCHEMAS_FILENAME));
            }
            if strip_button(ui, pal, "+ Add Engine Family", false).clicked() {
                let ids: Vec<String> = state.cfg.engines.iter().map(|e| e.id.clone()).collect();
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                let id = make_unique_id("engine", refs);
                state.cfg.engines.push(EngineFamily {
                    id,
                    name: format!("Engine {}", state.cfg.engines.len() + 1),
                    schema_id: "generic_custom".to_string(),
                    color_rgb: default_engine_rgb("custom"),
                    ..EngineFamily::default()
                });
            }
        });
    });
    ui.add_space(6.0);

    let mut delete_family: Option<usize> = None;
    let fam_count = state.cfg.engines.len();

    egui::ScrollArea::vertical()
        .id_salt("setup_engines_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (f_idx, fam) in state.cfg.engines.iter_mut().enumerate() {
                let fam_id = fam.id.clone();
                let fam_title = format!("{}  [{}]", fam.name, fam.schema_id);
                let salt = format!("eng_fam_card_{f_idx}");
                let ver_badge = format!("{} ver", fam.versions.len());

                section_disclosure(ui, pal, &salt, &fam_title, Some(&ver_badge), f_idx == 0, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Family Name:").size(12.0).color(pal.text_secondary));
                        ui.add(egui::TextEdit::singleline(&mut fam.name).desired_width(160.0));

                        ui.label(RichText::new("Schema:").size(12.0).color(pal.text_secondary));
                        egui::ComboBox::from_id_salt(("fam_schema", f_idx))
                            .selected_text(&fam.schema_id)
                            .show_ui(ui, |ui| {
                                for id in BUILTIN_SCHEMA_IDS {
                                    if ui
                                        .selectable_value(&mut fam.schema_id, id.to_string(), id)
                                        .changed()
                                    {
                                        fam.color_rgb = default_engine_rgb(id);
                                    }
                                }
                            });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if fam_count > 1
                                && mini_icon_button(ui, pal, MiniIcon::Trash, "Delete family", true)
                                    .clicked()
                            {
                                delete_family = Some(f_idx);
                            }
                        });
                    });

                    // Badge color swatch strip
                    property_row(ui, pal, "Badge Color", "Color dot shown in sidebar and chips.", "", |ui| {
                        for rgb in ENGINE_COLOR_PALETTE {
                            let selected = fam.color_rgb == rgb;
                            let col = rgb_to_color32(rgb);
                            let btn = egui::Button::new("")
                                .fill(col)
                                .stroke(if selected {
                                    Stroke::new(2.0, pal.text_primary)
                                } else {
                                    Stroke::new(1.0, pal.border)
                                })
                                .corner_radius(CornerRadius::same(10))
                                .min_size(Vec2::splat(18.0));
                            if ui.add(btn).clicked() {
                                fam.color_rgb = rgb;
                            }
                        }
                    });

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Installed Versions").size(12.0).strong());
                        if strip_button(ui, pal, "+ Add Version", false).clicked() {
                            let vids: Vec<String> =
                                fam.versions.iter().map(|v| v.id.clone()).collect();
                            let vrefs: Vec<&str> = vids.iter().map(String::as_str).collect();
                            let vid = make_unique_id("ver", vrefs);
                            fam.versions.push(EngineVersion {
                                id: vid,
                                label: format!("Build {}", fam.versions.len() + 1),
                                ..EngineVersion::default()
                            });
                        }
                    });
                    ui.add_space(4.0);

                    let mut del_ver: Option<usize> = None;
                    let ver_count = fam.versions.len();
                    for (v_idx, ver) in fam.versions.iter_mut().enumerate() {
                        elevated_card_frame(pal).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut ver.label)
                                        .hint_text("Version label")
                                        .desired_width(130.0),
                                );
                                if !ver.probed_flags.is_empty() {
                                    pill_badge(
                                        ui,
                                        pal,
                                        &format!("{} flags", ver.probed_flags.len()),
                                        pal.success,
                                    );
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ver_count > 1
                                        && mini_icon_button(ui, pal, MiniIcon::Trash, "Delete version", true)
                                            .clicked()
                                    {
                                        del_ver = Some(v_idx);
                                    }
                                    if strip_button(ui, pal, "Probe Flags", false).clicked() {
                                        actions.push(AppAction::ProbeEngineVersion {
                                            family_id: fam_id.clone(),
                                            version_id: ver.id.clone(),
                                        });
                                    }
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Dir:").size(11.5).color(pal.text_muted));
                                ui.add(egui::TextEdit::singleline(&mut ver.dir_path).desired_width(230.0));
                                if ui.button("Dir...").clicked()
                                    && let Some(p) = pick_folder("Engine Build Folder", Some(&ver.dir_path))
                                {
                                    ver.dir_path = p.to_string_lossy().into_owned();
                                }
                                ui.label(RichText::new("Exe:").size(11.5).color(pal.text_muted));
                                ui.add(egui::TextEdit::singleline(&mut ver.exe_name).desired_width(140.0));
                                if ui.button("Exe...").clicked()
                                    && let Some(p) = pick_exe_file("Engine Executable", Some(&ver.dir_path))
                                {
                                    if let Some(parent) = p.parent() {
                                        ver.dir_path = parent.to_string_lossy().into_owned();
                                    }
                                    if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
                                        ver.exe_name = fname.to_string();
                                        let guessed = detect_schema_id_for_exe(&p.to_string_lossy());
                                        if fam.schema_id == "generic_custom" && guessed != "generic_custom" {
                                            fam.schema_id = guessed.to_string();
                                        }
                                    }
                                }
                            });
                            if !ver.probed_version.is_empty() {
                                ui.label(
                                    RichText::new(&ver.probed_version)
                                        .monospace()
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                            }
                        });
                        ui.add_space(4.0);
                    }
                    if let Some(vi) = del_ver {
                        fam.versions.remove(vi);
                    }
                });
                ui.add_space(6.0);
            }
        });

    if let Some(fi) = delete_family {
        state.cfg.engines.remove(fi);
    }
}